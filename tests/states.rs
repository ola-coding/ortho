//! The logical view's state machines, drawn as SysML v2 draws states (§8.2.3.18): a
//! «state» box for each state, a dot where the machine starts, and a line with an open
//! arrowhead for each transition, labelled `trigger[guard] / effect`.
use ortho::diagrams::physical::extract_physical_graph;
use ortho::diagrams::states::{extract_folded_state_graph, extract_state_graph};
use ortho::layout::elk::{LayoutOptions, layout_graph};
use ortho::model::graph::{DiagramGraph, EdgeKind, GraphNode, NodeShape};
use ortho::model::views::{DiagramKind, Levels, declared_views, diagram_kind, exposed_elements, view_heading};
use ortho::parser::ast::NodeId;
use ortho::parser::workspace::Workspace;
use ortho::pipeline::render_views;
use ortho::render::theme::LIGHT;

mod common;
use common::{all_nodes, count, example, exposed_by_view, lines_of, names, parse_ok};

/// A machine that says each part of what a state machine can: an entry action, a
/// transition written after its state, one that sends as it fires, one after a time,
/// one into a state inside another, and where a state is done.
const MACHINE: &str = "package Machine {
    attribute def Go;
    attribute def Sig { attribute urgent : ScalarValues::Boolean; }
    action def Work { action spin; }
    state def MachineStates {
        entry; then idle;
        state idle;
        accept Go then running;
        transition first idle accept Sig then running.braking;
        state running {
            entry action warmUp; then spinning;
            do Work::spin;
            exit action coolDown;
            state spinning;
            state braking;
            transition first spinning accept after 5 then braking;
            transition first braking then done;
        }
        transition stop first running accept s : Sig if s.urgent do send Go() then idle;
    }
    view 'States' : StateTransitionView { expose MachineStates; }
    view 'States — Running' : StateTransitionView { expose MachineStates::running; }
}";

/// Every view the model declares, in the order declared.
fn all_views(workspace: &Workspace) -> Vec<NodeId> {
    workspace.documents.iter().flat_map(|document| declared_views(&workspace.ast, document.root)).collect()
}

/// The view headed `heading`, drawn as ortho draws it: each state with a view of its
/// own one level down closed.
fn drawn(workspace: &Workspace, heading: &str) -> DiagramGraph {
    let ast = &workspace.ast;
    let views = all_views(workspace);
    let view = views.iter().copied().find(|view| view_heading(ast, *view) == heading).unwrap();
    let folded = Levels::new(ast, &views).closed(view);
    extract_folded_state_graph(ast, &exposed_elements(ast, view), &folded)
}

/// Each transition, from the name of the box it starts at to the name of the one it
/// ends at, a dot or a bullseye by its shape, with its label.
fn transitions(graph: &DiagramGraph) -> Vec<(String, String, Option<String>)> {
    let nodes = all_nodes(&graph.nodes);
    let named = |id: &str| {
        let node: &GraphNode = nodes.iter().find(|node| node.id == id).unwrap();
        match node.shape {
            NodeShape::Start => "(start)".to_string(),
            NodeShape::Done => "(done)".to_string(),
            _ => node.name.clone(),
        }
    };
    assert!(graph.edges.iter().all(|edge| edge.kind == EdgeKind::Transition));
    graph.edges.iter().map(|edge| (named(&edge.source_id), named(&edge.target_id), edge.label.clone())).collect()
}

fn expected(rows: &[(&str, &str, Option<&str>)]) -> Vec<(String, String, Option<String>)> {
    rows.iter().map(|(from, to, label)| (from.to_string(), to.to_string(), label.map(String::from))).collect()
}

fn shapes(nodes: &[GraphNode]) -> Vec<NodeShape> {
    nodes.iter().map(|node| node.shape).collect()
}

#[test]
fn a_state_transition_view_is_a_logical_view() {
    let workspace = parse_ok(MACHINE);
    let views = all_views(&workspace);
    assert!(views.iter().all(|view| diagram_kind(&workspace.ast, *view) == DiagramKind::Logical));
}

#[test]
fn draws_every_state_transition_and_start_of_a_machine_every_level_open() {
    let workspace = parse_ok(MACHINE);
    let graph = extract_state_graph(&workspace.ast, &exposed_by_view(&workspace));
    assert_eq!(names(&graph.nodes), ["", "idle", "running"]);
    assert_eq!(shapes(&graph.nodes), [NodeShape::Start, NodeShape::Usage, NodeShape::Usage]);
    assert!(graph.nodes[1..].iter().all(|node| node.keyword == "state"));
    let running = &graph.nodes[2];
    // A state's actions, each by the name of what it runs.
    assert_eq!(lines_of(running, "state actions"), ["entry warmUp", "do spin", "exit coolDown"]);
    let inside = running.children.as_deref().unwrap();
    assert_eq!(names(inside), ["", "spinning", "braking", ""]);
    assert_eq!(shapes(inside), [NodeShape::Start, NodeShape::Usage, NodeShape::Usage, NodeShape::Done]);
    assert_eq!(
        transitions(&graph),
        expected(&[
            ("(start)", "idle", None),
            ("idle", "running", Some("Go")),
            ("idle", "braking", Some("Sig")),
            ("(start)", "spinning", None),
            ("spinning", "braking", Some("after 5")),
            ("braking", "(done)", None),
            ("running", "idle", Some("Sig[s.urgent] / send Go()")),
        ])
    );
}

#[test]
fn draws_a_state_with_a_view_of_its_own_closed_and_the_transitions_into_it_on_its_border() {
    let workspace = parse_ok(MACHINE);
    let graph = drawn(&workspace, "States");
    assert_eq!(names(&graph.nodes), ["", "idle", "running"]);
    assert!(graph.nodes[2].children.is_none());
    // The transition into a state inside it ends on its border; those inside it are
    // drawn one level down.
    assert_eq!(
        transitions(&graph),
        expected(&[
            ("(start)", "idle", None),
            ("idle", "running", Some("Go")),
            ("idle", "running", Some("Sig")),
            ("running", "idle", Some("Sig[s.urgent] / send Go()")),
        ])
    );
    // The view one level down draws the state it exposes open, its states inside.
    let below = drawn(&workspace, "States — Running");
    assert_eq!(names(&below.nodes), ["running"]);
    assert_eq!(names(below.nodes[0].children.as_deref().unwrap()), ["", "spinning", "braking", ""]);
    assert_eq!(
        transitions(&below),
        expected(&[
            ("(start)", "spinning", None),
            ("spinning", "braking", Some("after 5")),
            ("braking", "(done)", None),
        ])
    );
}

/// The coffee machine's logical file, and the use cases it names.
fn coffee_machine() -> Workspace {
    example("coffee-machine", &["logical.sysml", "use-case.sysml"])
}

#[test]
fn the_coffee_machine_heats_brews_and_froths_running_a_function_in_each_mode() {
    let workspace = coffee_machine();
    let graph = drawn(&workspace, "States — Coffee Machine");
    assert_eq!(names(&graph.nodes), ["", "standby", "heating", "brewing", "frothing", "dryRun"]);
    let actions: Vec<Vec<&str>> = graph.nodes.iter().map(|node| lines_of(node, "state actions")).collect();
    assert_eq!(actions, [vec![], vec![], vec!["do heatWater"], vec![], vec!["do frothMilk"], vec![]]);
    assert!(graph.nodes[3].children.is_none());
    assert_eq!(
        transitions(&graph),
        expected(&[
            ("(start)", "standby", None),
            ("standby", "heating", Some("BeverageChosen")),
            ("heating", "brewing", Some("AtTemperature")),
            ("heating", "dryRun", Some("NoWaterFlow")),
            ("brewing", "frothing", Some("[withMilk]")),
            ("brewing", "standby", Some("[not withMilk]")),
            ("frothing", "standby", Some("MilkFrothed")),
            ("dryRun", "standby", Some("TankFilled")),
        ])
    );
    // Brewing is done once the shot is poured, and the machine moves on.
    let brewing = drawn(&workspace, "States — Brewing");
    let inside = brewing.nodes[0].children.as_deref().unwrap();
    assert_eq!(names(inside), ["", "grinding", "extracting", ""]);
    assert_eq!(lines_of(&inside[2], "state actions"), ["do extractShot"]);
    assert_eq!(
        transitions(&brewing),
        expected(&[
            ("(start)", "grinding", None),
            ("grinding", "extracting", Some("DoseGround")),
            ("extracting", "(done)", Some("ShotPoured")),
        ])
    );
}

#[test]
fn reads_left_to_right_in_the_order_the_states_are_declared_each_label_above_its_line() {
    let workspace = coffee_machine();
    let graph = drawn(&workspace, "States — Coffee Machine");
    let options = LayoutOptions { rightwards: true, labelled_lines: true, ..LayoutOptions::default() };
    let laid_out = layout_graph(&graph, options).unwrap();
    let left = |name: &str| laid_out.nodes.iter().find(|node| node.name == name).unwrap().x;
    let start = laid_out.nodes.iter().find(|node| node.shape == NodeShape::Start).unwrap().x;
    assert!(start < left("standby") && left("standby") < left("heating") && left("heating") < left("brewing"));
    assert!(left("brewing") < left("frothing"));
    // A label stands above the stretch of its line it is centred on.
    for edge in laid_out.edges.iter().filter(|edge| edge.label.is_some()) {
        let label = edge.label_box.as_ref().unwrap();
        let middle = label.x + label.width / 2.0;
        let under = edge.points.windows(2).any(|pair| {
            let (from, to) = (pair[0], pair[1]);
            from.y == to.y
                && from.x.min(to.x) <= middle
                && middle <= from.x.max(to.x)
                && label.y + label.height <= from.y
        });
        assert!(under, "{:?} is not above its line", edge.label);
    }
}

#[test]
fn draws_the_start_as_a_dot_each_transition_with_an_open_arrowhead_and_when_an_action_runs_as_a_keyword() {
    let rendering = render_views(&coffee_machine(), &LIGHT, "diagrams").unwrap();
    let svg = |file: &str| &rendering.rendered.iter().find(|view| view.file == file).unwrap().result.content;
    let states = svg("states-coffee-machine.svg");
    assert!(states.starts_with("<svg data-kind=\"logical\" "));
    assert_eq!(count(states, "<circle "), 1);
    assert_eq!(count(states, "marker-end=\"url(#openArrow)\""), 8);
    assert!(states.contains(">[not withMilk]</text>"));
    assert!(states.contains(r##"<tspan font-style="italic" fill="#40657e">do</tspan> heatWater"##));
    // The state with a view of its own links to it, as any closed box does.
    assert!(states.contains("<a href=\"states-brewing.svg\">"));
    // A bullseye where a machine is done: a ring round a dot.
    let workspace = parse_ok(MACHINE);
    let rendering = render_views(&workspace, &LIGHT, "diagrams").unwrap();
    let running = &rendering.rendered.iter().find(|view| view.file == "states-running.svg").unwrap().result.content;
    let circles: Vec<&str> = running.split("<circle ").skip(1).map(|c| c.split_once("/>").unwrap().0).collect();
    assert_eq!(circles.len(), 3);
    assert_eq!(circles.iter().filter(|circle| circle.contains("fill=\"none\"")).count(), 1);
}

#[test]
fn a_part_lists_the_state_machines_it_exhibits() {
    let workspace =
        example("coffee-machine", &["physical.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    let graph = extract_physical_graph(&workspace.ast, &exposed_by_view(&workspace));
    assert_eq!(lines_of(&graph.nodes[0], "exhibit states"), ["machineStates : MachineStates"]);
}
