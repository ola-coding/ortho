//! Drill-down views: a model split into a view per level, each box opening the view
//! one level down that shows what it holds.
use ortho::diagrams::deployment::extract_deployment_graph;
use ortho::diagrams::implementation::extract_implementation_graph;
use ortho::diagrams::logical::extract_logical_graph;
use ortho::diagrams::physical::extract_physical_graph;
use ortho::diagrams::use_case::extract_use_case_graph;
use ortho::model::views::{DiagramKind, Levels, declared_views, diagram_kind, exposed_elements, view_heading};
use ortho::parser::ast::NodeId;
use ortho::parser::workspace::{Severity, Workspace};

mod common;
use common::{all_nodes, parse_ok, repository};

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
fn a_part_opens_the_view_that_exposes_it_from_every_view_that_draws_it() {
    let workspace = survey_drone_in_levels();
    let drone = ("drone : SurveyDrone", "Physical view — Drone");
    let ground = ("ground : GroundStation", "Physical view — Ground station");
    assert_eq!(opened(&workspace, "Physical view — Survey Drone"), pairs(&[drone, ground]));
    // The deployment view draws them as the devices the computers are fitted in, in
    // the order the computers are allocated to, so they open the same views. The
    // system frames both at the top, so the system's view stands beside the
    // deployment view, and its frame opens nothing.
    assert_eq!(opened(&workspace, "Deployment view — Survey Drone"), pairs(&[ground, drone]));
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
