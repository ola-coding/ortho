//! Drill-down views: a model split into a view per level, each box opening the view
//! one level down that shows what it holds.
use ortho::diagrams::deployment::extract_deployment_graph;
use ortho::diagrams::implementation::{extract_folded_implementation_graph, extract_implementation_graph};
use ortho::diagrams::logical::{extract_folded_logical_graph, extract_logical_graph};
use ortho::diagrams::physical::{extract_folded_physical_graph, extract_physical_graph};
use ortho::diagrams::use_case::extract_use_case_graph;
use ortho::model::graph::{EdgeKind, GraphNode};
use ortho::model::views::{
    DiagramKind, Levels, declared_views, diagram_kind, exposed_elements, name_seen_from, view_heading,
};
use ortho::parser::ast::NodeId;
use ortho::parser::workspace::{Severity, Workspace};
use ortho::pipeline::render_views;
use ortho::render::theme::LIGHT;

mod common;
use common::{all_nodes, lines_of, names, parse_ok, repository};

/// Every view the model declares, in the order declared.
fn all_views(workspace: &Workspace) -> Vec<NodeId> {
    workspace.documents.iter().flat_map(|document| declared_views(&workspace.ast, document.root)).collect()
}

/// The view headed `heading`.
fn view(workspace: &Workspace, heading: &str) -> NodeId {
    let found = all_views(workspace).into_iter().find(|view| view_heading(&workspace.ast, *view) == heading);
    found.unwrap_or_else(|| panic!("no view '{heading}'"))
}

/// Each box the view headed `heading` draws that opens another view, by the name drawn
/// in it, with the heading of the view it opens.
fn opened(workspace: &Workspace, heading: &str) -> Vec<(String, String)> {
    let ast = &workspace.ast;
    let levels = Levels::new(ast, &all_views(workspace));
    let view = view(workspace, heading);
    let exposed = exposed_elements(ast, view);
    let graph = match diagram_kind(ast, view) {
        DiagramKind::UseCase => extract_use_case_graph(ast, &exposed),
        DiagramKind::Logical => extract_logical_graph(ast, &exposed, &workspace.packages()),
        DiagramKind::Implementation => extract_implementation_graph(ast, &exposed),
        DiagramKind::Physical => extract_physical_graph(ast, &exposed),
        DiagramKind::Deployment => extract_deployment_graph(ast, &exposed, &workspace.packages()),
        kind => panic!("{kind:?} draws no boxes here"),
    };
    let opened = levels.opened(view, &graph);
    all_nodes(&graph.nodes)
        .into_iter()
        .filter_map(|node| {
            let opens = opened.get(&node.element?)?;
            Some((node.name.clone(), view_heading(ast, *opens).to_string()))
        })
        .collect()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected.iter().map(|(name, heading)| (name.to_string(), heading.to_string())).collect()
}

/// The survey drone, with a view of its own for the drone and for the ground station,
/// as docs/drill-down-views.md splits it.
fn survey_drone_in_levels() -> Workspace {
    let folder = repository().join("examples/survey-drone");
    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sysml"))
        .collect();
    files.sort();
    let mut sources: Vec<(String, String)> = files
        .iter()
        .map(|path| (path.to_string_lossy().into_owned(), std::fs::read_to_string(path).unwrap()))
        .collect();
    sources.push((
        "levels.sysml".to_string(),
        "package Levels {
            private import Hardware::*;
            private import StandardViewDefinitions::*;

            view 'Physical view — Drone' : InterconnectionView {
                expose system::drone;
            }
            view 'Physical view — Ground station' : InterconnectionView {
                expose system::ground;
            }
        }"
        .to_string(),
    ));
    let workspace = Workspace::build(sources).unwrap_or_else(|failures| panic!("{failures:?}"));
    assert_eq!(workspace.reported(Severity::Error), Vec::<String>::new());
    workspace
}

#[test]
fn a_part_opens_the_view_of_the_same_kind_that_exposes_it() {
    let workspace = survey_drone_in_levels();
    let drone = ("drone : SurveyDrone", "Physical view — Drone");
    let ground = ("ground : GroundStation", "Physical view — Ground station");
    assert_eq!(opened(&workspace, "Physical view — Survey Drone"), pairs(&[drone, ground]));
    // The deployment view draws them too, as the devices the computers are fitted
    // in, but for another concern: which hardware runs which software. A physical
    // view is no level below it, so they open nothing there.
    assert_eq!(opened(&workspace, "Deployment view — Survey Drone"), pairs(&[]));
    // One level down, the drone is what the view exposes: it opens nothing, and
    // neither does the system's view above it, which no box here stands for.
    assert_eq!(opened(&workspace, "Physical view — Drone"), pairs(&[]));
    assert_eq!(opened(&workspace, "Physical view — Ground station"), pairs(&[]));
}

#[test]
fn a_branch_of_a_function_tree_opens_the_view_of_that_branch() {
    let workspace = parse_ok(
        "package Functions {
            action def MakeBeverage {
                action prepareWater {
                    action pumpWater;
                    action heatWater;
                }
                action brew;
            }
            view 'Logical view' : GeneralView { expose MakeBeverage; }
            view 'Prepare water' : GeneralView { expose MakeBeverage::prepareWater; }
        }",
    );
    assert_eq!(opened(&workspace, "Logical view"), pairs(&[("prepareWater", "Prepare water")]));
    assert_eq!(opened(&workspace, "Prepare water"), pairs(&[]));
}

#[test]
fn a_package_opens_a_view_that_exposes_only_some_of_what_its_own_view_does() {
    // Each layer of software is a package of its own, and each is exposed, so the view
    // of one layer exposes a package the view of all of them exposes too.
    let workspace = parse_ok(
        "package Application { part def RecipeEngine; }
        package Control { part def BrewController; }
        view 'Requirements' : GridView { expose Application; }
        view 'Implementation view' : GeneralView { expose Application; expose Control; }
        view 'Application layer' : GeneralView { expose Application; }
        view 'Both layers again' : GeneralView { expose Control; expose Application; }",
    );
    // A table of requirements draws no box to open. The view of both layers, declared
    // again, stands beside the first, not below it.
    assert_eq!(opened(&workspace, "Implementation view"), pairs(&[("Application", "Application layer")]));
    assert_eq!(opened(&workspace, "Both layers again"), pairs(&[("Application", "Application layer")]));
    // The views of both layers expose more, so they stand above it.
    assert_eq!(opened(&workspace, "Application layer"), pairs(&[]));
}

#[test]
fn of_two_views_below_the_one_declared_first_opens_a_box() {
    let workspace = parse_ok(
        "package Hardware {
            part def Radio;
            part def Drone { part radio : Radio; }
            part def System { part drone : Drone; }
            part system : System;
            view 'System' : InterconnectionView { expose system; }
            view 'Drone power' : InterconnectionView { expose system::drone; }
            view 'Drone data' : InterconnectionView { expose system::drone; }
            view 'Radio states' : StateTransitionView { expose system::drone::radio; }
        }",
    );
    // ortho draws no state transition view, so the radio opens nothing.
    assert_eq!(opened(&workspace, "System"), pairs(&[("drone : Drone", "Drone power")]));
    // Two views of the drone stand side by side, and open neither the other.
    assert_eq!(opened(&workspace, "Drone power"), pairs(&[]));
    assert_eq!(opened(&workspace, "Drone data"), pairs(&[]));
}

/// The SVG of each view a model renders to, by its file.
fn rendered(workspace: &Workspace) -> Vec<(String, String)> {
    let rendering = render_views(workspace, &LIGHT, "diagrams").unwrap();
    rendering.rendered.into_iter().map(|view| (view.file, view.result.content)).collect()
}

/// Each box of an SVG that links to another view: the line that declares the box,
/// and the file it links to.
fn links(svg: &str) -> Vec<(usize, String)> {
    svg.split("<g data-file=\"")
        .skip(1)
        .filter_map(|group| {
            let line = group.split_once("data-line=\"")?.1.split_once('"')?.0.parse().ok()?;
            let href = group.split_once("<a href=\"")?.1.split_once('"')?.0;
            Some((line, href.to_string()))
        })
        .collect()
}

#[test]
fn links_a_box_with_a_view_of_its_own_to_that_views_file() {
    let views = rendered(&survey_drone_in_levels());
    let svg = |file: &str| &views.iter().find(|(written, _)| written == file).unwrap().1;
    // `part drone : SurveyDrone;` and `part ground : GroundStation;`, on lines 166 and 167.
    let below =
        vec![(166, "physical-view-drone.svg".to_string()), (167, "physical-view-ground-station.svg".to_string())];
    assert_eq!(links(svg("physical-view-survey-drone.svg")), below);
    assert!(svg("physical-view-survey-drone.svg").contains("<title>Open Physical view — Drone</title>"));
    // Drawn closed, the drone names its view beside the mark, for a reader on paper,
    // without the lead-in both views' names share.
    assert!(svg("physical-view-survey-drone.svg").contains(">Drone</text>"));
    // Every other view of the model, the drone's own and the deployment view
    // included, links nowhere.
    for (file, content) in &views {
        if file != "physical-view-survey-drone.svg" {
            assert!(!content.contains("<a href"), "{file} links to a view");
        }
    }
}

#[test]
fn makes_room_for_the_mark_in_a_box_that_holds_nothing_else() {
    let model = |levels: &str| {
        parse_ok(&format!(
            "package Hardware {{
                part def Radio;
                part def System {{ part radio : Radio; }}
                part system : System;
                view 'System' : InterconnectionView {{ expose system; }}
                {levels}
            }}"
        ))
    };
    let radio = |workspace: &Workspace| {
        let views = rendered(workspace);
        let svg = &views.iter().find(|(file, _)| file == "system.svg").unwrap().1;
        let group = svg.split("<g data-file=\"").find(|group| group.contains(">radio : Radio<")).unwrap();
        group.split_once("height=\"").unwrap().1.split_once('"').unwrap().0.parse::<f64>().unwrap()
    };
    let alone = radio(&model(""));
    let with_its_own = radio(&model("view 'Radio' : InterconnectionView { expose system::radio; }"));
    assert_eq!(with_its_own - alone, 20.0);
}

#[test]
fn draws_a_part_with_a_view_of_its_own_closed_with_its_parts_listed() {
    let workspace = survey_drone_in_levels();
    let ast = &workspace.ast;
    let levels = Levels::new(ast, &all_views(&workspace));
    let view = view(&workspace, "Physical view — Survey Drone");
    let graph = extract_folded_physical_graph(ast, &exposed_elements(ast, view), &levels.closed(view));
    let nodes = all_nodes(&graph.nodes);
    assert_eq!(
        names(nodes.iter().copied()),
        ["system : SurveyDroneSystem", "drone : SurveyDrone", "ground : GroundStation"]
    );
    assert_eq!(lines_of(nodes[2], "parts"), ["tablet : OperatorTablet", "radio : IpRadio"]);
    // What connects and flows inside the drone is drawn one level down. The radio
    // link reaches into both, so it lands on their borders, at a port named by the
    // path to the radio's.
    let [link] = &graph.edges[..] else { panic!("{:?}", graph.edges) };
    assert_eq!(link.label.as_deref(), Some(": RadioLink"));
    let port = |node: &GraphNode, id: &Option<String>| {
        node.ports.iter().find(|port| Some(&port.id) == id.as_ref()).map(|port| port.label.clone())
    };
    assert_eq!(port(nodes[1], &link.source_port_id).as_deref(), Some("radio.rf"));
    assert_eq!(port(nodes[2], &link.target_port_id).as_deref(), Some("radio.rf"));
}

#[test]
fn draws_every_level_of_a_view_that_asks_for_them() {
    let model = |expose: &str| {
        parse_ok(&format!(
            "package Hardware {{
                part def Radio;
                part def Drone {{ part radio : Radio; }}
                part def System {{ part drone : Drone; }}
                part system : System;
                view 'System' : InterconnectionView {{ expose {expose}; }}
                view 'Drone' : InterconnectionView {{ expose system::drone; }}
            }}"
        ))
    };
    let system =
        |workspace: &Workspace| rendered(workspace).into_iter().find(|(file, _)| file == "system.svg").unwrap().1;
    let folded = system(&model("system"));
    assert!(folded.contains(">parts</text>") && folded.contains(">radio : Radio</text>"));
    let boxes = |svg: &str| svg.matches("<g data-file=").count();
    assert_eq!(boxes(&folded), 2, "the system, and the drone closed, its radio listed");
    // `::**` exposes every level below (§7.26.2): the drone is drawn open, and still
    // opens its own view.
    assert!(folded.contains(">Drone</text>"), "a closed box names its view");
    let open = system(&model("system::**"));
    assert_eq!(boxes(&open), 3);
    assert!(open.contains("<a href=\"drone.svg\">"));
    assert!(!open.contains(">Drone</text>"), "an open box draws what it holds, so it names no view");
}

#[test]
fn names_the_view_a_box_opens_without_the_lead_in_both_names_share() {
    let here = "Physical view — Survey Drone";
    assert_eq!(name_seen_from(here, "Physical view — Drone"), "Drone");
    assert_eq!(name_seen_from(here, "Physical view — Ground station"), "Ground station");
    // The lead-in ends at a separator, so what follows it is kept whole.
    assert_eq!(name_seen_from("Physical view — Drone", "Physical view — Drone propulsion"), "Drone propulsion");
    // A name that is the lead-in itself shares it.
    assert_eq!(name_seen_from("Logical view", "Logical view — Prepare water"), "Prepare water");
    assert_eq!(name_seen_from("Fysisk vy: Drönare", "Fysisk vy: Radio"), "Radio");
    assert_eq!(name_seen_from("Hardware - Drone", "Hardware - Radio"), "Radio");
    // A hyphen inside a word separates nothing.
    assert_eq!(name_seen_from("Wi-Fi router", "Wi-Fi antenna"), "Wi-Fi antenna");
    // Nothing shared, or nothing after it, and the name is kept whole.
    assert_eq!(name_seen_from("Drone hardware", "Physical view — Radio"), "Physical view — Radio");
    assert_eq!(name_seen_from("Physical view: Drone", "Physical view:"), "Physical view:");
}

/// A tree with a view for one branch, and a refinement from a function in that branch
/// to the use case the view above draws.
const BRANCHED: &str = "
    package SystemUseCases {
        use case def Brew;
    }
    package Functions {
        private import ModelingMetadata::*;
        action def MakeBeverage {
            action prepareWater {
                action pumpWater;
                action heatWater;
            }
            action brew;
        }
        #refinement dependency MakeBeverage::prepareWater::heatWater to SystemUseCases::Brew;
        view 'Logical view' : GeneralView { expose MakeBeverage; expose SystemUseCases::Brew; }
        view 'Logical view — Prepare water' : GeneralView { expose MakeBeverage::prepareWater; }
    }
";

#[test]
fn draws_a_branch_with_a_view_of_its_own_closed_with_its_functions_listed() {
    let workspace = parse_ok(BRANCHED);
    let ast = &workspace.ast;
    let levels = Levels::new(ast, &all_views(&workspace));
    let upper = view(&workspace, "Logical view");
    let exposed = exposed_elements(ast, upper);
    let graph = extract_folded_logical_graph(ast, &exposed, &workspace.packages(), &levels.closed(upper));
    assert_eq!(names(graph.nodes.iter()), ["MakeBeverage", "prepareWater", "brew", "Brew"]);
    // Closed, the branch is its box alone, as other tools draw a function whose
    // decomposition is elsewhere: the functions under it are not listed.
    assert!(graph.nodes[1].compartments.is_empty());
    let edges: Vec<(EdgeKind, &str, &str)> =
        graph.edges.iter().map(|e| (e.kind, e.source_id.as_str(), e.target_id.as_str())).collect();
    // The branch is drawn one level down; the refinement from inside it starts at
    // the closed function.
    assert_eq!(
        edges,
        [
            (EdgeKind::Decomposition, "Functions::MakeBeverage", "Functions::MakeBeverage::prepareWater"),
            (EdgeKind::Decomposition, "Functions::MakeBeverage", "Functions::MakeBeverage::brew"),
            (EdgeKind::Dependency, "Functions::MakeBeverage::prepareWater", "SystemUseCases::Brew"),
        ]
    );
    // The view of the branch draws it in full, and the closed box names it.
    let views = rendered(&workspace);
    let svg = |file: &str| &views.iter().find(|(written, _)| written == file).unwrap().1;
    assert!(svg("logical-view.svg").contains(">Prepare water</text>"));
    assert!(svg("logical-view-prepare-water.svg").contains(">heatWater</text>"));
    // `::**` asks for every level: the branch is drawn open, and still marked.
    let open = parse_ok(&BRANCHED.replace("expose MakeBeverage;", "expose MakeBeverage::**;"));
    let views = rendered(&open);
    let all = &views.iter().find(|(written, _)| written == "logical-view.svg").unwrap().1;
    assert_eq!(all.matches("<g data-file=").count(), 6, "every function, and the use case");
    assert!(all.contains("<a href=\"logical-view-prepare-water.svg\">"));
}

#[test]
fn draws_a_package_with_a_view_of_its_layer_closed_with_its_modules_listed() {
    // Each layer is a package exposed by the view of all of them, and one has a view
    // of its own. A package inside it imports from the other layer.
    let workspace = parse_ok(
        "package Application {
            part def RecipeEngine;
            package Recipes {
                private import Control::*;
                part def Recipe;
            }
        }
        package Control {
            private import Application::*;
            part def BrewController;
        }
        view 'Implementation view' : GeneralView { expose Application; expose Control; }
        view 'Implementation view — Application' : GeneralView { expose Application; }",
    );
    let ast = &workspace.ast;
    let levels = Levels::new(ast, &all_views(&workspace));
    let upper = view(&workspace, "Implementation view");
    let graph = extract_folded_implementation_graph(ast, &exposed_elements(ast, upper), &levels.closed(upper));
    let [application, control] = &graph.nodes[..] else { panic!("{:?}", names(graph.nodes.iter())) };
    // The layer with a view of its own lists its modules, and its package of them; the
    // other is drawn open, its module inside it.
    assert!(application.children.is_none());
    assert_eq!(lines_of(application, "members"), ["RecipeEngine", "package Recipes"]);
    assert_eq!(names(control.children.iter().flatten()), ["BrewController"]);
    // The import from inside the closed layer is drawn from it.
    let imports: Vec<(&str, &str)> = graph.edges.iter().map(|e| (e.source_id.as_str(), e.target_id.as_str())).collect();
    assert_eq!(imports, [("Application", "Control"), ("Control", "Application")]);
    // The view of the layer draws it open, and the closed package names it.
    let views = rendered(&workspace);
    let svg = |file: &str| &views.iter().find(|(written, _)| written == file).unwrap().1;
    assert!(svg("implementation-view.svg").contains(">Application</text>\n        <g"));
    assert!(svg("implementation-view-application.svg").contains(">RecipeEngine</text>"));
}
