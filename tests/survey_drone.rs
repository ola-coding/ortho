//! The survey drone example: each of its six views draws what the model says, a
//! view per level where a view would hold too much.
use ortho::diagrams::deployment::extract_deployment_graph;
use ortho::diagrams::implementation::extract_implementation_graph;
use ortho::diagrams::logical::extract_logical_graph;
use ortho::diagrams::physical::extract_physical_graph;
use ortho::diagrams::sequence::extract_sequence_model;
use ortho::diagrams::use_case::extract_use_case_graph;
use ortho::model::graph::{DiagramGraph, EdgeKind, GraphNode, NodeShape, is_use_case_node};
use ortho::model::views::{DiagramKind, diagram_kind, exposed_elements, view_heading};
use ortho::parser::ast::{Prop, Type};
use ortho::parser::workspace::Workspace;
use ortho::pipeline::render_views;
use ortho::render::theme::LIGHT;
use std::collections::HashSet;

mod common;
use common::{all_nodes, compartment, exposed_by_view, lines_of, names, repository, sorted_names, views};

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
const SELF_CONTAINED: &[&str] = &["use-case.sysml", "requirements.sysml"];

fn parse_set(files: &[&str]) -> Workspace {
    common::example("survey-drone", files)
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

/// The SVG of each view of the whole model, by its file.
fn rendered() -> Vec<(String, String)> {
    let workspace = parse_set(ALL);
    let rendering = render_views(&workspace, &LIGHT, "diagrams").unwrap();
    rendering.rendered.into_iter().map(|view| (view.file, view.result.content)).collect()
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
            "Services",
            "Middleware",
            "HardwareAbstraction",
            "OperatingSystems",
            "Hardware",
            "Deployment",
            "MissionScenarios",
            "SystemRequirements",
            "SystemVerification"
        ]
    );
}

#[test]
fn each_self_contained_view_parses_on_its_own() {
    for file in SELF_CONTAINED {
        parse_set(&[file]);
    }
}

#[test]
fn use_case_view_an_operator_maps_an_area_and_an_analyst_produces_the_map() {
    let workspace = parse_set(&["use-case.sysml"]);
    let graph = extract_use_case_graph(&workspace.ast, &exposed_by_view(&workspace));
    assert_eq!(
        sorted_names(graph.nodes.iter().filter(|n| n.keyword == "use case")),
        ["flyMission : MissionTask", "mapArea : MissionTask", "planMission : MissionTask", "produceMap : MapTask"]
    );
    let subjects: Vec<_> = graph.nodes.iter().filter(|n| n.keyword == "subject").collect();
    assert_eq!(names(subjects.iter().copied()), ["system : SurveyDroneSystem"]);
    assert_eq!(graph.edges.iter().filter(|e| e.target_id == subjects[0].id).count(), 4);
    assert_eq!(
        names(graph.nodes.iter().filter(|n| n.shape == NodeShape::Actor)),
        ["operator : Operator", "analyst : Analyst"]
    );

    // Mapping an area includes planning, flying and producing the map: the whole job.
    let includes: Vec<&str> =
        graph.edges.iter().filter(|e| e.kind == EdgeKind::Include).map(|e| e.target_id.as_str()).collect();
    assert_eq!(includes, ["SystemUseCases::planMission", "SystemUseCases::flyMission", "SystemUseCases::produceMap"]);

    // Each actor comes through a use case def, so both are primary: the operator of
    // the job, planning and flying, the analyst of producing the map.
    let used_by = |actor: &str| {
        let id = format!("actor:{actor}");
        let mut by: Vec<&str> = graph
            .edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Association && e.source_id == id)
            .map(|e| e.target_id.as_str())
            .collect();
        by.sort();
        by
    };
    assert_eq!(
        used_by("operator : SystemUseCases::Operator"),
        ["SystemUseCases::flyMission", "SystemUseCases::mapArea", "SystemUseCases::planMission"]
    );
    assert_eq!(used_by("analyst : SystemUseCases::Analyst"), ["SystemUseCases::produceMap"]);
}

#[test]
fn logical_view_a_strict_capability_tree_naming_nothing_that_realizes_a_function() {
    let (_, graph) = logical();
    let functions = graph.nodes.iter().filter(|n| !is_use_case_node(&n.keyword)).count();
    assert_eq!(graph.edges.iter().filter(|e| e.kind == EdgeKind::Decomposition).count(), functions - 1);
    assert_eq!(functions, 34);

    let all = names(&graph.nodes);
    for function in ["defineArea", "avoidObstacles", "scanTerrain", "recognizeObjects", "monitorHealth"] {
        assert!(all.contains(&function), "{function}");
    }
    // Nothing that performs a function appears on this view: no computer, sensor or
    // program.
    for realization in ["LiPoBattery", "CompanionComputer", "Lidar", "MissionPlanner", "MessageBus", "RealTimeOs"] {
        assert!(!all.contains(&realization), "{realization}");
    }

    let children: HashSet<&str> = graph.edges.iter().map(|e| e.target_id.as_str()).collect();
    let roots: Vec<&GraphNode> = graph.nodes.iter().filter(|n| !children.contains(n.id.as_str())).collect();
    assert_eq!(names(roots.iter().copied()), ["MapGroundArea"]);
    // Six capabilities, each a branch of its own.
    let capabilities: Vec<&str> = graph
        .edges
        .iter()
        .filter(|e| e.source_id == "Functions::MapGroundArea")
        .map(|e| e.target_id.rsplit("::").next().unwrap())
        .collect();
    assert_eq!(
        capabilities,
        ["planMission", "flyMission", "acquireSensorData", "produceMap", "superviseMission", "operateVehicle"]
    );

    // The drone is autonomous: flying the mission starts with the guidance that
    // takes it off, along its waypoints, back and down on its own.
    let flown: Vec<&str> = graph
        .edges
        .iter()
        .filter(|e| e.source_id == "Functions::MapGroundArea::flyMission")
        .map(|e| e.target_id.rsplit("::").next().unwrap())
        .collect();
    assert_eq!(flown[..4], ["takeOff", "followWaypoints", "returnToLaunch", "land"]);

    // `action mapping : MapGroundArea` is what the realizing parts point into. It is
    // one use of the tree, not a second tree.
    assert!(!all.contains(&"mapping"));
}

#[test]
fn logical_view_the_whole_tree_in_one_view() {
    let views = rendered();
    let logical: Vec<&String> =
        views.iter().map(|(file, _)| file).filter(|file| file.starts_with("logical-")).collect();
    assert_eq!(logical, ["logical-view-survey-drone.svg"]);
    let tree = &views.iter().find(|(file, _)| file == "logical-view-survey-drone.svg").unwrap().1;
    assert!(!tree.contains("<a href="));
}

#[test]
fn logical_view_each_use_case_is_refined_by_the_capabilities_that_detail_it() {
    let (workspace, graph) = logical();
    let refinements = common::refinements(&workspace);
    let tree = "Functions::MapGroundArea";
    let refined = |branch: &str, use_case: &str| {
        let client = if branch.is_empty() { tree.to_string() } else { format!("{tree}::{branch}") };
        (client, format!("SystemUseCases::{use_case}"))
    };
    assert_eq!(
        refinements,
        [
            refined("", "mapArea"),
            refined("planMission", "planMission"),
            refined("flyMission", "flyMission"),
            refined("acquireSensorData", "flyMission"),
            refined("superviseMission", "flyMission"),
            refined("operateVehicle", "flyMission"),
            refined("produceMap", "produceMap"),
        ]
    );
    // The view draws the tree alone; use-case.sysml draws the use cases.
    assert!(!graph.nodes.iter().any(|n| is_use_case_node(&n.keyword)));
    assert!(!graph.edges.iter().any(|e| e.kind == EdgeKind::Dependency));
}

#[test]
fn implementation_view_a_stack_of_four_layers_each_using_only_the_one_below() {
    let graph = implementation();
    assert_eq!(names(&graph.nodes), ["Services", "Middleware", "HardwareAbstraction", "OperatingSystems"]);
    let mut imports: Vec<String> = graph.edges.iter().map(|e| format!("{} -> {}", e.source_id, e.target_id)).collect();
    imports.sort();
    // An import from a package of services is drawn from the layer it is in.
    assert_eq!(
        imports,
        [
            "HardwareAbstraction -> OperatingSystems",
            "Middleware -> HardwareAbstraction",
            "Services::FlightServices -> Middleware",
            "Services::MappingServices -> Middleware",
            "Services::MissionServices -> Middleware",
            "Services::SensingServices -> Middleware",
            "Services::SupervisionServices -> Middleware",
        ]
    );
    // Every operating system the computers need is in one layer.
    let os = graph.nodes.iter().find(|n| n.name == "OperatingSystems").unwrap();
    assert_eq!(names(os.children.iter().flatten()), ["RealTimeOs", "EmbeddedLinux", "DesktopLinux", "ServerLinux"]);

    // What a module needs, its conjugated ports, it finds in its own layer or the
    // one below: a service reaches a device as a topic, and the GPU through the
    // middleware, never a driver itself.
    let layer = |name: &str| graph.nodes.iter().find(|n| n.name == name).unwrap();
    let needs = |name: &str| -> Vec<String> {
        all_nodes(layer(name).children.as_deref().unwrap())
            .into_iter()
            .flat_map(|module| lines_of(module, "ports"))
            .filter_map(|port| port.split_once(" : ~").map(|(_, api)| api.to_string()))
            .collect()
    };
    let below_middleware = ["DeviceApi", "GpuApi", "OsApi", "PosixApi"];
    assert!(needs("Services").iter().all(|api| !below_middleware.contains(&api.as_str())), "{:?}", needs("Services"));
    assert!(needs("Middleware").iter().all(|api| api != "PosixApi"), "{:?}", needs("Middleware"));
    // Nor does a layer need what one above it offers: a topic aside, which any
    // module may publish or subscribe to through the bus.
    let offers = |name: &str| -> Vec<String> {
        all_nodes(layer(name).children.as_deref().unwrap())
            .into_iter()
            .flat_map(|module| lines_of(module, "ports"))
            .filter(|port| !port.contains(" : ~"))
            .filter_map(|port| port.split_once(" : ").map(|(_, api)| api.to_string()))
            .filter(|api| !api.ends_with("Topic"))
            .collect()
    };
    for (lower, upper) in [("Middleware", "Services"), ("HardwareAbstraction", "Middleware")] {
        assert!(needs(lower).iter().all(|api| !offers(upper).contains(api)), "{lower} needs from {upper}");
    }
}

#[test]
fn implementation_view_each_module_lists_the_functions_it_realizes() {
    let graph = implementation();
    let all = all_nodes(&graph.nodes);
    let compartment_of = |name: &str, title: &str| lines_of(all.iter().find(|n| n.name == name).unwrap(), title);

    assert_eq!(compartment_of("ObstacleAvoidance", "perform actions"), ["avoidObstacles"]);
    assert_eq!(compartment_of("MissionPlanner", "perform actions"), ["defineArea", "setConstraints", "checkMission"]);

    // A platform module realizes nothing of the function tree: it is what the
    // services stand on. It still has an API of its own.
    for platform in ["RealTimeOs", "OsAbstraction", "FlightDrivers", "DeviceBridge", "GpuCompute"] {
        assert_eq!(compartment_of(platform, "perform actions"), Vec::<&str>::new(), "{platform}");
    }
    assert_eq!(compartment_of("RealTimeOs", "ports"), ["posix : PosixApi"]);

    // The services publish and subscribe: the camera and the LiDAR are each told
    // what to do on a topic, which the middleware hands to their drivers.
    assert_eq!(compartment_of("CameraControl", "ports"), ["sensors : ~SensorTopic", "camera : ~CameraTopic"]);
    assert_eq!(compartment_of("CameraControl", "perform actions"), ["captureImages"]);
    assert_eq!(compartment_of("LidarControl", "perform actions"), ["scanTerrain"]);
    assert_eq!(*compartment_of("DeviceBridge", "ports").last().unwrap(), "devices : ~DeviceApi");
    for driver in ["FlightDrivers", "CameraDriver", "LidarDriver", "RtkBaseDriver"] {
        assert_eq!(compartment_of(driver, "ports")[0], "devices : DeviceApi", "{driver}");
    }
}

#[test]
fn implementation_view_names_no_computer_since_where_a_module_runs_is_deployment() {
    // The software is written once, wherever it comes to run: nothing in it names a
    // computer of the physical view, one of a level of compute, nor where one stands.
    let text = std::fs::read_to_string(repository().join("examples/survey-drone/implementation.sysml")).unwrap();
    let workspace = parse_set(&["physical.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    let ast = &workspace.ast;
    let levels = ["ConstrainedDevice", "SmartDevice", "CloudService"];
    let computers: Vec<&str> = workspace
        .packages()
        .into_iter()
        .flat_map(|package| ast.children(package, Prop::Members))
        .filter(|member| ast[*member].ty == Type::PartDef)
        .filter(|def| {
            ast.references_of(*def, Prop::Supertypes).into_iter().any(|r| levels.contains(&ast.reference_text(r)))
        })
        .filter_map(|def| ast.text(def, Prop::Name))
        .collect();
    assert_eq!(computers.len(), 4);
    for name in computers.iter().chain(&levels) {
        assert!(!text.contains(name), "implementation.sysml names '{name}'");
    }
    let lower = text.to_lowercase();
    for place in ["onboard", "on board", "ground station", "on the ground", "in the air", "tablet", "laptop"] {
        assert!(!lower.contains(place), "implementation.sysml says '{place}'");
    }
}

#[test]
fn implementation_view_the_stack_then_each_layer_then_each_package_of_services() {
    let views = rendered();
    let svg = |file: &str| &views.iter().find(|(written, _)| written == file).unwrap().1;
    let links = |file: &str| svg(file).matches("<a href=").count();
    // The top level is the four layers, each opening its view.
    let top = svg("implementation-view-survey-drone.svg");
    for layer in ["services", "middleware", "hardware-abstraction", "operating-systems"] {
        assert!(top.contains(&format!("<a href=\"implementation-view-{layer}.svg\">")), "{layer}");
    }
    // Each layer is a band of what it holds by name, the four equally wide, and only
    // the bands open a view.
    assert_eq!(links("implementation-view-survey-drone.svg"), 4);
    for member in ["MissionServices", "Zenoh", "CameraDriver", "RealTimeOs"] {
        assert!(top.contains(&format!(">{member}</text>")), "{member}");
    }
    let band_width = |layer: &str| -> String {
        let group = top.split("<g data-file=").find(|group| group.contains(&format!("\">{layer}</text>"))).unwrap();
        let body = group.split("<rect ").nth(2).unwrap();
        body.split_once("width=\"").unwrap().1.split_once('"').unwrap().0.to_string()
    };
    let widths: HashSet<String> =
        ["Services", "Middleware", "HardwareAbstraction", "OperatingSystems"].map(band_width).into_iter().collect();
    assert_eq!(widths.len(), 1, "{widths:?}");
    // A landscape page's shape, at full size.
    let (width, height) = ortho::render::page::svg_size(top);
    assert!(width > height && height < ortho::render::page::PAGE_HEIGHT, "{width} × {height}");
    // The services' layer is its five packages closed, a level further down, each
    // listing its modules.
    assert_eq!(links("implementation-view-services.svg"), 5);
    assert!(svg("implementation-view-services.svg").contains("<a href=\"implementation-view-flight-services.svg\">"));
    assert!(svg("implementation-view-services.svg").contains(">members</text>"));
    // A package of services draws its modules in full.
    assert_eq!(links("implementation-view-flight-services.svg"), 0);
    assert!(svg("implementation-view-flight-services.svg").contains(">ObstacleAvoidance</text>"));
}

#[test]
fn physical_view_every_computer_one_of_the_levels_of_compute() {
    let workspace = parse_set(&["physical.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    let ast = &workspace.ast;
    let hardware = workspace.packages().into_iter().find(|p| ast.text(*p, Prop::Name) == Some("Hardware")).unwrap();
    let level_of = |name: &str| {
        let def = ast.children(hardware, Prop::Members).find(|m| ast.text(*m, Prop::Name) == Some(name)).unwrap();
        ast.references_of(def, Prop::Supertypes)
            .into_iter()
            .map(|r| ast.reference_text(r).to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(level_of("FlightController"), ["ConstrainedDevice"]);
    assert_eq!(level_of("CompanionComputer"), ["SmartDevice"]);
    assert_eq!(level_of("GroundControlStation"), ["SmartDevice"]);
    assert_eq!(level_of("CloudCompute"), ["CloudService"]);
}

#[test]
fn physical_view_the_system_as_nested_parts_each_radio_wired_on_its_own() {
    let graph = physical();
    assert_eq!(names(&graph.nodes), ["system : SurveyDroneSystem"]);
    let parts = graph.nodes[0].children.as_deref().unwrap();
    assert_eq!(names(parts), ["drone : SurveyDrone", "ground : GroundStation", "cloud : CloudCompute"]);
    assert_eq!(parts[0].children.as_deref().unwrap().len(), 9);
    assert_eq!(graph.edges.len(), 15);
    assert!(graph.edges.iter().all(|e| e.kind == EdgeKind::Connection));

    let wires: Vec<(&str, &str)> = graph
        .edges
        .iter()
        .map(|e| (e.source_port_id.as_deref().unwrap_or(""), e.target_port_id.as_deref().unwrap_or("")))
        .collect();
    // Both sensors feed the companion computer.
    assert!(wires.contains(&("Hardware::system.drone.camera#imagesOut", "Hardware::system.drone.companion#cameraIn")));
    assert!(wires.contains(&("Hardware::system.drone.lidar#pointsOut", "Hardware::system.drone.companion#lidarIn")));
    // The ground station reaches the vendor's cloud over Wi-Fi.
    assert!(wires.contains(&("Hardware::system.ground.gcs#wifi", "Hardware::system.cloud#internet")));
    // The RTK corrections reach the GNSS receiver on a line of their own, each line
    // carrying one flow, one way.
    assert!(wires.contains(&("Hardware::system.drone.fc#correctionsOut", "Hardware::system.drone.gnss#correctionsIn")));
    assert!(graph.edges.iter().all(|e| e.flows.len() <= 1));

    // The air-to-ground link is the one connection typed by an interface.
    let typed: Vec<(Option<&str>, Option<&str>)> = graph
        .edges
        .iter()
        .filter(|e| e.label.as_deref() == Some(": RadioLink"))
        .map(|e| (e.source_port_id.as_deref(), e.target_port_id.as_deref()))
        .collect();
    assert_eq!(typed, [(Some("Hardware::system.drone.radio#rf"), Some("Hardware::system.ground.radio#rf"))]);
}

#[test]
fn physical_view_a_part_inherits_what_its_definition_performs() {
    let graph = physical();
    let all = all_nodes(&graph.nodes);
    let compartments = |name: &str| &all.iter().find(|n| n.name == name).unwrap().compartments;

    // The perform sits on PropulsionUnit; the box is the usage.
    assert_eq!(*compartments("motors : PropulsionUnit [4]"), [compartment("perform actions", &["produceThrust"])]);
    // The RTK receiver serves both flying and mapping: realization is many to many.
    assert_eq!(compartments("gnss : RtkGnss")[0].lines, ["navigate", "georeferenceData"]);
    // The computers perform theirs through the software deployed on them.
    assert!(compartments("fc : FlightController").is_empty());
    assert!(compartments("companion : CompanionComputer").is_empty());
}

#[test]
fn physical_view_the_system_then_the_drone_and_the_ground_station() {
    let views = rendered();
    let svg = |file: &str| &views.iter().find(|(written, _)| written == file).unwrap().1;
    let top = svg("physical-view-survey-drone.svg");
    for level in ["drone", "ground-station"] {
        assert!(top.contains(&format!("<a href=\"physical-view-{level}.svg\">")), "{level}");
    }
    // The cloud is one part, a leaf with nothing in it to detail.
    assert_eq!(top.matches("<a href=").count(), 2);
    // The drone, the ground station and the cloud, each joined to the next, run
    // across the page rather than down it.
    let (width, height) = ortho::render::page::svg_size(top);
    assert!(width > 2.0 * height, "{width} × {height}");
    assert!(top.contains(">cloud : CloudCompute</text>"));
}

#[test]
fn deployment_view_each_computer_runs_the_operating_system_of_its_level() {
    let workspace = parse_set(&[
        "deployment.sysml",
        "implementation.sysml",
        "physical.sysml",
        "logical.sysml",
        "use-case.sysml",
        "requirements.sysml",
    ]);
    let ast = &workspace.ast;
    // One view: four computers fit a page.
    let deployments = views(&workspace);
    assert_eq!(
        deployments.iter().map(|view| view_heading(ast, *view)).collect::<Vec<_>>(),
        ["Deployment view — Survey Drone"]
    );
    let graph = extract_deployment_graph(ast, &exposed_elements(ast, deployments[0]), &workspace.packages());
    assert!(graph.edges.is_empty());
    let hosts: Vec<(String, Vec<String>)> = all_nodes(&graph.nodes)
        .into_iter()
        .filter(|n| n.compartments.iter().any(|c| c.title.as_deref() == Some("relationships")))
        .map(|n| (n.name.clone(), n.compartments[0].lines.clone()))
        .collect();
    let runs = |host: &str| hosts.iter().find(|(name, _)| name == host).unwrap().1.clone();
    // A constrained device runs the real-time OS, and the flight control alone.
    assert_eq!(
        runs("fc : FlightController"),
        [
            "allocated sw::fc::realTimeOs",
            "allocated sw::fc::osAbstraction",
            "allocated sw::fc::flightDrivers",
            "allocated sw::fc::zenoh",
            "allocated sw::fc::deviceBridge",
            "allocated sw::fc::missionExecutor",
            "allocated sw::fc::stateEstimator",
            "allocated sw::fc::flightControl",
            "allocated sw::fc::geofence",
        ]
    );
    // Each computer runs the operating system of its level first, and the
    // abstraction of it that everything above stands on.
    for (host, group, os) in [
        ("companion : CompanionComputer", "companion", "embeddedLinux"),
        ("gcs : GroundControlStation", "gcs", "desktopLinux"),
        ("cloud : CloudCompute", "cloud", "serverLinux"),
    ] {
        assert_eq!(
            runs(host)[..2],
            [format!("allocated sw::{group}::{os}"), format!("allocated sw::{group}::osAbstraction")],
            "{host}"
        );
    }
    // One middleware on every computer, the flight controller's included: Zenoh.
    for (host, runs) in &hosts {
        assert!(runs.iter().any(|line| line.ends_with("::zenoh")), "{host}");
    }
    // The map is produced in the cloud, and nowhere else.
    for service in ["sceneReconstruction", "objectRecognition", "layerBuilder", "mapServer"] {
        let on: Vec<&str> = hosts
            .iter()
            .filter(|(_, runs)| runs.iter().any(|line| line.ends_with(&format!("::{service}"))))
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(on, ["cloud : CloudCompute"], "{service}");
    }

    // A module missing from the view would be a program with nowhere to run, so
    // every usage of `sw` is placed somewhere.
    let placed: HashSet<String> = hosts.iter().flat_map(|(_, runs)| runs.iter().cloned()).collect();
    assert_eq!(placed.len(), 44);
}

#[test]
fn deployment_view_names_each_program_after_its_module() {
    // A reader finds `EmbeddedLinux` of the implementation view on the deployment
    // view as `embeddedLinux`: each usage is named after its definition.
    let text = std::fs::read_to_string(repository().join("examples/survey-drone/deployment.sysml")).unwrap();
    let usages: Vec<(&str, &str)> = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix("part ")?.strip_suffix(';')?.split_once(" : "))
        .collect();
    assert_eq!(usages.len(), 44);
    for (name, ty) in usages {
        let module = ty.rsplit("::").next().unwrap();
        assert_eq!(format!("{}{}", module[..1].to_lowercase(), &module[1..]), name, "{ty}");
    }
}

#[test]
fn process_view_four_scenarios_each_about_one_thing() {
    let workspace =
        parse_set(&["process.sysml", "implementation.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    let ast = &workspace.ast;
    let scenarios = views(&workspace);
    let model = |i: usize| extract_sequence_model(ast, &exposed_elements(ast, scenarios[i]));

    // The mission starts with the operator, and ends with the drone taking off.
    let start = model(0);
    assert_eq!(start.lifelines.len(), 6);
    assert_eq!(start.lifelines[0].label, "operator : Operator");
    assert_eq!(start.messages[0].label, "defineArea");
    let labels: Vec<&str> = start.messages.iter().map(|m| m.label.as_str()).collect();
    // Over Zenoh, the mission goes straight to the flight control, then the
    // commands that arm it and start it.
    let handshake = ["mission of FlightLines", "arm of VehicleCommand", "start of VehicleCommand"];
    let positions: Vec<usize> = handshake.iter().map(|l| labels.iter().position(|m| m == l).unwrap()).collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{positions:?}");

    // In flight, an obstacle is flown round.
    let flight = model(1);
    let to_itself: Vec<&str> =
        flight.messages.iter().filter(|m| m.source_id == m.target_id).map(|m| m.label.as_str()).collect();
    assert_eq!(to_itself, ["flyFlightLines", "flyRoundObstacle", "returnToLaunch"]);

    // The analyst has the map made from the stored data: the scene reconstructed,
    // then the map laid out in layers and reviewed.
    assert_eq!(scenarios.len(), 4);
    let reconstruction = model(2);
    assert_eq!(reconstruction.lifelines[0].label, "analyst : Analyst");
    assert_eq!(reconstruction.messages.last().unwrap().label, "recognize of PointCloud");
    let layout = model(3);
    assert_eq!(layout.messages[0].label, "readCloud of PointCloud");
    assert_eq!(layout.messages.last().unwrap().label, "reviewObjects");
}

#[test]
fn process_view_each_message_carries_an_item_an_api_between_its_ends_carries() {
    let workspace =
        parse_set(&["process.sysml", "implementation.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    let ast = &workspace.ast;
    let graph = implementation();
    let modules = all_nodes(&graph.nodes);
    // The items each port def of implementation.sysml carries, from its text.
    let text = std::fs::read_to_string(repository().join("examples/survey-drone/implementation.sysml")).unwrap();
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
    let mut checked = 0;
    for view in views(&workspace) {
        let model = extract_sequence_model(ast, &exposed_elements(ast, view));
        let module_of = |id: &str| {
            let lifeline = model.lifelines.iter().find(|l| l.id == id).unwrap();
            lifeline.label.rsplit(" : ").next().unwrap().to_string()
        };
        for message in model.messages.iter().filter(|m| m.source_id != m.target_id) {
            let Some((_, item)) = message.label.split_once(" of ") else { continue };
            let (from, to) = (module_of(&message.source_id), module_of(&message.target_id));
            if apis_of(&from).is_empty() || apis_of(&to).is_empty() {
                continue;
            }
            let shared = apis_of(&from).into_iter().filter(|api| apis_of(&to).contains(api)).any(|api| {
                carries.iter().any(|(def, items)| *def == api && items.iter().any(|carried| carried == item))
            });
            assert!(shared, "{} from {from} to {to}: no API between them carries {item}", message.label);
            checked += 1;
        }
    }
    assert_eq!(checked, 24);
}

#[test]
fn renders_every_view_each_to_a_file_named_after_it() {
    let workspace = parse_set(ALL);
    let ast = &workspace.ast;
    let rendering = render_views(&workspace, &LIGHT, "diagrams").unwrap();
    assert!(rendering.skipped.is_empty());
    let count = |kind: DiagramKind| rendering.rendered.iter().filter(|r| diagram_kind(ast, r.view) == kind).count();
    assert_eq!(
        [
            DiagramKind::UseCase,
            DiagramKind::Logical,
            DiagramKind::Implementation,
            DiagramKind::Physical,
            DiagramKind::Deployment,
            DiagramKind::Process,
            DiagramKind::Requirements
        ]
        .map(count),
        [1, 1, 10, 3, 1, 4, 1]
    );
    for rendered in &rendering.rendered {
        let heading = view_heading(ast, rendered.view);
        // The table of requirements is Markdown, under the view's name; the rest are SVG,
        // each fitting landscape A4.
        let starts = if rendered.file.ends_with(".md") { "# " } else { "<svg" };
        assert!(rendered.result.content.starts_with(starts), "{heading}");
        assert!(rendered.result.content.contains(heading), "{heading}");
        assert_eq!(rendered.warning, None, "{heading}");
    }
    // Each diagram names the file that declares its view.
    let physical = rendering.rendered.iter().find(|r| diagram_kind(ast, r.view) == DiagramKind::Physical).unwrap();
    assert!(physical.result.content.contains("examples/survey-drone/physical.sysml"));
}
