//! What parsing alone decides.
use ortho::parser::ast::{Ast, NodeId, Prop, Type};
use ortho::parser::{Continuation, continuation, declaration_starts, parse, position};
use std::path::Path;

fn parse_ok(text: &str) -> (Ast, NodeId) {
    let mut ast = Ast::default();
    let model = parse(&mut ast, text).unwrap_or_else(|e| panic!("{}: {}", position(text, e.offset).0, e.message));
    (ast, model)
}

/// The line of a syntax error, and what it says.
fn syntax_error(text: &str) -> (usize, String) {
    let error = parse(&mut Ast::default(), text).expect_err("a syntax error");
    (position(text, error.offset).0, error.message)
}

fn member_named(ast: &Ast, owner: NodeId, name: &str) -> NodeId {
    ast.children(owner, Prop::Members).find(|m| ast.text(*m, Prop::Name) == Some(name)).unwrap()
}

fn first_package(ast: &Ast, model: NodeId) -> NodeId {
    ast.children(model, Prop::Packages).next().unwrap()
}

#[test]
fn parses_part_defs_with_attributes_ports_and_nested_parts() {
    let (ast, model) = parse_ok(
        "package P {
            port def PowerPort { attribute voltage : Real; }
            part def Battery {
                attribute capacity : Real = 2590;
                port powerOut : PowerPort;
                part cell : Cell [4];
            }
            part def Cell;
        }",
    );
    let battery = member_named(&ast, first_package(&ast, model), "Battery");
    assert_eq!(ast[battery].ty, Type::PartDef);
    let types: Vec<Type> = ast.children(battery, Prop::Members).map(|m| ast[m].ty).collect();
    assert_eq!(types, [Type::AttributeUsage, Type::PortUsage, Type::PartUsage]);
    let cell = member_named(&ast, battery, "cell");
    assert_eq!(ast.text(cell, Prop::Type), Some("Cell"));
    let multiplicity = ast.children(cell, Prop::Multiplicities).next().unwrap();
    assert_eq!(ast.text(multiplicity, Prop::Lower), Some("4"));
    assert_eq!(ast[cell].parent, Some(battery));
}

#[test]
fn keeps_what_no_view_draws_as_written() {
    let (ast, model) = parse_ok(
        "package P {
            requirement def MassLimit;
            requirement massReq : MassLimit;
            satisfy massReq by drone;
        }",
    );
    let pkg = first_package(&ast, model);
    let definition = member_named(&ast, pkg, "MassLimit");
    assert_eq!((ast[definition].ty, ast.text(definition, Prop::Kind)), (Type::OtherDefinition, Some("requirement")));
    let usage = member_named(&ast, pkg, "massReq");
    assert_eq!(ast.text(usage, Prop::Kind), Some("requirement"));
    assert_eq!(ast.texts(usage, Prop::Types).collect::<Vec<_>>(), ["MassLimit"]);
    let satisfy = ast.children(pkg, Prop::Members).find(|m| ast[*m].ty == Type::SatisfyUsage).unwrap();
    let chain = |prop| ast.texts(ast.child(satisfy, prop).unwrap(), Prop::Segments).collect::<Vec<_>>();
    assert_eq!(chain(Prop::Requirement), ["massReq"]);
    assert_eq!(chain(Prop::Satisfier), ["drone"]);
}

#[test]
fn reads_what_a_state_runs_as_a_reference_or_as_an_action_of_its_own() {
    let (ast, model) = parse_ok(
        "package P {
            state def MachineStates {
                entry; then off;
                state off;
                state heating {
                    entry action warmUp;
                    do machine.water.heatWater;
                    exit Functions::coolDown;
                }
            }
        }",
    );
    let machine = member_named(&ast, first_package(&ast, model), "MachineStates");
    let heating = member_named(&ast, machine, "heating");
    let actions: Vec<(Option<&str>, Option<&str>, Option<&str>)> = ast
        .children(heating, Prop::Members)
        .map(|action| {
            let declared = ast.child(action, Prop::Action).and_then(|declared| ast.text(declared, Prop::Name));
            (ast.text(action, Prop::Kind), ast.text(action, Prop::Reference), declared)
        })
        .collect();
    assert_eq!(
        actions,
        [
            (Some("entry"), None, Some("warmUp")),
            (Some("do"), Some("machine.water.heatWater"), None),
            (Some("exit"), Some("Functions::coolDown"), None),
        ]
    );
    // `entry;` runs nothing; the succession after it names where the machine starts.
    let entry = ast.children(machine, Prop::Members).next().unwrap();
    assert_eq!((ast[entry].ty, ast.text(entry, Prop::Reference)), (Type::StateAction, None));
    assert!(ast.child(entry, Prop::Action).is_none());
}

#[test]
fn reads_a_quoted_name_without_its_quotes() {
    let (ast, model) = parse_ok(
        r"package 'Name Hardware' {
            part def 'Brew\tunit' { port 'water in' : 'Water port'; }
            part tank : 'Name Hardware'::Tank;
        }",
    );
    let pkg = first_package(&ast, model);
    assert_eq!(ast.text(pkg, Prop::Name), Some("Name Hardware"));
    let brew = member_named(&ast, pkg, "Brew\tunit");
    assert_eq!(ast.text(member_named(&ast, brew, "water in"), Prop::Type), Some("Water port"));
    assert_eq!(ast.text(member_named(&ast, pkg, "tank"), Prop::Type), Some("Name Hardware::Tank"));
}

#[test]
fn keeps_comments_in_the_model_and_notes_out_of_it() {
    let (ast, model) = parse_ok(
        r#"/* A comment on the whole file. */
        standard library package NameLibrary {
            doc /* Documentation of the package. */
            //* A note, which no tool keeps. */
            // Another note.
            comment about Engine /* About the engine. */
            part def Engine {
                doc <D1> locale "en_US" /* Documentation of the engine. */
                rep language "text" /* An engine. */
            }
        }
        library package NameOther {
            comment Note /* A named comment. */
        }"#,
    );
    assert_eq!(ast.children(model, Prop::Annotations).count(), 1);
    let library = first_package(&ast, model);
    assert!(ast.flag(library, Prop::IsStandard) && ast.flag(library, Prop::IsLibrary));
    let annotations: Vec<Type> = ast.children(library, Prop::Annotations).map(|a| ast[a].ty).collect();
    assert_eq!(annotations, [Type::Documentation, Type::Comment]);
    let engine = member_named(&ast, library, "Engine");
    let inner: Vec<Type> = ast.children(engine, Prop::Annotations).map(|a| ast[a].ty).collect();
    assert_eq!(inner, [Type::Documentation, Type::TextualRepresentation]);
}

#[test]
fn reads_every_kind_of_definition_and_usage() {
    parse_ok(
        "package Kinds {
            item def Fuel;
            enum def Color { red; green; enum blue; }
            abstract part def Vehicle {
                attribute mass : Real;
                ref item fuel : Fuel;
                part engine : Engine;
                port fuelIn : ~FuelPort;
            }
            part def Engine { event occurrence started; }
            port def FuelPort { in item fuel : Fuel; }
            part def Car :> Vehicle { part :>> engine : Engine; }
            connection def Hose { end part a : Engine; end part b : Engine; }
            allocation def Assign;
            state def Running;
            calc def Area;
            constraint def Limit;
            requirement def Speed { subject car : Car; }
            action def Drive { in fuel : Fuel; out distance : Real; }
            part car : Car {
                bind engine.started = engine.started;
                flow of Fuel from fuelIn to engine;
                exhibit state running : Running;
                #Safety part brake;
            }
            view def V;
            individual def Car1 :> Car;
            metadata def Safety;
            @Safety;
            dependency car to Car;
            occurrence def O { snapshot s; timeslice t; }
        }",
    );
}

#[test]
fn reads_values_and_expressions() {
    let (ast, model) = parse_ok(
        "package ExprKinds {
            private import ExprParts::*[@Safety];
            part def Car {
                attribute mass : Mass = 1500 [kg];
                attribute speed default := 3.6e1 * 2 ** 2;
                attribute fast = if speed > 100 ? true else false;
                attribute counts[*] = (1, 2, 3);
                attribute heavy = counts->select { in c; c > 1 }->size() >= 2 and not fast;
                constraint limit { mass <= 2000 [kg] }
                requirement r { require constraint { speed < 200 } }
            }
            calc def Area { in w : Real; in h : Real; return a : Real = w * h; }
            view v : GeneralView { filter @Safety; }
        }",
    );
    let car = member_named(&ast, first_package(&ast, model), "Car");
    let speed = member_named(&ast, car, "speed");
    assert!(ast.flag(speed, Prop::IsDefault) && ast.flag(speed, Prop::IsInitial));
    // `**` binds tighter than `*`.
    let times = ast.child(speed, Prop::Value).unwrap();
    assert_eq!(ast.text(times, Prop::Operator), Some("*"));
    assert_eq!(ast.text(ast.child(times, Prop::Right).unwrap(), Prop::Operator), Some("**"));
}

#[test]
fn requires_an_import_to_state_its_visibility() {
    assert!(parse(&mut Ast::default(), "package A { part def X; } package B { import A::*; }").is_err());
    for visibility in ["private", "protected", "public"] {
        parse_ok(&format!("package A {{ part def X; }} package B {{ {visibility} import A::*; }}"));
    }
}

#[test]
fn a_syntax_error_says_where_and_what_it_expected() {
    assert_eq!(syntax_error("package P {\n    part a b;\n}"), (2, "Expected ';' or '{' but found 'b'.".to_string()));
    assert_eq!(
        syntax_error("package P {\n    part a"),
        (2, "Expected ';' or '{' but found the end of the file.".to_string())
    );
    assert_eq!(syntax_error("package P {\n\n  part a : ;\n}"), (3, "Expected a name but found ';'.".to_string()));
    assert_eq!(
        syntax_error("package P {\n"),
        (2, "Expected a declaration or an expression but found the end of the file.".to_string())
    );
    assert_eq!(syntax_error("package é;"), (1, "Unexpected character 'é'.".to_string()));
    assert_eq!(syntax_error("package P;\n'open"), (2, "Unexpected character '''.".to_string()));
}

#[test]
fn a_file_that_does_not_parse_adds_nothing() {
    let mut ast = Ast::default();
    let model = parse(&mut ast, "package Kept;").unwrap();
    assert!(parse(&mut ast, "package Broken { part a b; }").is_err());
    assert_eq!(ast.text(first_package(&ast, model), Prop::Name), Some("Kept"));
    let another = parse(&mut ast, "package Next;").unwrap();
    assert_eq!(ast.text(first_package(&ast, another), Prop::Name), Some("Next"));
}

#[test]
fn counts_lines_and_characters_as_an_editor_does() {
    assert_eq!(position("a\nb", 2), (2, 1));
    assert_eq!(position("a\r\nb", 3), (2, 1));
    assert_eq!(position("a\rb", 2), (2, 1));
    assert_eq!(position("\n\nabc", 4), (3, 3));
    assert_eq!(position("\u{1F600}x", 4), (1, 3));
}

#[test]
fn reads_the_examples_and_fixtures() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut read = 0;
    for folder in ["examples/coffee-machine", "examples/survey-drone", "tests/fixtures"] {
        for entry in std::fs::read_dir(root.join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "sysml") {
                parse_ok(&std::fs::read_to_string(path).unwrap());
                read += 1;
            }
        }
    }
    assert_eq!(read, 21);
}

#[test]
fn reads_an_end_with_only_a_name_and_a_multiplicity_as_its_own() {
    let (ast, model) = parse_ok("package P { connection def Link { end a [1]; end [0..*] { } end c [1] part d; } }");
    let link = ast.children(first_package(&ast, model), Prop::Members).next().unwrap();
    let ends: Vec<NodeId> = ast.children(link, Prop::Members).collect();
    assert_eq!(ast.text(ends[0], Prop::Name), Some("a"));
    assert!(ast.child(ends[0], Prop::Multiplicity).is_some());
    assert_eq!(ast.text(ends[0], Prop::CrossName), None);
    assert_eq!(ast.text(ends[1], Prop::Name), None);
    assert!(ast.child(ends[1], Prop::Multiplicity).is_some());
    // Before a usage, they are what crosses.
    assert_eq!(ast.text(ends[2], Prop::Name), Some("d"));
    assert_eq!(ast.text(ends[2], Prop::CrossName), Some("c"));
    assert!(ast.child(ends[2], Prop::EndMultiplicity).is_some());
}

#[test]
fn reads_metadata_in_a_relationships_body_as_any_annotation() {
    // SysML v2 §8.2.2.2: a relationship's body holds annotations, metadata among them.
    let (ast, model) = parse_ok(
        "package P {
            dependency refineTag from Vehicle to CarIsVehicle {
                doc /* A refinement, as the source model records it. */
                @RefineData { isRefine = true; }
            }
        }",
    );
    let dependency = member_named(&ast, first_package(&ast, model), "refineTag");
    let annotations: Vec<NodeId> = ast.children(dependency, Prop::Annotations).collect();
    assert_eq!(annotations.iter().map(|a| ast[*a].ty).collect::<Vec<_>>(), [Type::Documentation, Type::MetadataUsage]);
    assert_eq!(ast.text(annotations[1], Prop::Type), Some("RefineData"));
}

#[test]
fn reads_a_body_as_an_expression_of_its_own_as_in_a_guard() {
    // KerML §8.2.5.8.3: a body expression is a base expression.
    let (ast, model) = parse_ok(
        "package P {
            action def Steps {
                action a1;
                action a2;
                succession first a1 if { return : Boolean; language \"OCL2.0\" /* x > 0 */ }.result then a2;
            }
        }",
    );
    let steps = member_named(&ast, first_package(&ast, model), "Steps");
    let guard = ast.children(steps, Prop::Members).find_map(|m| ast.child(m, Prop::Guard)).unwrap();
    assert_eq!(ast[guard].ty, Type::FeatureChainExpression);
    assert_eq!(ast.text(guard, Prop::Member), Some("result"));
    let body = ast.child(guard, Prop::Source).unwrap();
    assert_eq!(ast[body].ty, Type::BodyExpression);
    assert_eq!(
        ast.children(body, Prop::Annotations).map(|a| ast[a].ty).collect::<Vec<_>>(),
        [Type::TextualRepresentation]
    );
}

#[test]
fn what_may_come_where_the_text_breaks_off() {
    // Each word offered where a declaration may start begins one.
    for start in declaration_starts() {
        let text = match start.as_str() {
            "standard" => "package P { standard library package ".to_string(),
            "library" => "package P { library package ".to_string(),
            _ => format!("package P {{ {start} "),
        };
        assert!(matches!(continuation(&text), Continuation::Expected(_)), "{start}");
    }
    let Continuation::Expected(expected) = continuation("package P { ") else { panic!() };
    assert!(expected.contains(&"a declaration"));
    let Continuation::Expected(expected) = continuation("package P { part heater : ") else { panic!() };
    assert!(expected.contains(&"a name"));
    assert_eq!(continuation("package P { } "), Continuation::Complete);
    assert_eq!(continuation("package P { // part "), Continuation::Inside);
    assert_eq!(continuation("package P { doc /* part "), Continuation::Inside);
    assert_eq!(continuation("package P { part a : ; part "), Continuation::Broken);
}
