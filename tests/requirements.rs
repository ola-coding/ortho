//! The table of requirements: a GridView as Markdown, and what `satisfy` and `verify` are checked for.
use ortho::diagrams::requirements::comment_paragraphs;
use ortho::model::views::{DiagramKind, diagram_kind};
use ortho::parser::workspace::{Severity, Workspace};
use ortho::pipeline::render_views;
use ortho::render::theme::LIGHT;

const REQUIREMENTS: &str = "package CoffeeMachineRequirements {
    private import ModelingMetadata::*;
    private import StandardViewDefinitions::*;

    requirement <'REQ-001'> brewTime {
        doc /* The machine shall deliver an espresso
             * within 30 s of the user's choice.
             *
             * Timed from the press of a button. */
        @Rationale { text = \"Users compare the wait with a café's.\"; }
        requirement <'REQ-002'> heatUp {
            doc /* The water shall reach 92 °C within 25 s from cold. */
        }
        requirement <'REQ-003'> extraction {
            doc /* The water shall reach the brew unit at 9 bar. */
        }
    }
    requirement <'REQ-004'> dryRunCutoff {
        doc /* The heater shall switch off within 2 s when the tank runs dry. */
        @Rationale { text = \"A heater running dry can crack.\"; }
    }
    requirement <'REQ-005'> beverageChoice {
        doc /* The user shall choose a beverage on a touch display. */
    }

    view 'Requirements — Coffee Machine' : GridView {
        doc /* What the coffee machine shall do. */
        expose CoffeeMachineRequirements::**;
    }
}";

const PHYSICAL: &str = "package Physical {
    private import StandardViewDefinitions::*;
    part def Display { satisfy CoffeeMachineRequirements::beverageChoice; }
    part def CoffeeMachine {
        part heater;
        part pump;
        part display : Display;
    }
    part machine : CoffeeMachine;
    satisfy CoffeeMachineRequirements::brewTime by machine.heater;
    satisfy CoffeeMachineRequirements::brewTime by machine.pump;
    satisfy CoffeeMachineRequirements::brewTime.heatUp by machine.heater;
    view 'Physical' : InterconnectionView { expose machine; }
}";

fn build(files: &[(&str, &str)]) -> Workspace {
    let sources = files.iter().map(|(path, text)| (path.to_string(), text.to_string())).collect();
    Workspace::build(sources).unwrap_or_else(|failures| panic!("{failures:?}"))
}

fn reported(workspace: &Workspace, severity: Severity) -> Vec<String> {
    let all = workspace.documents.iter().flat_map(|document| &document.diagnostics);
    all.filter(|d| d.severity == severity).map(|d| d.message.clone()).collect()
}

#[test]
fn writes_a_grid_view_of_requirements_as_a_markdown_specification() {
    let workspace = build(&[("spec/requirements.sysml", REQUIREMENTS), ("spec/physical.sysml", PHYSICAL)]);
    let rendering = render_views(&workspace, &LIGHT, "spec/diagrams").unwrap();
    let table = &rendering.rendered[1];
    assert_eq!(diagram_kind(&workspace.ast, table.view), DiagramKind::Requirements);
    assert_eq!(table.file, "requirements-coffee-machine.md");
    assert_eq!(table.result.summary, "5 requirement(s), 4 satisfied");
    assert_eq!(table.warning, None);
    let expected = "# Requirements — Coffee Machine

<sub>Rendered by ortho from [requirements.sysml](../requirements.sysml). Edit the model, not this file.</sub>

What the coffee machine shall do.

5 requirements, 4 satisfied. Not satisfied: [REQ-004](#dryruncutoff).

## brewTime

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-001 | The machine shall deliver an espresso within 30 s of the user's choice.<br><br>Timed from the press of a button. | Users compare the wait with a café's. | — |

### heatUp

| ID | Statement | Status |
|:---|:---|:---|
| REQ-002 | The water shall reach 92 °C within 25 s from cold. | — |

### extraction

| ID | Statement | Status |
|:---|:---|:---|
| REQ-003 | The water shall reach the brew unit at 9 bar. | — |

## dryRunCutoff

| ID | Statement | Rationale | Status |
|:---|:---|:---|:---|
| REQ-004 | The heater shall switch off within 2 s when the tank runs dry. | A heater running dry can crack. | — |

## beverageChoice

| ID | Statement | Status |
|:---|:---|:---|
| REQ-005 | The user shall choose a beverage on a touch display. | — |

## Traceability

| ID | Requirement | Satisfied by |
|:---|:---|:---|
| [REQ-001](#brewtime) | brewTime | [machine.heater](../physical.sysml#L5), [machine.pump](../physical.sysml#L6) |
| [REQ-002](#heatup) | &emsp;heatUp | [machine.heater](../physical.sysml#L5) |
| [REQ-003](#extraction) | &emsp;extraction | through [REQ-001](#brewtime) |
| [REQ-004](#dryruncutoff) | dryRunCutoff | — |
| [REQ-005](#beveragechoice) | beverageChoice | [Display](../physical.sysml#L3) |
";
    assert_eq!(table.result.content, expected);
    // Written last, after the diagrams.
    assert_eq!(rendering.rendered[0].file, "physical.svg");
}

#[test]
fn warns_of_a_requirement_nothing_satisfies_once_the_model_has_a_solution_view() {
    let workspace = build(&[("spec/requirements.sysml", REQUIREMENTS), ("spec/physical.sysml", PHYSICAL)]);
    assert_eq!(reported(&workspace, Severity::Error), Vec::<String>::new());
    assert_eq!(
        reported(&workspace, Severity::Warning),
        [
            "Nothing satisfies 'dryRunCutoff'. Satisfy it, or a requirement it is in, by what it is a requirement of: the system, or for a derived one its part."
        ]
    );
    // Without a solution view, the requirements wait for one.
    let alone = build(&[("spec/requirements.sysml", REQUIREMENTS)]);
    assert_eq!(reported(&alone, Severity::Warning), Vec::<String>::new());
}

#[test]
fn warns_of_a_requirement_without_an_id_or_with_the_id_of_another() {
    let workspace = build(&[(
        "model.sysml",
        "package Spec { private import StandardViewDefinitions::*;
            requirement <'REQ-001'> a;
            requirement b;
            requirement <'REQ-001'> c;
            requirement <'REQ-001'> notListed;
            view table : GridView { expose Spec::a; expose Spec::b; expose Spec::c; }
        }",
    )]);
    assert_eq!(
        reported(&workspace, Severity::Warning),
        [
            "'b' has no ID for the table of requirements to list it by. Give it one as its short name, as in requirement <'REQ-1'> 'b'.",
            "'REQ-001' is the ID of 'a' too. Give each requirement an ID of its own.",
        ]
    );
}

#[test]
fn says_what_a_satisfy_meant_when_it_names_nothing_or_no_requirement() {
    let workspace = build(&[
        ("spec/requirements.sysml", REQUIREMENTS),
        (
            "spec/physical.sysml",
            "package Physical {
                part def CoffeeMachine { part heater; part pump; }
                part machine : CoffeeMachine;
                satisfy CoffeeMachineRequirements::brewTym by machine.heater;
                satisfy CoffeeMachineRequirements::heatUp by machine.heater;
                satisfy CoffeeMachineRequirements::brewTime by machine.pmp;
                satisfy machine by machine.pump;
            }",
        ),
    ]);
    assert_eq!(
        reported(&workspace, Severity::Error),
        [
            "Could not resolve reference to Feature named 'CoffeeMachineRequirements::brewTym'. Did you mean 'CoffeeMachineRequirements::brewTime'?",
            "Could not resolve reference to Feature named 'CoffeeMachineRequirements::heatUp'. Did you mean 'CoffeeMachineRequirements::brewTime.heatUp'?",
            "Could not resolve reference to Feature named 'pmp'. Did you mean 'pump'?",
            "'machine' is not a requirement, so it cannot be satisfied.",
        ]
    );
}

#[test]
fn warns_of_a_satisfier_that_is_not_the_requirements_subject_since_satisfying_makes_it_that() {
    let workspace = build(&[(
        "model.sysml",
        "package Model {
            part def Machine;
            part def Tank;
            part def Built :> Machine { part tank : Tank; }
            requirement <'R-1'> capacity {
                subject machine : Machine;
                requirement <'R-1.1'> refill;
            }
            requirement <'R-2'> quiet { subject anything; }
            requirement <'R-3'> clean;
            part built : Built {
                satisfy capacity;
                satisfy capacity.refill by built.tank;
                satisfy quiet by built.tank;
                satisfy clean by built.tank;
            }
            satisfy capacity by built.tank;
        }",
    )]);
    assert_eq!(reported(&workspace, Severity::Error), Vec::<String>::new());
    let not_subject = |requirement: &str| {
        format!(
            "'built.tank' satisfies '{requirement}', whose subject is a Machine, which 'built.tank' is not: a satisfy makes its satisfier the requirement's subject. Satisfy it in Machine, or in what specializes it, and give 'built.tank' a requirement derived from it to satisfy."
        )
    };
    // A nested requirement without a subject of its own has the one around it.
    assert_eq!(reported(&workspace, Severity::Warning), [not_subject("refill"), not_subject("capacity")]);
}

#[test]
fn says_what_each_requirement_is_allocated_to_once_one_is_and_draws_it_on_no_deployment_view() {
    let model = |allocated: &str| {
        build(&[(
            "model.sysml",
            &format!(
                "package Model {{
            private import StandardViewDefinitions::*;
            requirement <'R-1'> capacity {{ requirement <'R-1.1'> refill; }}
            requirement <'R-2'> dose;
            part def Tank;
            part def Pump;
            package Software {{ part def Control {{ satisfy capacity; satisfy dose; }} }}
            part def Machine {{ part tank : Tank; part spare : Tank; part pump : Pump; {allocated} }}
            part machine : Machine;
            package Deployed {{
                part sw {{ part control : Software::Control; }}
                allocate sw.control to machine.pump;
                allocate dose to sw.control;
            }}
            view table : GridView {{ expose capacity; {} }}
            view software : GeneralView {{ expose Software; }}
            view deployed : GeneralView {{ expose Deployed; }}
        }}",
                if allocated.is_empty() { "" } else { "expose dose;" }
            ),
        )])
    };
    let traceability = |workspace: &Workspace| {
        let rendering = render_views(workspace, &LIGHT, ".").unwrap();
        let table = rendering.rendered.iter().find(|r| r.file == "table.md").unwrap();
        table.result.content.split("## Traceability\n\n").nth(1).unwrap().to_string()
    };
    let allocated = model(
        "allocate capacity.refill to tank; allocate capacity.refill to pump; allocate capacity.refill to tank; allocate capacity to tank; allocate capacity to spare;",
    );
    assert_eq!(reported(&allocated, Severity::Error), Vec::<String>::new());
    // An allocated requirement is not software that the implementation view lacks.
    assert_eq!(reported(&allocated, Severity::Warning), Vec::<String>::new());
    assert_eq!(
        traceability(&allocated),
        "| ID | Requirement | Allocated to | Satisfied by |
|:---|:---|:---|:---|
| [R-1](#capacity) | capacity | [tank](model.sysml#L8), [spare](model.sysml#L8) | [Control](model.sysml#L7) |
| [R-1.1](#refill) | &emsp;refill | [Tank](model.sysml#L5), [Pump](model.sysml#L6) | through [R-1](#capacity) |
| [R-2](#dose) | dose | [Control](model.sysml#L7) | [Control](model.sysml#L7) |
"
    );
    let rendering = render_views(&allocated, &LIGHT, ".").unwrap();
    let deployed = &rendering.rendered.iter().find(|r| r.file == "deployed.svg").unwrap().result.content;
    assert!(deployed.contains("sw::control") && !deployed.contains("dose"), "{deployed}");
    // A table with no allocated requirement has no such column.
    assert!(traceability(&model("")).starts_with("| ID | Requirement | Satisfied by |\n"));
}

#[test]
fn keeps_a_view_of_modules_an_implementation_view_when_a_requirement_is_allocated_there() {
    let workspace = build(&[(
        "model.sysml",
        "package Software {
            private import StandardViewDefinitions::*;
            requirement <'R-1'> quick;
            part def App { part cache; allocate quick to cache; }
            view software : GeneralView { expose Software; }
        }",
    )]);
    let ast = &workspace.ast;
    let views = ast.with_all_contents(workspace.documents[0].root);
    let view = views.into_iter().find(|node| ast[*node].ty == ortho::parser::ast::Type::ViewUsage).unwrap();
    assert_eq!(diagram_kind(ast, view), DiagramKind::Implementation);
}

#[test]
fn skips_a_grid_view_of_anything_but_requirements() {
    let workspace = build(&[(
        "model.sysml",
        "package P { private import StandardViewDefinitions::*; part def A; part a : A; view parts : GridView { expose a; } }",
    )]);
    let rendering = render_views(&workspace, &LIGHT, "diagrams").unwrap();
    assert!(rendering.rendered.is_empty());
    assert_eq!(rendering.skipped[0].reason, "A GridView exposes packages or requirements.");
}

#[test]
fn reads_a_comment_body_as_paragraphs() {
    assert_eq!(comment_paragraphs("/* One line. */"), ["One line."]);
    assert_eq!(
        comment_paragraphs("/*\n * First,\n * continued.\n *\n * Second.\n */"),
        ["First, continued.", "Second."]
    );
}

#[test]
fn escapes_what_markdown_would_read_as_markup() {
    let workspace = build(&[(
        "my model.sysml",
        "package P { private import StandardViewDefinitions::*;
            requirement <'R_1'> 'pipe|and*star' { doc /* 1. Use <b>no</b> | markup. */ }
            view table : GridView { expose P::*; }
        }",
    )]);
    let content = &render_views(&workspace, &LIGHT, ".").unwrap().rendered[0].result.content;
    assert!(content.contains("from [my model.sysml](my%20model.sysml)."), "{content}");
    assert!(
        content.contains(
            "## pipe\\|and\\*star\n\n| ID | Statement | Status |\n|:---|:---|:---|\n| R\\_1 | 1. Use \\<b\\>no\\</b\\> \\| markup. | — |\n"
        ),
        "{content}"
    );
    assert!(content.contains("| [R\\_1](#pipeandstar) | pipe\\|and\\*star | — |"), "{content}");
}

const VERIFICATION: &str = "package Verification {
    private import VerificationCases::*;
    private import CoffeeMachineRequirements::*;

    verification def 'Brew test' {
        @VerificationMethod { kind = VerificationMethodKind::test; }
        objective {
            verify brewTime;
            verify brewTime.heatUp;
        }
    }
    verification def 'Display check' {
        @VerificationMethod { kind = (VerificationMethodKind::inspect, demo); }
        objective { verify beverageChoice; }
    }
    verification def 'Cut-off test' {
        objective { verify dryRunCutoff; }
    }
}";

#[test]
fn shows_each_requirements_status_last_in_its_box_and_lists_the_open_ones() {
    let requirements = REQUIREMENTS
        .replace(
            "doc /* The water shall reach 92 °C within 25 s from cold. */",
            "doc /* The water shall reach 92 °C within 25 s from cold. */ @StatusInfo { status = StatusKind::tbr; }",
        )
        .replace(
            "@Rationale { text = \"A heater running dry can crack.\"; }",
            "@Rationale { text = \"A heater running dry can crack.\"; } metadata ModelingMetadata::StatusInfo { status = StatusKind::done; }",
        )
        .replace(
            "doc /* The user shall choose a beverage on a touch display. */",
            "doc /* The user shall choose a beverage on a touch display. */ @StatusInfo { status = StatusKind::tbd; }",
        );
    let workspace = build(&[("spec/requirements.sysml", &requirements), ("spec/physical.sysml", PHYSICAL)]);
    let content = &render_views(&workspace, &LIGHT, "spec/diagrams").unwrap().rendered[1].result.content;
    assert!(
        content.contains(
            "5 requirements, 4 satisfied. Not satisfied: [REQ-004](#dryruncutoff). To be determined: [REQ-005](#beveragechoice). To be resolved: [REQ-002](#heatup).\n"
        ),
        "{content}"
    );
    assert!(content.contains("| REQ-002 | The water shall reach 92 °C within 25 s from cold. | TBR |\n"), "{content}");
    assert!(content.contains("| A heater running dry can crack. | Done |\n"), "{content}");
    // Without a verification case, the traceability table says nothing of verification.
    assert!(content.contains("| ID | Requirement | Satisfied by |\n|:---|:---|:---|\n"), "{content}");
}

#[test]
fn says_what_verifies_each_requirement_once_the_model_has_a_verification_case() {
    let workspace = build(&[
        ("spec/requirements.sysml", REQUIREMENTS),
        ("spec/physical.sysml", PHYSICAL),
        ("spec/verification.sysml", VERIFICATION),
    ]);
    assert_eq!(reported(&workspace, Severity::Error), Vec::<String>::new());
    let rendering = render_views(&workspace, &LIGHT, "spec/diagrams").unwrap();
    let table = &rendering.rendered[1].result;
    assert_eq!(table.summary, "5 requirement(s), 4 satisfied, 4 verified");
    let content = &table.content;
    assert!(
        content.contains(
            "5 requirements, 4 satisfied, 4 verified. Not satisfied: [REQ-004](#dryruncutoff). Not verified: [REQ-003](#extraction).\n"
        ),
        "{content}"
    );
    let traceability = "| ID | Requirement | Satisfied by | Verified by |
|:---|:---|:---|:---|
| [REQ-001](#brewtime) | brewTime | [machine.heater](../physical.sysml#L5), [machine.pump](../physical.sysml#L6) | [Brew test](../verification.sysml#L5) (Test) |
| [REQ-002](#heatup) | &emsp;heatUp | [machine.heater](../physical.sysml#L5) | [Brew test](../verification.sysml#L5) (Test) |
| [REQ-003](#extraction) | &emsp;extraction | through [REQ-001](#brewtime) | — |
| [REQ-004](#dryruncutoff) | dryRunCutoff | — | [Cut-off test](../verification.sysml#L16) |
| [REQ-005](#beveragechoice) | beverageChoice | [Display](../physical.sysml#L3) | [Display check](../verification.sysml#L12) (Inspection, Demonstration) |
";
    assert!(content.ends_with(traceability), "{content}");
}

#[test]
fn warns_of_a_requirement_nothing_verifies_once_the_model_has_a_verification_case() {
    let workspace = build(&[
        ("spec/requirements.sysml", REQUIREMENTS),
        ("spec/physical.sysml", PHYSICAL),
        ("spec/verification.sysml", VERIFICATION),
    ]);
    // Verifying brewTime does not verify extraction, nested in it.
    let warnings = reported(&workspace, Severity::Warning);
    assert!(
        warnings.contains(
            &"No verification case verifies 'extraction'. Name it with `verify` in the objective of the case that shows it is met.".to_string()
        ),
        "{warnings:?}"
    );
    assert_eq!(warnings.iter().filter(|warning| warning.contains("verif")).count(), 1, "{warnings:?}");
    // Without one, verification is not planned yet.
    let unplanned = build(&[("spec/requirements.sysml", REQUIREMENTS), ("spec/physical.sysml", PHYSICAL)]);
    assert!(!reported(&unplanned, Severity::Warning).iter().any(|warning| warning.contains("verif")));
}

#[test]
fn says_what_a_verify_meant_when_it_names_nothing_or_no_requirement() {
    let workspace = build(&[
        ("spec/requirements.sysml", REQUIREMENTS),
        (
            "spec/verification.sysml",
            "package Verification {
                part machine;
                verification def 'Brew test' {
                    objective {
                        verify CoffeeMachineRequirements::brewTym;
                        verify machine;
                        verify requirement declared;
                    }
                }
            }",
        ),
    ]);
    assert_eq!(
        reported(&workspace, Severity::Error),
        [
            "Could not resolve reference to Feature named 'CoffeeMachineRequirements::brewTym'. Did you mean 'CoffeeMachineRequirements::brewTime'?",
            "'machine' is not a requirement, so it cannot be verified.",
        ]
    );
}

#[test]
fn resolves_the_ends_of_a_derivation_and_checks_it_as_the_library_defines_it() {
    let workspace = build(&[
        ("spec/requirements.sysml", REQUIREMENTS),
        (
            "spec/derivation.sysml",
            "package Derivations {
                private import RequirementDerivation::*;
                private import CoffeeMachineRequirements::*;
                part machine;
                #derivation connection {
                    end #original ::> brewTime;
                    end #derive ::> brewTime.heatUp;
                    end #derive ::> brewTime.extraction;
                }
                #derivation connection {
                    end #original ::> brewTym;
                    end #derive ::> brewTime.heatUpp;
                    end #derive ::> machine;
                }
                #derivation connection {
                    end #original ::> dryRunCutoff;
                    end #derive ::> dryRunCutoff;
                }
                #derivation connection {
                    end ::> brewTime;
                    end ::> dryRunCutoff;
                }
                connection { end ::> machine; end ::> machine; }
            }",
        ),
    ]);
    assert_eq!(
        reported(&workspace, Severity::Error),
        [
            "Could not resolve reference to Feature named 'brewTym'. Did you mean 'CoffeeMachineRequirements::brewTime'?",
            "Could not resolve reference to Feature named 'heatUpp'. Did you mean 'heatUp'?",
            "'machine' is not a requirement, so it cannot be an end of a derivation.",
            "'dryRunCutoff' is the original requirement of this derivation, so it cannot be derived in it too.",
            "A derivation has one original requirement, its end tagged #original, but this one has 0.",
            "A derivation has one or more requirements derived from the original, its ends tagged #derive, but this one has none.",
        ]
    );
}

#[test]
fn checks_only_what_the_ends_name_in_a_derivation_typed_by_a_derivation_def() {
    // As OMG's RequirementDerivationExample has it: the def's ends carry the roles.
    let workspace = build(&[(
        "model.sysml",
        "package P {
            private import RequirementDerivation::*;
            requirement def Req1;
            requirement def Req1_1;
            #derivation connection def Req1_Derivation {
                end #original r1 : Req1;
                end #derive r1_1 : Req1_1;
            }
            requirement req1 : Req1;
            requirement req1_1 : Req1_1;
            #derivation connection : Req1_Derivation {
                end r1 ::> req1;
                end r1_1 ::> req1_11;
            }
        }",
    )]);
    assert_eq!(
        reported(&workspace, Severity::Error),
        ["Could not resolve reference to Feature named 'req1_11'. Did you mean 'P::req1_1'?"]
    );
}

#[test]
fn sections_a_table_by_package_and_says_what_each_requirement_is_derived_from() {
    let workspace = build(&[(
        "spec/requirements.sysml",
        "package SystemRequirements { private import StandardViewDefinitions::*;
            doc /* What the machine shall do. */
            private import RequirementDerivation::*;
            requirement <'REQ-1'> 'Mains power' { doc /* The machine shall draw at most 1.5 kW. */ }
            package 'Part requirements' {
                doc /* What each part shall do. */
                requirement <'PART-1'> 'Heater power' { doc /* The heater shall draw at most 1300 W. */ }
                requirement <'PART-2'> 'Pump power' { doc /* The pump shall draw at most 60 W. */ }
                #derivation connection {
                    end #original ::> 'Mains power';
                    end #derive ::> 'Heater power';
                    end #derive ::> 'Pump power';
                }
            }
            view 'Requirements' : GridView { expose SystemRequirements; }
        }",
    )]);
    assert_eq!(reported(&workspace, Severity::Error), Vec::<String>::new());
    let content = &render_views(&workspace, &LIGHT, "spec/diagrams").unwrap().rendered[0].result.content;
    let expected_tail = "## SystemRequirements

What the machine shall do.

### Mains power

| ID | Statement | Status |
|:---|:---|:---|
| REQ-1 | The machine shall draw at most 1.5 kW. | — |

## Part requirements

What each part shall do.

### Heater power

| ID | Statement | Status |
|:---|:---|:---|
| PART-1 | The heater shall draw at most 1300 W. | — |

### Pump power

| ID | Statement | Status |
|:---|:---|:---|
| PART-2 | The pump shall draw at most 60 W. | — |

## Traceability

### SystemRequirements

| ID | Requirement | Satisfied by |
|:---|:---|:---|
| [REQ-1](#mains-power) | Mains power | — |

### Part requirements

| ID | Requirement | Derived from | Satisfied by |
|:---|:---|:---|:---|
| [PART-1](#heater-power) | Heater power | [REQ-1](#mains-power) | — |
| [PART-2](#pump-power) | Pump power | [REQ-1](#mains-power) | — |
";
    assert!(content.ends_with(expected_tail), "{content}");
}

#[test]
fn names_an_original_the_table_does_not_list_and_reads_roles_from_a_derivation_def() {
    // As OMG's RequirementDerivationExample has it: the def's ends carry the roles.
    let workspace = build(&[(
        "model.sysml",
        "package P { private import StandardViewDefinitions::*;
            private import RequirementDerivation::*;
            requirement def Req1;
            requirement def Req1_1;
            #derivation connection def Req1_Derivation {
                end #original r1 : Req1;
                end #derive r1_1 : Req1_1;
            }
            package Top { requirement <'TOP-1'> req1 : Req1; }
            package Lower {
                requirement <'LOW-1'> req1_1 : Req1_1;
                #derivation connection : Req1_Derivation {
                    end r1 ::> Top::req1;
                    end r1_1 ::> req1_1;
                }
                view 'Lower table' : GridView { expose Lower; }
            }
        }",
    )]);
    assert_eq!(reported(&workspace, Severity::Error), Vec::<String>::new());
    let content = &render_views(&workspace, &LIGHT, ".").unwrap().rendered[0].result.content;
    assert!(content.contains("| [LOW-1](#req1_1) | req1\\_1 | TOP-1 | — |\n"), "{content}");
    // One package, so no sections.
    assert!(content.contains("\n## req1\\_1\n"), "{content}");
}

const FORMAL: &str = "package Spec {
    private import ISQ::*;
    private import SI::*;
    private import StandardViewDefinitions::*;
    part def Machine;

    requirement def Bounded {
        attribute actual : DurationValue;
        require constraint { actual >= 0 [s] }
    }
    requirement def TimeLimit :> Bounded {
        attribute limit : DurationValue;
        require constraint { actual <= limit }
    }
    requirement <'R-1'> heatUp : TimeLimit {
        doc /* The machine shall heat up within 30 s. */
        subject machine : Machine;
        attribute start : CelsiusTemperatureValue;
        assume constraint { start == 20 ['°C'] }
        attribute :>> limit = 30 [s];
    }
    requirement <'R-2'> capacity {
        doc /* The machine shall hold at least 1.5 L. */
        subject machine : Machine;
        attribute capacity : VolumeValue;
        require constraint { capacity >= 1.5 [L] }
    }
    requirement <'R-3'> quiet : Elsewhere::Quiet {
        doc /* The machine shall be quiet. */
    }
    requirement <'R-4'> plain {
        doc /* The machine shall be plain. */
    }
    view requirements : GridView { expose Spec::*; }
}";

#[test]
fn shows_a_requirements_formal_part_under_its_box_with_what_its_defs_give_it() {
    let workspace = build(&[("spec.sysml", FORMAL)]);
    let content = &render_views(&workspace, &LIGHT, ".").unwrap().rendered[0].result.content;
    // What the defs give comes first, the most general first, and an attribute the
    // requirement redefines keeps the def's type and takes the requirement's value.
    let heat_up = "| R-1 | The machine shall heat up within 30 s. | — |

| Defined by | Subject | Attributes | Assume constraints | Require constraints |
|:---|:---|:---|:---|:---|
| [TimeLimit](spec.sysml#L11) | `machine : Machine` | `actual : DurationValue`<br>`limit : DurationValue = 30 [s]`<br>`start : CelsiusTemperatureValue` | `start == 20 ['°C']` | `actual >= 0 [s]`<br>`actual <= limit` |
";
    assert!(content.contains(heat_up), "{content}");
    let capacity = "| R-2 | The machine shall hold at least 1.5 L. | — |

| Subject | Attributes | Require constraints |
|:---|:---|:---|
| `machine : Machine` | `capacity : VolumeValue` | `capacity >= 1.5 [L]` |
";
    assert!(content.contains(capacity), "{content}");
    // A def the model does not declare is named as written, with nothing to link to.
    let quiet = "| R-3 | The machine shall be quiet. | — |\n\n| Defined by |\n|:---|\n| Elsewhere::Quiet |\n";
    assert!(content.contains(quiet), "{content}");
    // Without a formal part, a box is its upper half alone.
    assert!(content.contains("| R-4 | The machine shall be plain. | — |\n\n## Traceability"), "{content}");
}

#[test]
fn writes_a_constraint_as_the_notation_does_with_the_brackets_it_has() {
    let workspace = build(&[(
        "spec.sysml",
        "package P {
            private import StandardViewDefinitions::*;
            requirement <'E-1'> e {
                require constraint { (1 + 2)*3 > -x and not y }
                require constraint { 'max. width' <= 4[mm] | false }
                require constraint { z.f(1, b = 2) == \"a`b\" }
                require constraint named { if x ? 1 else 2 }
                require constraint { xs->select { in v; v > 0 } }
            }
            view table : GridView { expose P::*; }
        }",
    )]);
    let content = &render_views(&workspace, &LIGHT, ".").unwrap().rendered[0].result.content;
    let cell = [
        "`(1 + 2) * 3 > -x and not y`",
        // A table would end the cell at a bare `|`.
        "`'max. width' <= 4 [mm] \\| false`",
        // A code span holding a backtick is fenced with two.
        "``z.f(1, b = 2) == \"a`b\"``",
        "`named { if x ? 1 else 2 }`",
        "`xs->select { v > 0 }`",
    ]
    .join("<br>");
    assert!(content.contains(&format!("| Require constraints |\n|:---|\n| {cell} |\n")), "{content}");
}
