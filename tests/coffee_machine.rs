//! The coffee machine example: each of its six views draws what the model says.
use ortho::diagrams::deployment::extract_deployment_graph;
use ortho::diagrams::implementation::extract_implementation_graph;
use ortho::diagrams::logical::extract_logical_graph;
use ortho::diagrams::physical::extract_physical_graph;
use ortho::diagrams::sequence::extract_sequence_model;
use ortho::diagrams::use_case::extract_use_case_graph;
use ortho::model::graph::{DiagramGraph, EdgeKind, NodeShape, is_use_case_node, qualified_name};
use ortho::model::views::{DiagramKind, diagram_kind, view_heading};
use ortho::parser::ast::{Prop, Type};
use ortho::parser::workspace::Workspace;
use ortho::pipeline::render_views;
use ortho::render::theme::LIGHT;
use std::collections::HashSet;

mod common;
use common::{all_nodes, exposed_by_view, lines_of, names, sorted_names};

/// One file per view, and the verification cases.
const ALL: &[&str] = &[
    "use-case.sysml",
    "logical.sysml",
    "implementation.sysml",
    "physical.sysml",
    "deployment.sysml",
    "process.sysml",
    "requirements.sysml",
    "verification.sysml",
];

/// The view whose file declares everything it draws, and names no other.
const SELF_CONTAINED: &[&str] = &["use-case.sysml"];

fn parse_set(files: &[&str]) -> Workspace {
    common::example("coffee-machine", files)
}

fn logical() -> (Workspace, DiagramGraph) {
    let workspace = parse_set(&["logical.sysml", "use-case.sysml"]);
    let graph = extract_logical_graph(&workspace.ast, &exposed_by_view(&workspace), &workspace.packages());
    (workspace, graph)
}

fn implementation() -> DiagramGraph {
    let workspace = parse_set(&["implementation.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    extract_implementation_graph(&workspace.ast, &exposed_by_view(&workspace))
}

fn physical() -> DiagramGraph {
    let workspace = parse_set(&["physical.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    extract_physical_graph(&workspace.ast, &exposed_by_view(&workspace))
}

#[test]
fn parses_and_links_all_eight_files_as_one_workspace() {
    let workspace = parse_set(ALL);
    let packages: Vec<_> =
        workspace.packages().into_iter().map(|p| workspace.ast.text(p, Prop::Name).unwrap()).collect();
    assert_eq!(
        packages,
        [
            "SystemUseCases",
            "Functions",
            "Apis",
            "Application",
            "Control",
            "Platform",
            "OperatingSystems",
            "Hardware",
            "Deployment",
            "MakeCappuccinoScenario",
            "SystemRequirements",
            "SystemVerification"
        ]
    );
}

#[test]
fn each_self_contained_view_parses_on_its_own() {
    // Where the chain starts: the use cases name no other view.
    for file in SELF_CONTAINED {
        parse_set(&[file]);
    }
    // The requirements name only their subject, the use cases' black box.
    parse_set(&["requirements.sysml", "use-case.sysml"]);
}

#[test]
fn use_case_view_two_drinks_of_the_one_machine() {
    let workspace = parse_set(&["use-case.sysml"]);
    let graph = extract_use_case_graph(&workspace.ast, &exposed_by_view(&workspace));
    assert_eq!(
        sorted_names(graph.nodes.iter().filter(|n| n.keyword == "use case")),
        ["makeCappuccino : OperateMachine", "makeEspresso : OperateMachine"]
    );
    // The one use case def names the machine as the subject: one box, a line to each.
    let subjects: Vec<_> = graph.nodes.iter().filter(|n| n.keyword == "subject").collect();
    assert_eq!(names(subjects.iter().copied()), ["machine : CoffeeMachine"]);
    assert_eq!(graph.edges.iter().filter(|e| e.target_id == subjects[0].id).count(), 2);

    assert_eq!(sorted_names(graph.nodes.iter().filter(|n| n.shape == NodeShape::Actor)), ["user : User"]);

    let includes: Vec<(&str, &str)> = graph
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Include)
        .map(|e| (e.source_id.as_str(), e.target_id.as_str()))
        .collect();
    assert_eq!(includes, [("SystemUseCases::makeCappuccino", "SystemUseCases::makeEspresso")]);
}

#[test]
fn logical_view_a_strict_capability_tree_naming_no_realization() {
    let (_, graph) = logical();
    // One root, making a drink: a tree has one fewer edge than nodes.
    let functions = graph.nodes.iter().filter(|n| !is_use_case_node(&n.keyword)).count();
    assert_eq!(graph.edges.iter().filter(|e| e.kind == EdgeKind::Decomposition).count(), functions - 1);

    let all = names(&graph.nodes);
    assert!(all.contains(&"heatWater"));
    assert!(all.contains(&"regulateTemperature"));
    // This view says what, not what by: no realization name reaches it. (`pumpWater`
    // is a function; `WaterPump` is the thing that does it.)
    for realization in ["Thermoblock", "WaterPump", "ControlBoard", "RecipeEngine"] {
        assert!(!all.contains(&realization), "{realization}");
    }

    let children: HashSet<&str> = graph.edges.iter().map(|e| e.target_id.as_str()).collect();
    assert_eq!(names(graph.nodes.iter().filter(|n| !children.contains(n.id.as_str()))), ["MakeBeverage"]);
}

#[test]
fn logical_view_each_tree_refines_the_use_cases_it_details_and_none_goes_unrefined() {
    let (workspace, graph) = logical();
    // The view draws the tree alone; the model ties it to the use cases.
    assert!(!graph.nodes.iter().any(|n| is_use_case_node(&n.keyword)));
    assert!(!graph.edges.iter().any(|e| e.kind == EdgeKind::Dependency));
    let refinements = common::refinements(&workspace);
    let refinements: Vec<(&str, &str)> = refinements.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(
        refinements,
        [
            ("Functions::MakeBeverage", "SystemUseCases::makeCappuccino"),
            ("Functions::MakeBeverage", "SystemUseCases::makeEspresso"),
        ]
    );
    // A use case no function tree details would be a hole in the design.
    let ast = &workspace.ast;
    let use_cases =
        workspace.packages().into_iter().find(|p| ast.text(*p, Prop::Name) == Some("SystemUseCases")).unwrap();
    let refined: HashSet<&str> = refinements.iter().map(|(_, target)| *target).collect();
    let unrefined: Vec<String> = ast
        .children(use_cases, Prop::Members)
        .filter(|m| ast[*m].ty == Type::UseCaseUsage)
        .map(|m| qualified_name(ast, m))
        .filter(|name| !refined.contains(name.as_str()))
        .collect();
    assert_eq!(unrefined, Vec::<String>::new());
}

#[test]
fn implementation_view_a_stack_each_layer_depending_on_those_below_never_the_reverse() {
    let graph = implementation();
    assert_eq!(names(&graph.nodes), ["Application", "Control", "Platform", "OperatingSystems"]);
    let imports: Vec<String> = graph.edges.iter().map(|e| format!("{} -> {}", e.source_id, e.target_id)).collect();
    // The panel's application has no control below it: it reaches the platform
    // itself, for its screens and the line to the board.
    assert_eq!(
        imports,
        ["Application -> Control", "Application -> Platform", "Control -> Platform", "Platform -> OperatingSystems"]
    );
    // An operating system for the board, and one for the touch panel's interface.
    let os = graph.nodes.iter().find(|n| n.name == "OperatingSystems").unwrap();
    assert_eq!(names(os.children.iter().flatten()), ["RealTimeOs", "EmbeddedLinux"]);

    // `sw`, the tree of deployable parts, is an instance, not a module.
    let all = names(all_nodes(&graph.nodes));
    assert!(all.contains(&"RecipeEngine"));
    assert!(!all.contains(&"sw"));
}

#[test]
fn implementation_view_the_recipe_engine_offers_one_api_and_needs_three_and_the_link() {
    let graph = implementation();
    let all = all_nodes(&graph.nodes);
    let ports = |name: &str| lines_of(all.iter().find(|n| n.name == name).unwrap(), "ports");

    // One offered, three needed: the whole of the machine's control is this module
    // calling those.
    assert_eq!(
        ports("RecipeEngine"),
        [
            "recipe : RecipeApi",
            "temperature : ~TemperatureApi",
            "brew : ~BrewApi",
            "milk : ~MilkApi",
            "link : ~LinkApi"
        ]
    );
    // The panel asks the engine, over the serial link; the engine drives the
    // controllers, and each controller its device through its driver.
    assert_eq!(ports("UiApp"), ["recipe : ~RecipeApi", "screen : ~ScreenApi", "link : ~LinkApi"]);
    assert_eq!(ports("BrewController"), ["brew : BrewApi", "devices : ~DeviceApi"]);
}

#[test]
fn physical_view_the_machine_in_four_subsystems_looms_named_by_their_interface() {
    let graph = physical();
    assert_eq!(names(&graph.nodes), ["machine : CoffeeMachine"]);
    let subsystems = graph.nodes[0].children.as_deref().unwrap();
    assert_eq!(
        names(subsystems),
        ["water : WaterSystem", "coffee : CoffeeSystem", "milk : MilkSystem", "electronics : Electronics"]
    );
    let parts: Vec<&str> = subsystems.iter().flat_map(|s| names(s.children.as_deref().unwrap())).collect();
    assert_eq!(parts.len(), 11);
    for part in ["heater : Thermoblock", "controller : ControlBoard", "milkTube : MilkTube"] {
        assert!(parts.contains(&part), "{part}");
    }
    // Interface defs label their connection rather than becoming a box.
    assert!(!parts.iter().any(|n| n.contains("ControlLink")));
    assert_eq!(graph.edges.len(), 14);
    let looms =
        graph.edges.iter().filter(|e| e.kind == EdgeKind::Connection && e.label.as_deref() == Some(": ControlLink"));
    assert_eq!(looms.count(), 6);
}

#[test]
fn realization_every_function_is_performed_by_something_and_every_part_but_the_board_performs_one() {
    let (_, logical) = logical();
    let parents: HashSet<&str> = logical.edges.iter().map(|e| e.source_id.as_str()).collect();
    let leaves =
        names(logical.nodes.iter().filter(|n| !parents.contains(n.id.as_str()) && !is_use_case_node(&n.keyword)));

    let (software, hardware) = (implementation(), physical());
    let boxes: Vec<_> = all_nodes(&software.nodes).into_iter().chain(all_nodes(&hardware.nodes)).collect();
    let performed: HashSet<&str> =
        boxes.iter().flat_map(|n| n.compartments.iter().flat_map(|c| c.lines.iter().map(String::as_str))).collect();

    // Every function has something that does it; a function nothing performs would
    // show here, as a hole in the design.
    assert_eq!(leaves.iter().filter(|leaf| !performed.contains(*leaf)).count(), 0);
    // Frothing is realized twice over, by the wand and by the program that drives
    // the wand: realization is many to many.
    let frothers = sorted_names(
        boxes.iter().copied().filter(|n| n.compartments.iter().any(|c| c.lines.iter().any(|l| l == "frothMilk"))),
    );
    assert_eq!(frothers, ["MilkController", "wand : SteamWand"]);
    // The other direction: every part inside the machine performs a function of its
    // own, except the board, whose functions are those of the software deployed on it.
    let subsystems = hardware.nodes[0].children.as_deref().unwrap();
    let parts = subsystems.iter().flat_map(|s| s.children.as_deref().unwrap());
    let idle = names(parts.filter(|n| n.compartments.is_empty()));
    assert_eq!(idle, ["controller : ControlBoard"]);
}

#[test]
fn deployment_view_each_processor_runs_its_own_operating_system() {
    let workspace = parse_set(&[
        "deployment.sysml",
        "implementation.sysml",
        "physical.sysml",
        "logical.sysml",
        "use-case.sysml",
        "requirements.sysml",
    ]);
    let graph = extract_deployment_graph(&workspace.ast, &exposed_by_view(&workspace), &workspace.packages());
    assert!(graph.edges.is_empty());
    // Both hosts are fitted in the machine's electronics, so they share its frame,
    // inside the machine's.
    assert_eq!(names(&graph.nodes), ["machine : CoffeeMachine"]);
    let electronics = graph.nodes[0].children.as_deref().unwrap();
    assert_eq!(names(electronics), ["electronics : Electronics"]);
    let hosts = electronics[0].children.as_deref().unwrap();
    let mut ids: Vec<&str> = hosts.iter().map(|n| n.id.as_str()).collect();
    ids.sort();
    assert_eq!(ids, ["Hardware::Electronics::controller", "Hardware::Electronics::display"]);
    assert!(hosts.iter().all(|h| h.keyword == "part"));
    let runs = |host: &str| -> Vec<&str> {
        let host = hosts.iter().find(|h| h.id.ends_with(host)).unwrap();
        host.compartments[0].lines.iter().map(String::as_str).collect()
    };
    // The panel runs its interface on embedded Linux; the board the recipe and the
    // control, on a real-time OS. Each reaches the other over the serial link.
    assert_eq!(
        runs("display"),
        [
            "allocated sw::display::embeddedLinux",
            "allocated sw::display::uiToolkit",
            "allocated sw::display::serialLink",
            "allocated sw::display::uiApp",
        ]
    );
    assert_eq!(runs("controller")[0], "allocated sw::controller::realTimeOs");
    assert!(runs("controller").contains(&"allocated sw::controller::serialLink"));
    let placed: Vec<&String> = hosts.iter().flat_map(|n| n.compartments.iter().flat_map(|c| &c.lines)).collect();
    assert_eq!(placed.len(), 11);
    assert_eq!(placed.iter().collect::<HashSet<_>>().len(), 11);
}

#[test]
fn deployment_view_every_module_runs_somewhere_named_after_itself() {
    // Every module of implementation.sysml is deployed, each usage named after its
    // definition, so a reader finds `UiApp` of the implementation view on the
    // deployment view as `uiApp`.
    let text = |file: &str| std::fs::read_to_string(common::repository().join("examples/coffee-machine").join(file));
    let (implementation, deployment) = (text("implementation.sysml").unwrap(), text("deployment.sysml").unwrap());
    let modules: HashSet<&str> = implementation
        .lines()
        .filter_map(|line| line.trim().strip_prefix("part def "))
        .map(|rest| rest.trim_end_matches(" {").trim_end_matches(';'))
        .collect();
    let usages: Vec<(&str, &str)> = deployment
        .lines()
        .filter_map(|line| line.trim().strip_prefix("part ")?.strip_suffix(';')?.split_once(" : "))
        .collect();
    let deployed: HashSet<&str> = usages.iter().map(|(_, ty)| ty.rsplit("::").next().unwrap()).collect();
    assert_eq!(deployed, modules);
    for (name, ty) in usages {
        let module = ty.rsplit("::").next().unwrap();
        assert_eq!(format!("{}{}", module[..1].to_lowercase(), &module[1..]), name, "{ty}");
    }
}

#[test]
fn process_view_each_message_carries_an_item_an_api_between_its_ends_carries() {
    let workspace =
        parse_set(&["process.sysml", "implementation.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    let sequence = extract_sequence_model(&workspace.ast, &exposed_by_view(&workspace));
    let graph = implementation();
    let modules = all_nodes(&graph.nodes);
    // The items each port def carries, from implementation.sysml's text.
    let text =
        std::fs::read_to_string(common::repository().join("examples/coffee-machine/implementation.sysml")).unwrap();
    let mut carries: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(def) = line.strip_prefix("port def ").and_then(|rest| rest.strip_suffix(" {")) {
            carries.push((def.to_string(), Vec::new()));
        } else if let Some((_, item)) = line.strip_suffix(';').and_then(|line| line.split_once(" : "))
            && (line.starts_with("in ") || line.starts_with("out ") || line.starts_with("inout "))
        {
            carries.last_mut().unwrap().1.push(item.to_string());
        }
    }
    let apis_of = |module: &str| -> Vec<String> {
        let Some(node) = modules.iter().find(|n| n.name == module) else { return Vec::new() };
        lines_of(node, "ports").iter().map(|port| port.rsplit(['~', ' ']).next().unwrap().to_string()).collect()
    };
    let module_of = |id: &str| {
        let lifeline = sequence.lifelines.iter().find(|l| l.id == id).unwrap();
        lifeline.label.rsplit(" : ").next().unwrap().to_string()
    };
    let mut checked = 0;
    for message in sequence.messages.iter().filter(|m| m.source_id != m.target_id) {
        let Some((_, item)) = message.label.split_once(" of ") else { continue };
        let (from, to) = (module_of(&message.source_id), module_of(&message.target_id));
        let shared = apis_of(&from)
            .into_iter()
            .filter(|api| apis_of(&to).contains(api))
            .any(|api| carries.iter().any(|(def, items)| *def == api && items.iter().any(|carried| carried == item)));
        assert!(shared, "{} from {from} to {to}: no API between them carries {item}", message.label);
        checked += 1;
    }
    assert_eq!(checked, 5);
}

#[test]
fn process_view_one_press_produces_a_cappuccino() {
    let workspace =
        parse_set(&["process.sysml", "implementation.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    let sequence = extract_sequence_model(&workspace.ast, &exposed_by_view(&workspace));
    let lifelines: Vec<&str> = sequence.lifelines.iter().map(|l| l.label.as_str()).collect();
    assert_eq!(
        lifelines,
        [
            "user : User",
            "ui : UiApp",
            "recipe : RecipeEngine",
            "temperature : TemperatureController",
            "brew : BrewController",
            "milk : MilkController",
        ]
    );
    assert_eq!(sequence.messages[0].label, "selectCappuccino");
    assert_eq!(sequence.messages.last().unwrap().label, "beverageReady");
}

#[test]
fn renders_all_seventeen_views_each_to_a_file_named_after_it() {
    let workspace = parse_set(ALL);
    let ast = &workspace.ast;
    let rendering = render_views(&workspace, &LIGHT, "diagrams").unwrap();
    assert!(rendering.skipped.is_empty());
    let files: Vec<(DiagramKind, &str)> =
        rendering.rendered.iter().map(|r| (diagram_kind(ast, r.view), r.file.as_str())).collect();
    assert_eq!(
        files,
        [
            (DiagramKind::UseCase, "use-case-view-coffee-machine.svg"),
            (DiagramKind::Logical, "logical-view-coffee-machine.svg"),
            (DiagramKind::Logical, "states-coffee-machine.svg"),
            (DiagramKind::Logical, "states-brewing.svg"),
            (DiagramKind::Implementation, "implementation-view-coffee-machine.svg"),
            (DiagramKind::Implementation, "implementation-view-application.svg"),
            (DiagramKind::Implementation, "implementation-view-control.svg"),
            (DiagramKind::Implementation, "implementation-view-platform.svg"),
            (DiagramKind::Implementation, "implementation-view-operating-systems.svg"),
            (DiagramKind::Physical, "physical-view-coffee-machine.svg"),
            (DiagramKind::Physical, "physical-view-water-system.svg"),
            (DiagramKind::Physical, "physical-view-coffee-system.svg"),
            (DiagramKind::Physical, "physical-view-milk-system.svg"),
            (DiagramKind::Physical, "physical-view-electronics.svg"),
            (DiagramKind::Deployment, "deployment-view-coffee-machine.svg"),
            (DiagramKind::Process, "process-view-coffee-machine.svg"),
            (DiagramKind::Requirements, "requirements-coffee-machine.md"),
        ]
    );
    for rendered in &rendering.rendered {
        let heading = view_heading(ast, rendered.view);
        // The table of requirements is Markdown, under the view's name; the rest are SVG.
        let starts = if rendered.file.ends_with(".md") { "# " } else { "<svg" };
        assert!(rendered.result.content.starts_with(starts), "{heading}");
        assert!(rendered.result.content.contains(heading), "{heading}");
    }
    // Each diagram names the file that declares its view.
    let physical = rendering.rendered.iter().find(|r| diagram_kind(ast, r.view) == DiagramKind::Physical).unwrap();
    assert!(physical.result.content.contains("examples/coffee-machine/physical.sysml"));

    // Every view reads on landscape A4. The machine's physical view draws its four
    // subsystems closed, each opening its own view one level down, which opens
    // nothing further.
    assert!(rendering.rendered.iter().all(|r| r.warning.is_none()));
    let svg = |file: &str| &rendering.rendered.iter().find(|r| r.file == file).unwrap().result.content;
    // Every requirement is met by something, and shown to be.
    let table = svg("requirements-coffee-machine.md");
    assert!(table.contains("18 requirements, all satisfied, all verified."));
    let top = svg("physical-view-coffee-machine.svg");
    for subsystem in ["water-system", "coffee-system", "milk-system", "electronics"] {
        assert!(top.contains(&format!("<a href=\"physical-view-{subsystem}.svg\">")), "{subsystem}");
        assert!(!svg(&format!("physical-view-{subsystem}.svg")).contains("<a href="), "{subsystem}");
    }
    assert_eq!(top.matches("<a href=").count(), 4);

    // The software too: the stack, each layer a band opening its own view.
    let stack = svg("implementation-view-coffee-machine.svg");
    for layer in ["application", "control", "platform", "operating-systems"] {
        assert!(stack.contains(&format!("<a href=\"implementation-view-{layer}.svg\">")), "{layer}");
    }
    assert_eq!(stack.matches("<a href=").count(), 4);
}
