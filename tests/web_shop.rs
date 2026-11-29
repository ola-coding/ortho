//! The web shop example: software only, so four views, each drawing what the model says.
use ortho::diagrams::implementation::extract_implementation_graph;
use ortho::diagrams::logical::extract_logical_graph;
use ortho::diagrams::sequence::{SequenceModel, extract_sequence_model};
use ortho::diagrams::use_case::extract_use_case_graph;
use ortho::model::graph::{DiagramGraph, EdgeKind, NodeShape, is_use_case_node};
use ortho::model::views::{DiagramKind, diagram_kind, exposed_elements, view_heading};
use ortho::parser::ast::Prop;
use ortho::parser::workspace::{Severity, Workspace};
use ortho::pipeline::render_views;
use ortho::render::theme::LIGHT;
use std::collections::HashSet;

mod common;
use common::{all_nodes, exposed_by_view, lines_of, names, sorted_names};

/// One file per view, and the verification cases. No hardware, so no physical or
/// deployment file.
const ALL: &[&str] = &[
    "use-case.sysml",
    "logical.sysml",
    "implementation.sysml",
    "process.sysml",
    "requirements.sysml",
    "verification.sysml",
];

fn parse_set(files: &[&str]) -> Workspace {
    common::example("web-shop", files)
}

fn logical() -> DiagramGraph {
    let workspace = parse_set(&["logical.sysml", "use-case.sysml"]);
    extract_logical_graph(&workspace.ast, &exposed_by_view(&workspace), &workspace.packages())
}

fn implementation() -> DiagramGraph {
    let workspace = parse_set(&["implementation.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    extract_implementation_graph(&workspace.ast, &exposed_by_view(&workspace))
}

#[test]
fn parses_and_links_all_six_files_as_one_workspace_with_no_warning() {
    let workspace = parse_set(ALL);
    let packages: Vec<_> =
        workspace.packages().into_iter().map(|p| workspace.ast.text(p, Prop::Name).unwrap()).collect();
    assert_eq!(
        packages,
        [
            "SystemUseCases",
            "Functions",
            "Apis",
            "Applications",
            "Platform",
            "Infrastructure",
            "OrderScenarios",
            "SystemRequirements",
            "SystemVerification"
        ]
    );
    // With no deployment view, nothing has to run on a host; every function is
    // performed by software, every use case is refined, and every requirement
    // satisfied.
    assert_eq!(workspace.reported(Severity::Warning), Vec::<String>::new());
}

#[test]
fn the_use_cases_parse_on_their_own() {
    parse_set(&["use-case.sysml"]);
}

#[test]
fn use_case_view_customers_and_staff_with_two_outside_parties() {
    let workspace = parse_set(&["use-case.sysml"]);
    let graph = extract_use_case_graph(&workspace.ast, &exposed_by_view(&workspace));
    assert_eq!(
        sorted_names(graph.nodes.iter().filter(|n| n.keyword == "use case")),
        ["findProduct : Shop", "fulfilOrder : RunShop", "payOrder : Shop", "placeOrder : Shop", "trackOrder : Shop"]
    );
    // Primary actors from the two use case defs, and the payment provider and the
    // carrier as secondary actors, each on the one use case it takes part in.
    let actors: HashSet<&str> =
        graph.nodes.iter().filter(|n| n.shape == NodeShape::Actor).map(|n| n.name.as_str()).collect();
    let mut actors: Vec<&str> = actors.into_iter().collect();
    actors.sort();
    assert_eq!(
        actors,
        ["carrier : Carrier", "clerk : Clerk", "customer : Customer", "paymentProvider : PaymentProvider"]
    );
    let includes: Vec<(&str, &str)> = graph
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Include)
        .map(|e| (e.source_id.as_str(), e.target_id.as_str()))
        .collect();
    assert_eq!(includes, [("SystemUseCases::placeOrder", "SystemUseCases::payOrder")]);
}

#[test]
fn logical_view_one_tree_naming_no_service_and_no_use_case() {
    let graph = logical();
    let functions = graph.nodes.iter().filter(|n| !is_use_case_node(&n.keyword)).count();
    assert_eq!(graph.edges.iter().filter(|e| e.kind == EdgeKind::Decomposition).count(), functions - 1);
    // Each branch refines the use case it delivers, in the model; the view leaves
    // the use cases out, so the tree stands alone.
    assert_eq!(functions, graph.nodes.len());
    assert_eq!(graph.edges.iter().filter(|e| e.kind == EdgeKind::Dependency).count(), 0);
    let workspace = parse_set(&["logical.sysml", "use-case.sysml"]);
    let refined: Vec<String> = common::refinements(&workspace).into_iter().map(|(_, use_case)| use_case).collect();
    assert_eq!(
        refined,
        [
            "SystemUseCases::findProduct",
            "SystemUseCases::placeOrder",
            "SystemUseCases::payOrder",
            "SystemUseCases::fulfilOrder",
            "SystemUseCases::trackOrder"
        ]
    );
    let all = names(&graph.nodes);
    for realization in ["Lambda", "DynamoDB", "OrderFunction", "StorefrontApp"] {
        assert!(!all.contains(&realization), "{realization}");
    }
}

#[test]
fn implementation_view_three_layers_the_storefront_straight_on_the_infrastructure() {
    let graph = implementation();
    assert_eq!(names(&graph.nodes), ["Applications", "Platform", "Infrastructure"]);
    // The back end runs on the platform, which stands on the infrastructure; the
    // storefront is files served from S3 through CloudFront, so it skips the platform.
    let imports: Vec<String> = graph.edges.iter().map(|e| format!("{} -> {}", e.source_id, e.target_id)).collect();
    assert_eq!(
        imports,
        [
            "Applications::Storefront -> Platform",
            "Applications::Storefront -> Infrastructure",
            "Applications::Catalogue -> Platform",
            "Applications::Ordering -> Platform",
            "Applications::Fulfilment -> Platform",
            "Platform -> Infrastructure"
        ]
    );

    let all = all_nodes(&graph.nodes);
    let headings = names(all.iter().copied());
    for module in ["StorefrontApp :> S3", "OrderFunction :> Lambda", "OrderTable :> DynamoDB"] {
        assert!(headings.contains(&module), "{module}");
    }
    let ports = |name: &str| lines_of(all.iter().find(|n| n.name == name).unwrap(), "ports");
    // The order function publishes what happened; fulfilment and the notifier subscribe.
    assert_eq!(
        ports("OrderFunction :> Lambda"),
        ["orders : OrderApi", "payment : ~PaymentApi", "events : OrderEvents"]
    );
    assert_eq!(ports("NotifyFunction :> Lambda"), ["orders : ~OrderEvents", "shipments : ~ShipmentEvents"]);
}

#[test]
fn process_view_an_order_paid_for_with_the_provider_then_fulfilled() {
    let workspace =
        parse_set(&["process.sysml", "implementation.sysml", "logical.sysml", "use-case.sysml", "requirements.sysml"]);
    let ast = &workspace.ast;
    let scenarios = common::views(&workspace);
    assert_eq!(scenarios.len(), 2);
    let model = |i: usize| extract_sequence_model(ast, &exposed_elements(ast, scenarios[i]));
    let lifelines =
        |sequence: &SequenceModel| -> Vec<String> { sequence.lifelines.iter().map(|l| l.label.clone()).collect() };

    // While the customer waits: the order, paid for with the provider.
    let placed = model(0);
    assert_eq!(
        lifelines(&placed),
        [
            "customer : Customer",
            "storefront : StorefrontApp",
            "orders : OrderFunction",
            "payments : PaymentFunction",
            "provider : PaymentProvider",
        ]
    );
    assert_eq!(placed.messages[0].label, "checkout");
    assert_eq!(placed.messages.last().unwrap().label, "showConfirmation");

    // After: fulfilment and the notifier hear of it on EventBridge, the clerk gets a
    // pick list, the carrier a booking, and the customer a mail at each step.
    let fulfilled = model(1);
    assert_eq!(
        lifelines(&fulfilled),
        [
            "orders : OrderFunction",
            "fulfilment : FulfilmentFunction",
            "notifier : NotifyFunction",
            "customer : Customer",
            "clerk : Clerk",
            "carrier : Carrier",
        ]
    );
    let labels: Vec<&str> = fulfilled.messages.iter().map(|m| m.label.as_str()).collect();
    for message in ["orderPlaced of OrderPlaced", "pickList", "bookShipment", "mailShipment"] {
        assert!(labels.contains(&message), "{message}");
    }
}

#[test]
fn renders_all_eleven_views_each_to_a_file_named_after_it() {
    let workspace = parse_set(ALL);
    let ast = &workspace.ast;
    let rendering = render_views(&workspace, &LIGHT, "diagrams").unwrap();
    assert!(rendering.skipped.is_empty());
    let files: Vec<(DiagramKind, &str)> =
        rendering.rendered.iter().map(|r| (diagram_kind(ast, r.view), r.file.as_str())).collect();
    assert_eq!(
        files,
        [
            (DiagramKind::UseCase, "use-case-view-web-shop.svg"),
            (DiagramKind::Logical, "logical-view-web-shop.svg"),
            (DiagramKind::Implementation, "implementation-view-web-shop.svg"),
            (DiagramKind::Implementation, "implementation-view-applications.svg"),
            (DiagramKind::Implementation, "implementation-view-storefront.svg"),
            (DiagramKind::Implementation, "implementation-view-catalogue.svg"),
            (DiagramKind::Implementation, "implementation-view-ordering.svg"),
            (DiagramKind::Implementation, "implementation-view-fulfilment.svg"),
            (DiagramKind::Process, "process-view-place-order.svg"),
            (DiagramKind::Process, "process-view-fulfil-order.svg"),
            (DiagramKind::Requirements, "requirements-web-shop.md"),
        ]
    );
    for rendered in &rendering.rendered {
        let heading = view_heading(ast, rendered.view);
        assert!(rendered.result.content.contains(heading), "{heading}");
        assert!(rendered.warning.is_none(), "{heading}");
    }

    // The shop's view is a stack of its three layers, each a band of its members in
    // a row. The applications open a view of their own one level down, so their
    // band names their parts; the platform and the infrastructure draw their
    // services, which have nothing more to show, in full. The applications' view
    // draws the four parts closed, each listing its modules and opening a view of
    // its own one level further, which opens nothing.
    let svg = |file: &str| &rendering.rendered.iter().find(|r| r.file == file).unwrap().result.content;
    let top = svg("implementation-view-web-shop.svg");
    assert!(top.contains("<a href=\"implementation-view-applications.svg\">"));
    assert_eq!(top.matches("<a href=").count(), 1);
    for member in ["Storefront", "Fulfilment", "ApiGateway", "SES", "CloudFront", "S3"] {
        assert!(top.contains(&format!(">{member}</text>")), "{member}");
    }
    assert_eq!(top.matches("&#171;import&#187;*").count(), 3);
    let applications = svg("implementation-view-applications.svg");
    for part in ["storefront", "catalogue", "ordering", "fulfilment"] {
        assert!(applications.contains(&format!("<a href=\"implementation-view-{part}.svg\">")), "{part}");
        assert!(!svg(&format!("implementation-view-{part}.svg")).contains("<a href="), "{part}");
    }
    assert_eq!(applications.matches("<a href=").count(), 4);
    assert_eq!(applications.matches(">members</text>").count(), 4);
    // Every requirement is met by something, and shown to be.
    assert!(svg("requirements-web-shop.md").contains("14 requirements, all satisfied, all verified."));
}
