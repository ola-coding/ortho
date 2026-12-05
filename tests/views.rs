//! Which views a model declares and what each draws.
use ortho::diagrams::logical::extract_logical_graph;
use ortho::diagrams::sequence::extract_sequence_model;
use ortho::diagrams::use_case::extract_use_case_graph;
use ortho::layout::tree::layout_tree;
use ortho::layout::use_case::layout_use_cases;
use ortho::model::graph::EdgeKind;
use ortho::model::views::{
    DiagramKind, declared_views, diagram_kind, exposed_elements, view_file_name, view_heading, why_undrawable,
};
use ortho::parser::workspace::parse_sysml_files;
use ortho::pipeline::{RenderedView, relative_to_working_folder, render_view, render_views};
use ortho::render::svg::DiagramTitle;
use ortho::render::theme::LIGHT;
use std::path::Path;

mod common;
use common::{Marked, marked_groups, parse_ok, views};

// A function tree and a scenario side by side: each nests actions, and each view
// draws only what it exposes.
const TWO_VIEWS: &str = "
    package M {
        part def Engine;
        action def Operate {
            action start;
            action stop;
        }
        action def Scenario {
            part a : Engine;
            part b : Engine;
            message ping from a to b;
        }
        view 'Functions — M' : GeneralView { expose Operate; }
        view sequence : SequenceView { expose Scenario; }
    }
";

#[test]
fn heads_a_diagram_with_its_view_name_without_the_quotes() {
    let workspace = parse_ok(TWO_VIEWS);
    let ast = &workspace.ast;
    let [functions, sequence] = views(&workspace)[..] else { panic!() };
    assert_eq!(view_heading(ast, functions), "Functions — M");
    assert_eq!(view_heading(ast, sequence), "sequence");
    assert_eq!(
        [diagram_kind(ast, functions), diagram_kind(ast, sequence)],
        [DiagramKind::Logical, DiagramKind::Process]
    );
}

#[test]
fn draws_only_what_a_view_exposes() {
    let workspace = parse_ok(TWO_VIEWS);
    let ast = &workspace.ast;
    let [functions, sequence] = views(&workspace)[..] else { panic!() };
    // The scenario nests actions too, but the function view does not expose it.
    let graph = extract_logical_graph(ast, &exposed_elements(ast, functions), &workspace.packages());
    assert_eq!(graph.nodes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Operate", "start", "stop"]);
    let model = extract_sequence_model(ast, &exposed_elements(ast, sequence));
    assert_eq!(model.messages.iter().map(|m| m.label.as_str()).collect::<Vec<_>>(), ["ping"]);
}

#[test]
fn draws_a_sequence_view_of_an_occurrence_def_as_omg_writes_a_scenario() {
    let workspace = parse_ok(
        "package M {
            private import StandardViewDefinitions::*;
            part def Engine;
            item def Go;
            occurrence def Scenario {
                part a : Engine;
                part b : Engine;
                message ping of Go from a to b;
            }
            view sequence : SequenceView { expose Scenario; }
        }",
    );
    let ast = &workspace.ast;
    let view = views(&workspace)[0];
    assert_eq!(why_undrawable(ast, view), None);
    assert_eq!(diagram_kind(ast, view), DiagramKind::Process);
    let model = extract_sequence_model(ast, &exposed_elements(ast, view));
    assert_eq!(model.messages.iter().map(|m| m.label.as_str()).collect::<Vec<_>>(), ["ping of Go"]);
}

#[test]
fn loads_any_view_and_says_why_it_cannot_draw_one_other_than_those_it_knows() {
    let why = |text: &str| {
        let workspace = parse_ok(text);
        views(&workspace).into_iter().map(|view| why_undrawable(&workspace.ast, view)).collect::<Vec<_>>()
    };
    assert_eq!(why(TWO_VIEWS), [None, None]);
    assert_eq!(
        why("package M { action def A; view v : ActionFlowView { expose A; } }"),
        [Some(
            "ortho renders a GeneralView, an InterconnectionView, a SequenceView, a StateTransitionView or a GridView, \
             not 'ActionFlowView'."
                .into()
        )]
    );
    assert_eq!(
        why("package M { action def A; view v : StateTransitionView { expose A; } }"),
        [Some("A StateTransitionView exposes state definitions or states.".into())]
    );
    assert_eq!(
        why("package M { action def A; view v : InterconnectionView { expose A; } }"),
        [Some("An InterconnectionView exposes parts.".into())]
    );
    assert_eq!(
        why("package M { part p; view v : GeneralView { expose p; } }"),
        [Some("A GeneralView exposes packages, action definitions, the actions in them, or use cases.".into())]
    );
}

#[test]
fn takes_a_view_that_exposes_only_a_use_case_for_the_use_case_view() {
    let workspace = parse_ok("package M { use case def Order; view v : GeneralView { expose Order; } }");
    let view = views(&workspace)[0];
    assert_eq!(why_undrawable(&workspace.ast, view), None);
    assert_eq!(diagram_kind(&workspace.ast, view), DiagramKind::UseCase);
}

#[test]
fn writes_each_view_to_a_file_named_after_its_short_name_or_else_its_name() {
    let workspace = parse_ok(
        "package Files {
            action def A;
            view 'Logical view — Coffee Machine' : GeneralView { expose A; }
            view <logical> 'Logical view' : GeneralView { expose A; }
            view 'Översikt: Kaffe & Te' : GeneralView { expose A; }
            view '— ' : GeneralView { expose A; }
        }",
    );
    let names: Vec<String> = views(&workspace).into_iter().map(|view| view_file_name(&workspace.ast, view)).collect();
    assert_eq!(names, ["logical-view-coffee-machine.svg", "logical.svg", "oversikt-kaffe-te.svg", "view.svg"]);
}

#[test]
fn joins_actors_and_the_subject_to_their_use_cases_and_points_an_include_at_what_it_includes() {
    let workspace = parse_ok(
        "package M {
            part def Machine;
            part def User;
            use case def Order {
                subject machine : Machine;
                actor user : User;
            }
            use case order : Order {
                include pay;
            }
            use case pay : Order;
            view v : GeneralView { expose M; }
        }",
    );
    let ast = &workspace.ast;
    let graph = extract_use_case_graph(ast, &exposed_elements(ast, views(&workspace)[0]));
    let names: Vec<&str> = graph.nodes.iter().map(|n| n.name.as_str()).collect();
    // The def is drawn through its usages, the subject and the actor once for both.
    assert_eq!(names, ["order : Order", "pay : Order", "machine : Machine", "user : User"]);
    let edges: Vec<(EdgeKind, &str, &str)> =
        graph.edges.iter().map(|e| (e.kind, e.source_id.as_str(), e.target_id.as_str())).collect();
    assert_eq!(
        edges,
        [
            (EdgeKind::Association, "M::order", "subject:machine : Machine"),
            (EdgeKind::Association, "actor:user : M::User", "M::order"),
            (EdgeKind::Association, "M::pay", "subject:machine : Machine"),
            (EdgeKind::Association, "actor:user : M::User", "M::pay"),
            (EdgeKind::Include, "M::order", "M::pay"),
        ]
    );
    let laid_out = layout_use_cases(&graph);
    let at = |id: &str| laid_out.nodes.iter().find(|n| n.id == id).unwrap();
    // The order with its own subject above it and its actor to its left, and below
    // it the payment it includes, drawn with the order's.
    assert!(at("subject:machine : Machine@M::order").y < at("M::order").y);
    assert!(at("actor:user : M::User@M::order").x < at("M::order").x);
    assert!(at("M::pay").y > at("M::order").y);
    assert_eq!(laid_out.nodes.len(), 4);
}

#[test]
fn lists_leaves_beneath_their_parent_and_spreads_any_other_family_in_a_row() {
    let workspace = parse_ok(
        "package M {
            action def Root {
                action a { action a1; action a2; }
                action b { action b1; }
            }
            view v : GeneralView { expose Root; }
        }",
    );
    let ast = &workspace.ast;
    let graph = extract_logical_graph(ast, &exposed_elements(ast, views(&workspace)[0]), &workspace.packages());
    let laid_out = layout_tree(&graph);
    let at = |name: &str| laid_out.nodes.iter().find(|n| n.name == name).unwrap();
    assert_eq!(at("a").y, at("b").y);
    assert!(at("a").x < at("b").x);
    assert_eq!(at("a1").x, at("a2").x);
    assert!(at("a1").y < at("a2").y);
    assert!(at("Root").y < at("a").y);
}

#[test]
fn renders_the_examples_as_their_committed_diagrams() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // And the views written by hand, for what no example draws.
    for (example, count) in [("examples/coffee-machine", 17), ("examples/survey-drone", 21), ("tests/views", 12)] {
        let folder = root.join(example);
        let mut files: Vec<String> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|e| e == "sysml"))
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        files.sort();
        let workspace = parse_sysml_files(&files).unwrap().workspace;
        let ast = &workspace.ast;
        let mut rendered = 0;
        for document in &workspace.documents {
            for view in declared_views(ast, document.root) {
                let source = Path::new(&document.path).strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                let title = DiagramTitle {
                    heading: view_heading(ast, view).to_string(),
                    definition: ast.text(view, ortho::parser::ast::Prop::Definition).map(String::from),
                    source,
                };
                let result =
                    render_view(&workspace, view, &title, &LIGHT, &folder.join("diagrams").to_string_lossy()).unwrap();
                let committed = folder.join("diagrams").join(view_file_name(ast, view));
                // As Git on Windows may check it out.
                let expected = std::fs::read_to_string(&committed).unwrap().replace("\r\n", "\n");
                assert!(result.content == expected, "{} is not what {example} renders to", committed.display());
                rendered += 1;
            }
        }
        assert_eq!(rendered, count, "{example}: every view");
    }
}

/// Every view of each example, rendered.
fn example_views<'a>(examples: &[&'a str]) -> Vec<(&'a str, RenderedView)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut views = Vec::new();
    for &example in examples {
        let mut files: Vec<String> = std::fs::read_dir(root.join(example))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|e| e == "sysml"))
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        files.sort();
        let workspace = parse_sysml_files(&files).unwrap().workspace;
        // A table of requirements has no boxes.
        let diagrams = render_views(&workspace, &LIGHT, "diagrams").unwrap().rendered;
        views.extend(diagrams.into_iter().filter(|view| view.file.ends_with(".svg")).map(|view| (example, view)));
    }
    views
}

#[test]
fn marks_every_box_with_the_line_that_declares_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for (example, view) in example_views(&["examples/coffee-machine", "examples/survey-drone"]) {
        let groups = marked_groups(&view.result.content);
        let boxes: Vec<_> =
            groups.into_iter().filter(|(marked, ..)| matches!(marked, Marked::Box | Marked::Point)).collect();
        // The summary counts the boxes first: `12 node(s), …` or `6 lifeline(s), …`.
        let drawn: usize = view.result.summary.split_once(' ').unwrap().0.parse().unwrap();
        assert_eq!(boxes.len(), drawn, "{example}: every box of {} is marked", view.file);
        for (marked, file, line, name) in boxes {
            assert!(file.starts_with(&format!("{example}/")), "{file} is named from the working folder");
            let text = std::fs::read_to_string(root.join(&file)).unwrap();
            let declared = text.lines().nth(line - 1).unwrap();
            // The dot where a state machine starts opens its `entry`, and the bullseye
            // where it is done the transition to it.
            if marked == Marked::Point {
                let (entry, done) = (declared.trim().starts_with("entry"), declared.contains("then done;"));
                assert!(entry || done, "{file} line {line}, `{declared}`, neither starts nor ends a machine");
                continue;
            }
            // `uiApp : UiApp` is declared as `part uiApp : UiApp;`, `brew [2]` as `part brew[2]`.
            let own = name.split([' ', ':', '[']).next().unwrap();
            assert!(declared.contains(own), "{file} line {line}, `{declared}`, does not declare '{name}'");
        }
    }
}

// A line opens what draws it: a `connect`, `interface` or `connection`, a `flow`, an
// `include`, an `import`, a `#refinement dependency`, the `actor` or `subject` of a
// use case, a `message`, or for a branch of the function tree the function below. A
// port opens its `port`, and a flow on a line its `flow`.
#[test]
fn marks_every_line_port_flow_and_message_with_what_draws_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let examples = ["examples/coffee-machine", "examples/survey-drone", "examples/web-shop"];
    let mut seen = std::collections::HashSet::new();
    for (example, view) in example_views(&examples) {
        let svg = &view.result.content;
        // Every line can be clicked: one unseen stroke for each line drawn, or in a
        // scenario for each message, which the summary counts: `6 lifeline(s), 11 message(s)`.
        let drawn = match view.result.summary.split_once(" lifeline(s), ") {
            Some((_, messages)) => messages.split(' ').next().unwrap().parse().unwrap(),
            None => svg.matches("<polyline points=").count(),
        };
        assert_eq!(
            svg.matches("<polyline class=\"hit\"").count(),
            drawn,
            "{example}: every line of {} is marked",
            view.file
        );
        for (marked, file, line, _) in marked_groups(svg) {
            let text = std::fs::read_to_string(root.join(&file)).unwrap();
            let declared = text.lines().nth(line - 1).unwrap();
            let keywords: &[&str] = match marked {
                Marked::Box | Marked::Point => continue,
                Marked::Line => &[
                    "connect",
                    "interface",
                    "connection",
                    "flow",
                    "include",
                    "import",
                    "dependency",
                    "actor",
                    "subject",
                    "message",
                    "action",
                    "transition",
                    "then",
                ],
                Marked::Port => &["port"],
                Marked::Flow => &["flow"],
            };
            let keyword = keywords.iter().find(|keyword| declared.contains(*keyword));
            assert!(
                keyword.is_some(),
                "{example}: a {marked:?} of {} opens {file} line {line}, `{declared}`",
                view.file
            );
            seen.insert((marked, *keyword.unwrap()));
        }
    }
    // Each kind of line is in some example, but a refinement (drill_down.rs) and a
    // flow with no connection under it (physical.rs).
    for keyword in ["connect", "include", "import", "actor", "subject", "message", "action", "transition", "then"] {
        assert!(seen.contains(&(Marked::Line, keyword)), "no line opens a `{keyword}`");
    }
    assert!(seen.contains(&(Marked::Port, "port")) && seen.contains(&(Marked::Flow, "flow")));
}

#[test]
fn writes_the_views_from_use_case_to_process_whatever_the_files_are_called() {
    // Alphabetically, the process view's file comes first and the use case view's last.
    let sources = vec![
        ("a.sysml".to_string(), "package P { part def A; part def B; occurrence def Run { part a : A; part b : B; message m from a to b; } view process : SequenceView { expose Run; } }".to_string()),
        ("b.sysml".to_string(), "package L { action def F { action g; } view logical : GeneralView { expose F; } }".to_string()),
        ("c.sysml".to_string(), "package U { part def S; use case def Do { subject s : S; } view 'use cases' : GeneralView { expose Do; } }".to_string()),
    ];
    let workspace = ortho::parser::workspace::Workspace::build(sources).unwrap();
    let rendered = render_views(&workspace, &LIGHT, "diagrams").unwrap().rendered;
    let kinds: Vec<DiagramKind> = rendered.iter().map(|view| diagram_kind(&workspace.ast, view.view)).collect();
    assert_eq!(kinds, [DiagramKind::UseCase, DiagramKind::Logical, DiagramKind::Process]);
}

#[test]
fn renders_every_view_it_can_draw_passes_over_the_rest_and_refuses_two_views_for_one_file() {
    let workspace = parse_ok(
        "package Every {
            action def A { action b; }
            view one : GeneralView { expose A; }
            view flows : ActionFlowView { expose A; }
            view two : GeneralView { expose A; }
        }",
    );
    let rendering = render_views(&workspace, &LIGHT, "diagrams").unwrap();
    assert_eq!(rendering.rendered.iter().map(|r| r.file.as_str()).collect::<Vec<_>>(), ["one.svg", "two.svg"]);
    let skipped: Vec<(&str, &str)> =
        rendering.skipped.iter().map(|s| (view_heading(&workspace.ast, s.view), s.reason.as_str())).collect();
    assert_eq!(
        skipped,
        [(
            "flows",
            "ortho renders a GeneralView, an InterconnectionView, a SequenceView, a StateTransitionView or a GridView, \
             not 'ActionFlowView'."
        )]
    );
    let twice = parse_ok(
        "package Twice {
            action def A;
            view 'Functions' : GeneralView { expose A; }
            view functions : GeneralView { expose A; }
        }",
    );
    let error = render_views(&twice, &LIGHT, "diagrams").err().unwrap();
    assert!(error.starts_with("'Functions' and 'functions' would both be written to functions.svg"), "{error}");
}

#[test]
fn names_the_file_that_declares_a_view_as_seen_from_the_working_folder() {
    let working = std::env::current_dir().unwrap();
    let inside = working.join("examples").join("model.sysml");
    assert_eq!(relative_to_working_folder(&inside.to_string_lossy()), "examples/model.sysml");
    assert_eq!(relative_to_working_folder("./examples/../model.sysml"), "model.sysml");
    let beside = working.parent().unwrap().join("other").join("model.sysml");
    assert_eq!(relative_to_working_folder(&beside.to_string_lossy()), "../other/model.sysml");
}

#[cfg(unix)]
#[test]
fn names_a_file_reached_through_a_link_as_inside_the_working_folder() {
    // As macOS's /var/folders/… is /private/var/folders/…, the working folder is given by
    // its real path while the model is named through the link.
    let base = std::env::temp_dir().join(format!("ortho-link-{}", std::process::id()));
    let real = base.join("private").join("work");
    std::fs::create_dir_all(real.join("models")).unwrap();
    let link = base.join("work");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let model = link.join("models").join("model.sysml");
    let real_text = real.to_string_lossy().into_owned();
    let model_text = model.to_string_lossy().into_owned();
    assert_eq!(ortho::pipeline::relative_path(&model_text, &real_text), "models/model.sysml");
    let diagrams = real.join("diagrams");
    assert_eq!(ortho::pipeline::relative_path(&model_text, &diagrams.to_string_lossy()), "../models/model.sysml");
    // A folder inside the working folder that links elsewhere keeps the name it is reached by.
    let elsewhere = base.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let shared = real.join("shared");
    let _ = std::fs::remove_file(&shared);
    std::os::unix::fs::symlink(&elsewhere, &shared).unwrap();
    let inside = shared.join("model.sysml").to_string_lossy().into_owned();
    assert_eq!(ortho::pipeline::relative_path(&inside, &real_text), "shared/model.sysml");
    std::fs::remove_dir_all(&base).unwrap();
}
