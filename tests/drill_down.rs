//! Drill-down views: a model split into a view per level, each box opening the view
//! one level down that shows what it holds.
use ortho::diagrams::deployment::extract_deployment_graph;
use ortho::diagrams::implementation::{extract_folded_implementation_graph, extract_implementation_graph};
use ortho::diagrams::logical::{extract_folded_logical_graph, extract_logical_graph};
use ortho::diagrams::physical::{extract_folded_physical_graph, extract_physical_graph};
use ortho::diagrams::states::extract_state_graph;
use ortho::diagrams::use_case::extract_use_case_graph;
use ortho::layout::PORT_SIZE;
use ortho::model::graph::{EdgeKind, GraphNode, MARK_ROOM, NodeShape};
use ortho::model::views::{
    DiagramKind, Levels, StandardView, declared_views, diagram_kind, exposed_elements, name_seen_from, standard_view,
    view_heading,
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
        DiagramKind::Logical if standard_view(ast, view) == Some(StandardView::StateTransitionView) => {
            extract_state_graph(ast, &exposed)
        }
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

/// The survey drone example, its views split by level: the system's physical view
/// above the drone's and the ground station's.
fn survey_drone() -> Workspace {
    let folder = repository().join("examples/survey-drone");
    let mut files: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sysml"))
        .collect();
    files.sort();
    let sources: Vec<(String, String)> = files
        .iter()
        .map(|path| (path.to_string_lossy().into_owned(), std::fs::read_to_string(path).unwrap()))
        .collect();
    let workspace = Workspace::build(sources).unwrap_or_else(|failures| panic!("{failures:?}"));
    assert_eq!(workspace.reported(Severity::Error), Vec::<String>::new());
    workspace
}

/// The line of the survey drone's physical.sysml that `declares`.
fn physical_line(declares: &str) -> usize {
    let text = std::fs::read_to_string(repository().join("examples/survey-drone/physical.sysml")).unwrap();
    text.lines().position(|line| line.trim() == declares).unwrap() + 1
}

#[test]
fn a_part_opens_the_view_of_the_same_kind_that_exposes_it() {
    let workspace = survey_drone();
    let drone = ("drone : SurveyDrone", "Physical view — Drone");
    let ground = ("ground : GroundStation", "Physical view — Ground station");
    assert_eq!(opened(&workspace, "Physical view — Survey Drone"), pairs(&[drone, ground]));
    // The deployment view draws the drone too, as the device its computers are
    // fitted in, but for another concern: which hardware runs which software. A
    // physical view is no level below it, so the drone opens nothing there.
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
            view 'Radio flows' : ActionFlowView { expose system::drone::radio; }
        }",
    );
    // ortho draws no action flow view, so the radio opens nothing.
    assert_eq!(opened(&workspace, "System"), pairs(&[("drone : Drone", "Drone power")]));
    // Two views of the drone stand side by side, and open neither the other.
    assert_eq!(opened(&workspace, "Drone power"), pairs(&[]));
    assert_eq!(opened(&workspace, "Drone data"), pairs(&[]));
}

#[test]
fn a_state_machine_and_a_function_tree_each_have_levels_of_their_own() {
    let workspace = parse_ok(
        "package Machine {
            action def Make { action heat; action brew; }
            state def MachineStates {
                entry; then idle;
                state idle;
                state busy {
                    entry; then heating;
                    state heating { do Make::heat; }
                }
                transition first idle then busy;
            }
            view 'Functions' : GeneralView { expose Make; }
            view 'Functions — Heat' : GeneralView { expose Make::heat; }
            view 'States' : StateTransitionView { expose MachineStates; }
            view 'States — Busy' : StateTransitionView { expose MachineStates::busy; }
        }",
    );
    // Both are logical views, but a state opens the states it holds, never a branch
    // of functions, and a function a branch, never a state machine.
    assert_eq!(diagram_kind(&workspace.ast, view(&workspace, "States")), DiagramKind::Logical);
    assert_eq!(opened(&workspace, "States"), pairs(&[("busy", "States — Busy")]));
    assert_eq!(opened(&workspace, "Functions"), pairs(&[("heat", "Functions — Heat")]));
    assert_eq!(opened(&workspace, "States — Busy"), pairs(&[]));
    let levels = Levels::new(&workspace.ast, &all_views(&workspace));
    let closed = |heading: &str| {
        let mut names: Vec<String> = levels
            .closed(view(&workspace, heading))
            .into_iter()
            .map(|element| workspace.ast.text(element, ortho::parser::ast::Prop::Name).unwrap_or("").to_string())
            .collect();
        names.sort();
        names
    };
    assert_eq!(closed("States"), ["busy"]);
    assert_eq!(closed("Functions"), ["heat"]);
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
    let views = rendered(&survey_drone());
    let svg = |file: &str| &views.iter().find(|(written, _)| written == file).unwrap().1;
    let below = vec![
        (physical_line("part drone : SurveyDrone;"), "physical-view-drone.svg".to_string()),
        (physical_line("part ground : GroundStation;"), "physical-view-ground-station.svg".to_string()),
    ];
    assert_eq!(links(svg("physical-view-survey-drone.svg")), below);
    assert!(svg("physical-view-survey-drone.svg").contains("<title>Open Physical view — Drone</title>"));
    // Drawn closed, the drone names its view beside the mark, for a reader on paper,
    // without the lead-in both views' names share.
    assert!(svg("physical-view-survey-drone.svg").contains(">Drone</text>"));
    // The views one level down link nowhere, nor do the deployment views, which
    // have no levels.
    for (file, content) in &views {
        if file.starts_with("physical-view-") && file != "physical-view-survey-drone.svg"
            || file.starts_with("deployment-")
        {
            assert!(!content.contains("<a href"), "{file} links to a view");
        }
    }
}

#[test]
fn sets_the_mark_on_a_line_under_the_name_clear_of_a_port_on_the_border() {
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
        svg.split("<g data-file=\"").find(|group| group.contains(">radio : Radio<")).unwrap().to_string()
    };
    let number = |text: &str, after: &str| -> f64 {
        text.split_once(after).unwrap().1.split_once('"').unwrap().0.parse().unwrap()
    };
    let alone = radio(&model(""));
    let with_its_own = radio(&model("view 'Radio' : InterconnectionView { expose system::radio; }"));
    assert_eq!(number(&with_its_own, "height=\"") - number(&alone, "height=\""), MARK_ROOM);
    // The mark, 8 high, stands under the name, and a port on the bottom border,
    // reaching half its size into the box, stops 6 short of it, as it does of the
    // last line a box lists.
    let top = number(&with_its_own, " y=\"");
    let bottom = top + number(&with_its_own, "height=\"");
    let name = number(with_its_own.split_once(">radio : Radio<").unwrap().0.rsplit_once("<text").unwrap().1, " y=\"");
    // The chevron's tip, `L{x},{y}`, is the middle of its line.
    let link = with_its_own.split_once("<a href=").unwrap().1;
    let tip = link.split_once("<path d=\"M").unwrap().1.split_once(" L").unwrap().1;
    let mark: f64 = tip.split_once(',').unwrap().1.split_once(' ').unwrap().0.parse().unwrap();
    assert!(
        name < mark && mark + 4.0 + 6.0 <= bottom - PORT_SIZE / 2.0,
        "name at {name}, mark at {mark}, bottom at {bottom}"
    );
}

#[test]
fn draws_a_part_with_a_view_of_its_own_closed_with_its_parts_listed() {
    let workspace = survey_drone();
    let ast = &workspace.ast;
    let levels = Levels::new(ast, &all_views(&workspace));
    let view = view(&workspace, "Physical view — Survey Drone");
    let graph = extract_folded_physical_graph(ast, &exposed_elements(ast, view), &levels.closed(view));
    let nodes = all_nodes(&graph.nodes);
    assert_eq!(
        names(nodes.iter().copied()),
        ["system : SurveyDroneSystem", "drone : SurveyDrone", "ground : GroundStation", "cloud : CloudCompute"]
    );
    assert_eq!(lines_of(nodes[2], "parts"), ["gcs : GroundControlStation", "base : RtkBase", "radio : IpRadio"]);
    // What connects and flows inside the drone is drawn one level down. The radio
    // link and the Wi-Fi reach into the closed parts, so they land on their
    // borders, at a port named by the path to the one inside.
    assert_eq!(graph.edges.len(), 2);
    let link = graph.edges.iter().find(|edge| edge.label.as_deref() == Some(": RadioLink")).unwrap();
    let port = |node: &GraphNode, id: &Option<String>| {
        node.ports.iter().find(|port| Some(&port.id) == id.as_ref()).map(|port| port.label.clone())
    };
    assert_eq!(port(nodes[1], &link.source_port_id).as_deref(), Some("radio.rf"));
    assert_eq!(port(nodes[2], &link.target_port_id).as_deref(), Some("radio.rf"));
    let wifi = graph.edges.iter().find(|edge| edge.label.is_none()).unwrap();
    assert_eq!(port(nodes[2], &wifi.source_port_id).as_deref(), Some("gcs.wifi"));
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
    let lines = all.matches("<polyline class=\"hit\"").count();
    assert_eq!(all.matches("<g data-file=").count() - lines, 6, "every function, and the use case");
    assert_eq!(lines, 5, "each branch, and the refinement, opens its line too");
    assert!(all.contains("<a href=\"logical-view-prepare-water.svg\">"));
}

#[test]
fn draws_a_layer_with_a_view_of_its_own_as_a_band_of_its_members_by_name() {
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
    // The layer with a view of its own is a band: its module and its package of them
    // by name alone, which its view draws in full. The other, with no view below,
    // is a band too, its module drawn in full.
    assert_eq!(application.shape, NodeShape::Band);
    let members = application.children.as_deref().unwrap();
    assert_eq!(names(members), ["RecipeEngine", "Recipes"]);
    assert!(members.iter().all(|member| member.compartments.is_empty() && member.children.is_none()));
    assert_eq!(control.shape, NodeShape::Band);
    assert_eq!(names(control.children.iter().flatten()), ["BrewController"]);
    // The import from inside the closed layer is drawn from it.
    let imports: Vec<(&str, &str)> = graph.edges.iter().map(|e| (e.source_id.as_str(), e.target_id.as_str())).collect();
    assert_eq!(imports, [("Application", "Control"), ("Control", "Application")]);
    // The view of the layer draws it open, and the closed package names it.
    let views = rendered(&workspace);
    let svg = |file: &str| &views.iter().find(|(written, _)| written == file).unwrap().1;
    assert!(svg("implementation-view.svg").contains(">Application</text>\n        <g"));
    assert!(svg("implementation-view-application.svg").contains(">RecipeEngine</text>"));
    // The band opens its layer's view, and what it shows opens nothing: one level at
    // a time.
    assert_eq!(svg("implementation-view.svg").matches("<a href=").count(), 1);
}

#[test]
fn draws_bands_only_where_the_layers_stack() {
    // The packages' shapes, at the top of a view of all of them, each with a view of
    // its own: a band each where they stack, a list each where they stand side by side.
    let shapes = |imports: [&str; 4]| -> Vec<NodeShape> {
        let workspace = parse_ok(&format!(
            "package A {{ {} part def A1; part def A2; }}
             package B {{ {} part def B1; }}
             package C {{ {} part def C1; part def C2; }}
             package D {{ {} part def D1; }}
             view 'Implementation view' : GeneralView {{ expose A; expose B; expose C; expose D; }}
             view 'A' : GeneralView {{ expose A; }}
             view 'B' : GeneralView {{ expose B; }}
             view 'C' : GeneralView {{ expose C; }}
             view 'D' : GeneralView {{ expose D; }}",
            imports[0], imports[1], imports[2], imports[3]
        ));
        let ast = &workspace.ast;
        let levels = Levels::new(ast, &all_views(&workspace));
        let all = view(&workspace, "Implementation view");
        let graph = extract_folded_implementation_graph(ast, &exposed_elements(ast, all), &levels.closed(all));
        graph.nodes.iter().map(|node| node.shape).collect()
    };
    let (band, list) = (NodeShape::Band, NodeShape::Package);
    // Each imports the next: a stack, A above B above C above D.
    let chain = ["private import B;", "private import C;", "private import D;", ""];
    assert_eq!(shapes(chain), [band; 4]);
    // An import past a layer as well still leaves each on a level of its own.
    let relaxed = ["private import B; private import C;", "private import C;", "private import D;", ""];
    assert_eq!(shapes(relaxed), [band; 4]);
    // Nothing imported between them: four domains side by side.
    assert_eq!(shapes(["", "", "", ""]), [list; 4]);
    // B and C both below A and above D: two on one level.
    let fork = ["private import B; private import C;", "private import D;", "private import D;", ""];
    assert_eq!(shapes(fork), [list; 4]);
}

#[test]
fn lines_up_a_stack_and_runs_an_import_that_skips_a_layer_down_its_side() {
    // A above B above C, each with a view of its own. A also imports C, past B, and
    // C imports A back.
    let workspace = parse_ok(
        "package A { private import B; private import C; part def A1; part def A2; }
         package B { private import C; part def B1; }
         package C { private import A; part def C1; part def C2; part def C3; }
         view 'Implementation view' : GeneralView { expose A; expose B; expose C; }
         view 'A' : GeneralView { expose A; }
         view 'B' : GeneralView { expose B; }
         view 'C' : GeneralView { expose C; }",
    );
    let views = rendered(&workspace);
    let svg = &views.iter().find(|(file, _)| file == "implementation-view.svg").unwrap().1;
    let number = |text: &str, attribute: &str| -> f64 {
        text.split_once(&format!("{attribute}=\"")).unwrap().1.split_once('"').unwrap().0.parse().unwrap()
    };
    // Each band's outline below its tab: its left edge and its width.
    let band = |name: &str| -> (f64, f64) {
        let group = svg.split("<g data-file=").find(|group| group.contains(&format!("\">{name}</text>"))).unwrap();
        let body = group.split("<rect ").nth(2).unwrap();
        (number(body, "x"), number(body, "width"))
    };
    let (a, b, c) = (band("A"), band("B"), band("C"));
    // In one column, equally wide.
    assert!(a == b && b == c, "{a:?} {b:?} {c:?}");
    let (left, right) = (a.0, a.0 + a.1);
    let lines: Vec<Vec<(f64, f64)>> = svg
        .split("<polyline points=\"")
        .skip(1)
        .map(|rest| {
            let points = rest.split_once('"').unwrap().0;
            points
                .split(' ')
                .map(|point| {
                    let (x, y) = point.split_once(',').unwrap();
                    (x.parse().unwrap(), y.parse().unwrap())
                })
                .collect()
        })
        .collect();
    assert_eq!(lines.len(), 4);
    // Two straight down the middle, from one layer to the next; one down the right,
    // past B; one back up the left.
    let middle = (left + right) / 2.0;
    let straight = lines.iter().filter(|line| line.len() == 2 && line.iter().all(|p| (p.0 - middle).abs() < 0.01));
    assert_eq!(straight.count(), 2);
    assert!(lines.iter().any(|line| line.len() == 4 && line[1].0 > right && line[3].1 > line[0].1));
    assert!(lines.iter().any(|line| line.len() == 4 && line[1].0 < left && line[3].1 < line[0].1));
}

#[test]
fn lines_up_a_stack_whose_lower_layers_have_no_view_of_their_own() {
    // A above B above C, A also importing C past B. Only A has a view of its own:
    // B and C hold modules with nothing more to show than their names.
    let workspace = parse_ok(
        "package A { private import B; private import C; part def A1; part def A2; }
         package B { private import C; part def B1; part def B2; part def B3; }
         package C { part def C1; }
         view 'Implementation view' : GeneralView { expose A; expose B; expose C; }
         view 'A' : GeneralView { expose A; }",
    );
    let views = rendered(&workspace);
    let svg = &views.iter().find(|(file, _)| file == "implementation-view.svg").unwrap().1;
    let number = |text: &str, attribute: &str| -> f64 {
        text.split_once(&format!("{attribute}=\"")).unwrap().1.split_once('"').unwrap().0.parse().unwrap()
    };
    let band = |name: &str| -> (f64, f64) {
        let group = svg.split("<g data-file=").find(|group| group.contains(&format!("\">{name}</text>"))).unwrap();
        let body = group.split("<rect ").nth(2).unwrap();
        (number(body, "x"), number(body, "width"))
    };
    // Still a stack, in one column, equally wide, and only A opens a view.
    let (a, b, c) = (band("A"), band("B"), band("C"));
    assert!(a == b && b == c, "{a:?} {b:?} {c:?}");
    assert_eq!(svg.matches("<a href=").count(), 1);
    // The import past B runs down the right, not through B.
    let right = a.0 + a.1;
    let points = svg.split("<polyline points=\"").skip(1).map(|rest| rest.split_once('"').unwrap().0);
    let past: Vec<&str> = points.filter(|line| line.matches(' ').count() > 1).collect();
    assert_eq!(past.len(), 1);
    let lane: f64 = past[0].split(' ').nth(1).unwrap().split_once(',').unwrap().0.parse().unwrap();
    assert!(lane > right, "{lane} {right}");
}

#[test]
fn lists_the_members_of_a_package_with_a_view_of_its_own_inside_another() {
    // Inside a package the view draws open, a closed package is one member among
    // others: it lists its modules rather than stand as a band.
    let workspace = parse_ok(
        "package Services {
            package Mission { part def Planner; part def Console; }
            package Flight { part def Executor; }
        }
        view 'Implementation view — Services' : GeneralView { expose Services; }
        view 'Implementation view — Mission' : GeneralView { expose Services::Mission; }",
    );
    let ast = &workspace.ast;
    let levels = Levels::new(ast, &all_views(&workspace));
    let services = view(&workspace, "Implementation view — Services");
    let graph = extract_folded_implementation_graph(ast, &exposed_elements(ast, services), &levels.closed(services));
    let inside = graph.nodes[0].children.as_deref().unwrap();
    assert_eq!(names(inside), ["Mission", "Flight"]);
    assert_eq!(inside[0].shape, NodeShape::Package);
    assert!(inside[0].children.is_none());
    assert_eq!(lines_of(&inside[0], "members"), ["Planner", "Console"]);
}
