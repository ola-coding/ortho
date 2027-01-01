//! The logical view's state machines, as SysML v2 draws states (§8.2.3.18, Table 17):
//! a rounded «state» box for each state, its `entry`, `do` and `exit` actions in a
//! *state actions* compartment, a filled dot where its machine starts, a bullseye where
//! it is done, and a line with an open arrowhead for each transition, labelled
//! `trigger[guard] / effect`. A state with states inside is drawn open, holding them,
//! unless it has a view of its own one level down.
use super::connector_ends::{box_size, declaration};
use crate::model::expression::expression_text;
use crate::model::graph::{
    Compartment, DiagramGraph, EdgeKind, GraphEdge, GraphNode, NodeShape, STATE_ACTIONS, qualified_name,
};
use crate::model::views::is_state;
use crate::parser::ast::{Ast, NodeId, Prop, Type};
use std::collections::{HashMap, HashSet};

/// How big the dot is where a machine starts, and the bullseye where it is done.
const START_SIZE: f64 = 12.0;
const DONE_SIZE: f64 = 16.0;
const MIN_WIDTH: f64 = 100.0;

/// Whether `element` is a state, not a state machine's definition.
fn is_state_usage(ast: &Ast, element: NodeId) -> bool {
    is_state(ast, element) && ast[element].ty == Type::OtherUsage
}

/// The states `owner` holds, in the order declared.
fn states_in(ast: &Ast, owner: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    ast.children(owner, Prop::Members).filter(move |member| is_state_usage(ast, *member))
}

/// The last name of a chain or a qualified name: `heatWater` of `beverage.prepareWater.heatWater`.
fn last_name(chain: &str) -> &str {
    let after_colons = chain.rfind("::").map_or(0, |i| i + 2);
    let after_dot = chain.rfind('.').map_or(0, |i| i + 1);
    &chain[after_colons.max(after_dot)..]
}

/// Where a transition starts or ends: a state, or where the machine holding it starts
/// or is done.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum End {
    State(NodeId),
    Start(NodeId),
    Done(NodeId),
}

/// A transition found, joined to the boxes once every state is drawn.
struct Transition {
    from: End,
    to: End,
    label: Option<String>,
    element: NodeId,
}

struct Extraction<'a> {
    ast: &'a Ast,
    folded: &'a HashSet<NodeId>,
    /// Each state drawn, by its box's id.
    drawn: HashMap<NodeId, String>,
    /// The transitions found, in the order declared.
    transitions: Vec<Transition>,
}

impl Extraction<'_> {
    /// The boxes for what `owner` holds: its states, and a dot where it starts and a
    /// bullseye where it is done, when a transition says so.
    fn region(&mut self, owner: NodeId) -> Vec<GraphNode> {
        let ast = self.ast;
        let mut nodes = Vec::new();
        // Where a transition written without its source, `accept X then s;`, starts:
        // the state declared before it, or the entry action.
        let mut previous: Option<End> = None;
        for member in ast.children(owner, Prop::Members).collect::<Vec<_>>() {
            if is_state_usage(ast, member) {
                if ast.flag(member, Prop::Then) {
                    self.add(previous, Some(End::State(member)), None, member);
                }
                nodes.push(self.state(member));
                previous = Some(End::State(member));
                continue;
            }
            match ast[member].ty {
                Type::StateAction if ast.text(member, Prop::Kind) == Some("entry") => {
                    previous = Some(End::Start(owner));
                }
                Type::TransitionUsage => {
                    let from = self.end(owner, ast.child(member, Prop::First));
                    let to = self.end(owner, ast.child(member, Prop::Next));
                    self.add(from, to, transition_label(ast, member), member);
                }
                // `then s;` after a state or the entry action.
                Type::DefaultUsage if ast.flag(member, Prop::Then) => {
                    let to = ast.text(member, Prop::Name).and_then(|name| self.resolve(owner, name));
                    self.add(previous, to, None, member);
                }
                // `accept X then s;` or `if g then s;` after a state.
                Type::AcceptAction | Type::SuccessionUsage
                    if ast.child(member, Prop::Next).is_some() && ast.child(member, Prop::First).is_none() =>
                {
                    let to = self.end(owner, ast.child(member, Prop::Next));
                    self.add(previous, to, transition_label(ast, member), member);
                }
                _ => {}
            }
        }
        let ends = |end: fn(NodeId) -> End| self.transitions.iter().any(|t| t.from == end(owner) || t.to == end(owner));
        let (starts, done) = (ends(End::Start), ends(End::Done));
        if starts {
            let entry = ast
                .children(owner, Prop::Members)
                .find(|member| ast[*member].ty == Type::StateAction && ast.text(*member, Prop::Kind) == Some("entry"));
            nodes.insert(0, point(format!("start:{}", qualified_name(ast, owner)), NodeShape::Start, entry));
        }
        // No model declares `done`; the bullseye opens the first transition that names it.
        if done {
            let to_done = self.transitions.iter().find(|t| t.to == End::Done(owner)).map(|t| t.element);
            nodes.push(point(format!("done:{}", qualified_name(ast, owner)), NodeShape::Done, to_done));
        }
        nodes
    }

    fn add(&mut self, from: Option<End>, to: Option<End>, label: Option<String>, element: NodeId) {
        if let (Some(from), Some(to)) = (from, to) {
            self.transitions.push(Transition { from, to, label, element });
        }
    }

    /// The state a transition's end names, `first heating` or `then done`.
    fn end(&self, owner: NodeId, end: Option<NodeId>) -> Option<End> {
        self.resolve(owner, self.ast.text(end?, Prop::Chain)?)
    }

    /// The state `chain` names, seen from inside `owner`: one of its states, or of a
    /// state round it, then down through the states each holds. `done` is where
    /// `owner` is done.
    fn resolve(&self, owner: NodeId, chain: &str) -> Option<End> {
        let ast = self.ast;
        if chain == "done" {
            return Some(End::Done(owner));
        }
        let mut names = chain.split(['.', ':']).filter(|name| !name.is_empty());
        let first = names.next()?;
        let named =
            |within: NodeId, name: &str| states_in(ast, within).find(|s| ast.text(*s, Prop::Name) == Some(name));
        let mut found = std::iter::successors(Some(owner), |at| ast[*at].parent.filter(|p| is_state(ast, *p)))
            .find_map(|within| named(within, first))?;
        for name in names {
            found = named(found, name)?;
        }
        Some(End::State(found))
    }

    /// A state's box: open with its states inside, unless it has a view of its own or
    /// holds none.
    fn state(&mut self, state: NodeId) -> GraphNode {
        let ast = self.ast;
        let id = qualified_name(ast, state);
        self.drawn.insert(state, id.clone());
        let types: Vec<&str> = ast.texts(state, Prop::Types).map(last_name).collect();
        let name = declaration(
            ast.text(state, Prop::Name).unwrap_or(""),
            (!types.is_empty()).then(|| types.join(", ")).as_deref(),
        );
        let compartments = state_actions(ast, state);
        let (width, height) = box_size(&name, &compartments, MIN_WIDTH, 40.0, "state");
        let children =
            (!self.folded.contains(&state) && states_in(ast, state).next().is_some()).then(|| self.region(state));
        GraphNode {
            id,
            shape: NodeShape::Usage,
            keyword: "state".to_string(),
            name,
            compartments,
            ports: Vec::new(),
            children,
            width,
            height,
            element: Some(state),
            opens: None,
        }
    }

    /// The box a transition's end is drawn at: its state, or the nearest state round it
    /// that is drawn closed.
    fn box_of(&self, end: End) -> Option<String> {
        let ast = self.ast;
        match end {
            End::Start(owner) => Some(format!("start:{}", qualified_name(ast, owner))),
            End::Done(owner) => Some(format!("done:{}", qualified_name(ast, owner))),
            End::State(state) => {
                std::iter::successors(Some(state), |at| ast[*at].parent).find_map(|at| self.drawn.get(&at)).cloned()
            }
        }
    }
}

/// The dot where a machine starts, or the bullseye where it is done.
fn point(id: String, shape: NodeShape, element: Option<NodeId>) -> GraphNode {
    let size = if shape == NodeShape::Start { START_SIZE } else { DONE_SIZE };
    GraphNode {
        id,
        shape,
        keyword: String::new(),
        name: String::new(),
        compartments: Vec::new(),
        ports: Vec::new(),
        children: None,
        width: size,
        height: size,
        element,
        opens: None,
    }
}

/// A state's `entry`, `do` and `exit` actions, each by the name of what it runs, as a
/// part lists what it performs: `do heatWater`.
fn state_actions(ast: &Ast, state: NodeId) -> Vec<Compartment> {
    let lines: Vec<String> = ast
        .children(state, Prop::Members)
        .filter(|member| ast[*member].ty == Type::StateAction)
        .filter_map(|action| {
            let kind = ast.text(action, Prop::Kind)?;
            let named = ast.text(action, Prop::Reference).map(last_name).or_else(|| {
                let declared = ast.child(action, Prop::Action)?;
                ast.text(declared, Prop::Name).or_else(|| ast.text(declared, Prop::Reference).map(last_name))
            })?;
            Some(format!("{kind} {named}"))
        })
        .collect();
    if lines.is_empty() { Vec::new() } else { vec![Compartment { title: Some(STATE_ACTIONS.to_string()), lines }] }
}

/// A transition's label as the notation writes it: `trigger[guard] / effect`, each
/// part only when given.
fn transition_label(ast: &Ast, transition: NodeId) -> Option<String> {
    let trigger = trigger_text(ast, transition);
    let guard = ast.child(transition, Prop::Guard).map(|guard| format!("[{}]", expression_text(ast, guard)));
    let effect = ast.child(transition, Prop::Effect).and_then(|effect| effect_text(ast, effect));
    let mut label = format!("{}{}", trigger.unwrap_or_default(), guard.unwrap_or_default());
    if let Some(effect) = effect {
        label = format!("{label} / {effect}").trim_start().to_string();
    }
    (!label.is_empty()).then_some(label)
}

/// What an `accept` waits for: the signal it accepts, by its type or else its name,
/// or the time or change, `after 5 [s]`.
fn trigger_text(ast: &Ast, accept: NodeId) -> Option<String> {
    if let Some(kind) = ast.text(accept, Prop::Trigger) {
        let value = ast.child(accept, Prop::TriggerValue).map(|value| expression_text(ast, value)).unwrap_or_default();
        return Some(format!("{kind} {value}"));
    }
    let accepted = ast.child(accept, Prop::Accepted)?;
    let types: Vec<&str> = ast.texts(accepted, Prop::Type).chain(ast.texts(accepted, Prop::Types)).collect();
    if !types.is_empty() {
        return Some(types.into_iter().map(last_name).collect::<Vec<_>>().join(", "));
    }
    ast.text(accepted, Prop::Name).map(String::from)
}

/// What a transition does: the action it performs, sends or names, or what it assigns.
fn effect_text(ast: &Ast, effect: NodeId) -> Option<String> {
    let expression = |prop: Prop| ast.child(effect, prop).map(|child| expression_text(ast, child));
    if let Some(performed) = ast.text(effect, Prop::Performed) {
        Some(last_name(performed).to_string())
    } else if let Some(payload) = expression(Prop::Payload) {
        Some(format!("send {payload}"))
    } else if let (Some(target), Some(value)) = (expression(Prop::Target), expression(Prop::Assigned)) {
        Some(format!("{target} := {value}"))
    } else {
        ast.text(effect, Prop::Name)
            .map(String::from)
            .or_else(|| trigger_text(ast, effect).map(|t| format!("accept {t}")))
    }
}

/// The states, transitions and start of what a StateTransitionView exposes: a state
/// machine's states at the top of the diagram, or a state drawn open with its states
/// inside, every level open.
pub fn extract_state_graph(ast: &Ast, exposed: &[NodeId]) -> DiagramGraph {
    extract_folded_state_graph(ast, exposed, &HashSet::new())
}

/// As `extract_state_graph`, with the states in `folded` drawn closed: each has a view
/// of its own one level down, which draws the states it holds.
pub fn extract_folded_state_graph(ast: &Ast, exposed: &[NodeId], folded: &HashSet<NodeId>) -> DiagramGraph {
    let mut extraction = Extraction { ast, folded, drawn: HashMap::new(), transitions: Vec::new() };
    let mut nodes = Vec::new();
    for element in exposed.iter().copied().filter(|element| is_state(ast, *element)) {
        if ast[element].ty == Type::OtherDefinition {
            nodes.extend(extraction.region(element));
        } else {
            nodes.push(extraction.state(element));
        }
    }
    let mut edges = Vec::new();
    for transition in &extraction.transitions {
        let (Some(from), Some(to)) = (extraction.box_of(transition.from), extraction.box_of(transition.to)) else {
            continue;
        };
        // One between two states inside a state drawn closed is drawn on its level below.
        if from == to && transition.from != transition.to {
            continue;
        }
        let mut edge = GraphEdge::new(format!("e{}", edges.len()), EdgeKind::Transition, from, to);
        edge.label = transition.label.clone();
        edge.element = Some(transition.element);
        edges.push(edge);
    }
    DiagramGraph { nodes, edges }
}
