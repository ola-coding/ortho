use crate::parser::ast::{Ast, NodeId, Prop, Type};

/// How a node is drawn. A definition is a box with square corners and a usage one with
/// rounded corners (§8.2.3.6); the rest have shapes of their own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeShape {
    Definition,
    Usage,
    Actor,
    Package,
    /// A package drawn as a layer of a stack: its members by name alone, in a row.
    Band,
    /// A filled dot, where a state machine starts (§8.2.3.18).
    Start,
    /// A bullseye, where a state machine is done.
    Done,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Compartment {
    /// Drawn small and grey above the lines, as the spec labels a compartment.
    pub title: Option<String>,
    pub lines: Vec<String>,
}

/// Box metrics shared by the renderer, the layouter and the extractors.
pub const BOX_HEADER_HEIGHT: f64 = 32.0;
/// A usage's corners; a definition's are square (§8.2.3.6).
pub const USAGE_RADIUS: f64 = 10.0;
pub const COMPARTMENT_LINE_HEIGHT: f64 = 15.0;
pub const COMPARTMENT_TITLE_HEIGHT: f64 = 13.0;
pub const COMPARTMENT_PADDING: f64 = 8.0;
/// Room kept for the line holding the name of the view one level down a box opens
/// and the chevron after it: under the name of a box, in its name compartment, as
/// ports may line its border, and at the bottom of a package, whose bottom-right
/// corner holds it.
pub const MARK_ROOM: f64 = 16.0;
/// The compartment of a state's `entry`, `do` and `exit` actions (§8.2.3.18).
pub const STATE_ACTIONS: &str = "state actions";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EdgeKind {
    Connection,
    Association,
    Include,
    Import,
    Decomposition,
    Dependency,
    /// A flow with no connection under it: a line of its own (§8.2.3.16).
    Flow,
    /// A transition from one state to another (§8.2.3.18).
    Transition,
}

/// How much height a box's compartments take below its header.
pub fn compartments_height(compartments: &[Compartment]) -> f64 {
    compartments.iter().fold(0.0, |sum, c| {
        sum + COMPARTMENT_PADDING
            + if c.title.is_some() { COMPARTMENT_TITLE_HEIGHT } else { 0.0 }
            + c.lines.len() as f64 * COMPARTMENT_LINE_HEIGHT
    })
}

#[derive(Clone, Debug)]
pub struct GraphPort {
    pub id: String,
    pub label: String,
    /// The `port` it stands for, which the SVG marks it with.
    pub element: Option<NodeId>,
}

#[derive(Clone, Debug)]
pub struct GraphNode {
    pub id: String,
    pub shape: NodeShape,
    /// The keyword drawn above the name, such as `part def`; empty for none.
    pub keyword: String,
    pub name: String,
    pub compartments: Vec<Compartment>,
    pub ports: Vec<GraphPort>,
    /// Nested nodes, such as the parts of an assembly; sized by the layouter, not the extractor.
    pub children: Option<Vec<GraphNode>>,
    pub width: f64,
    pub height: f64,
    /// The element whose declaration the box stands for, which the SVG marks it with.
    pub element: Option<NodeId>,
    /// The view one level down the box opens, when it has one, which the box keeps
    /// room for under its name.
    pub opens: Option<ViewLink>,
}

/// A view a box links to: the file it is rendered to, and its name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ViewLink {
    pub file: String,
    pub heading: String,
    /// What the box names the view beside the mark, if it does: a box drawn closed
    /// does, since what it holds is drawn only there, which a reader on paper has to
    /// find.
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct GraphEdge {
    pub id: String,
    pub kind: EdgeKind,
    pub source_id: String,
    pub target_id: String,
    pub source_port_id: Option<String>,
    pub target_port_id: Option<String>,
    /// Drawn beside the line as written: a keyword with its guillemets, «include».
    pub label: Option<String>,
    /// What flows along a connection (§8.2.3.16): an arrowhead on the line for each.
    pub flows: Vec<EdgeFlow>,
    /// What draws the line, a `connect`, a `flow`, an `include` or an `import`, which
    /// the SVG marks it with.
    pub element: Option<NodeId>,
}

/// A flow drawn on a connection's line.
#[derive(Clone, PartialEq, Debug)]
pub struct EdgeFlow {
    /// Its payload, or else its name.
    pub label: String,
    /// Whether it runs the way the line does, from its source to its target.
    pub forward: bool,
    /// The `flow` it stands for, which the SVG marks it with.
    pub element: Option<NodeId>,
}

impl GraphEdge {
    pub fn new(id: String, kind: EdgeKind, source_id: String, target_id: String) -> GraphEdge {
        GraphEdge {
            id,
            kind,
            source_id,
            target_id,
            source_port_id: None,
            target_port_id: None,
            label: None,
            flows: Vec::new(),
            element: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DiagramGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

impl DiagramGraph {
    /// The element of every box, nested ones included, each before what it holds.
    pub fn elements(&self) -> Vec<NodeId> {
        fn visit(nodes: &[GraphNode], elements: &mut Vec<NodeId>) {
            for node in nodes {
                elements.extend(node.element);
                visit(node.children.as_deref().unwrap_or_default(), elements);
            }
        }
        let mut elements = Vec::new();
        visit(&self.nodes, &mut elements);
        elements
    }

    /// The elements of the boxes at the top of the diagram: inside no other box, and
    /// below none in a tree.
    pub fn top_elements(&self) -> Vec<NodeId> {
        let below = |node: &GraphNode| {
            self.edges.iter().any(|edge| edge.kind == EdgeKind::Decomposition && edge.target_id == node.id)
        };
        self.nodes.iter().filter(|node| !below(node)).filter_map(|node| node.element).collect()
    }
}

impl NodeShape {
    /// Its name as text.
    pub fn name(self) -> &'static str {
        match self {
            NodeShape::Definition => "definition",
            NodeShape::Usage => "usage",
            NodeShape::Actor => "actor",
            NodeShape::Package | NodeShape::Band => "package",
            NodeShape::Start => "start",
            NodeShape::Done => "done",
        }
    }
}

impl EdgeKind {
    /// Its name as text.
    pub fn name(self) -> &'static str {
        match self {
            EdgeKind::Connection => "connection",
            EdgeKind::Association => "association",
            EdgeKind::Include => "include",
            EdgeKind::Import => "import",
            EdgeKind::Decomposition => "decomposition",
            EdgeKind::Dependency => "dependency",
            EdgeKind::Flow => "flow",
            EdgeKind::Transition => "transition",
        }
    }
}

/// The keyword of each element a view draws as a box (§8.2.3).
fn keyword(ty: Type) -> &'static str {
    match ty {
        Type::PartDef => "part def",
        Type::PartUsage => "part",
        Type::ActionDef => "action def",
        Type::ActionUsage => "action",
        Type::UseCaseDef => "use case def",
        Type::UseCaseUsage | Type::IncludeUsage => "use case",
        Type::SubjectUsage => "subject",
        _ => "",
    }
}

/// Whether a node stands for a use case, a usage or a definition.
pub fn is_use_case_node(keyword: &str) -> bool {
    keyword == "use case" || keyword == "use case def"
}

/// How SysML v2 draws an element as a box: its corners, and the keyword above its name.
pub fn box_of(ast: &Ast, element: NodeId) -> (NodeShape, &'static str) {
    let ty = ast[element].ty;
    (if ty.is_definition() { NodeShape::Definition } else { NodeShape::Usage }, keyword(ty))
}

/// An element's name, or the one an unnamed element takes on: a redefinition,
/// `part :>> engine`, is named after what it redefines, and a perform,
/// `perform providePower.generateTorque`, after what it performs, as is a state's
/// `do providePower;` and any usage that refers to what it names, `exhibit modes;`.
pub fn effective_name(ast: &Ast, id: NodeId) -> Option<&str> {
    if let Some(name) = ast.text(id, Prop::Name) {
        return Some(name);
    }
    let named = ast.texts(id, Prop::Redefines).next().or_else(|| match ast[id].ty {
        Type::PerformUsage => ast.child(id, Prop::Target).and_then(|target| ast.texts(target, Prop::Segments).last()),
        ty if ty.is_feature() => ast.text(id, Prop::Reference),
        _ => None,
    })?;
    let after_colons = named.rfind("::").map_or(0, |i| i + 2);
    let after_dot = named.rfind('.').map_or(0, |i| i + 1);
    Some(&named[after_colons.max(after_dot)..])
}

/// What a flow or a message carries, as its label writes it after `of` (§8.2.3.16): its
/// type as written, or what a payload with none subsets or redefines, `hot :> drinks`.
pub fn payload_text(ast: &Ast, flow: NodeId) -> Option<String> {
    let payload = ast.child(flow, Prop::Payload).filter(|payload| ast[*payload].ty == Type::PayloadFeature)?;
    if let Some(written) = ast.reference_of(payload, Prop::Type) {
        return Some(ast.reference_text(written).to_string());
    }
    let relations = [(Prop::Subsets, ":>"), (Prop::Redefines, ":>>"), (Prop::References, "::>")];
    let named = ast.text(payload, Prop::Name).map(String::from);
    let related = relations.into_iter().filter_map(|(prop, sign)| {
        let chains: Vec<&str> = ast.texts(payload, prop).collect();
        (!chains.is_empty()).then(|| format!("{sign} {}", chains.join(", ")))
    });
    Some(named.into_iter().chain(related).collect::<Vec<_>>().join(" "))
}

/// An element's name after those of what contains it: `Pkg::Def::usage`. A container
/// without a name adds nothing.
pub fn qualified_name(ast: &Ast, id: NodeId) -> String {
    let mut qualified = effective_name(ast, id).unwrap_or("").to_string();
    let mut container = ast[id].parent;
    while let Some(at) = container {
        if let Some(name) = effective_name(ast, at).filter(|name| !name.is_empty()) {
            qualified = format!("{name}::{qualified}");
        }
        container = ast[at].parent;
    }
    qualified
}
