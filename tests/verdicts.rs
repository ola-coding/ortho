//! Whether the model's numbers meet each requirement: what the table says of a `satisfy`
//! that gives values, and the warning when they do not.
mod common;

use common::parse_ok;
use ortho::parser::workspace::{Severity, Workspace};
use ortho::pipeline::render_views;
use ortho::render::theme::LIGHT;

/// Each requirement a case of its own, most of which a careless check would get wrong.
const CASES: &str = r#"package Hard {
    private import ISQ::*;
    private import SI::*;
    private import StandardViewDefinitions::*;

    requirement def AtLeast { attribute actual : VolumeValue; attribute limit : VolumeValue; require constraint { actual >= limit } }
    requirement def Strict :> AtLeast { attribute :>> limit default = 3 [L]; }
    package Reqs {
        private import Hard::*;
        requirement <'01'> redefinedInUsage : AtLeast { attribute :>> limit = 1.5 [L]; }
        requirement <'02'> computed : AtLeast { attribute :>> limit = 1.5 [L]; }
        requirement <'03'> defaultLimit : Strict;
        requirement <'04'> overriddenDefault : Strict { attribute :>> limit = 1 [L]; }
        requirement <'05'> ownerRedefines : AtLeast { attribute :>> limit = 1.5 [L]; }
        requirement <'06'> outer { attribute n : LengthValue; require constraint { n <= 5 [m] }
            requirement <'06.1'> inner : AtLeast { attribute :>> limit = 1.5 [L]; } }
        requirement <'07'> assumedUnknown : AtLeast { attribute t : DurationValue; assume constraint { t == 5 [s] } attribute :>> limit = 9 [L]; }
        requirement <'08'> assumedFalse : AtLeast { attribute t : DurationValue = 4 [s]; assume constraint { t == 5 [s] } attribute :>> limit = 9 [L]; }
        requirement <'09'> assumedTrue : AtLeast { attribute t : DurationValue = 5000 [mm] / 1 [m/s]; assume constraint { t == 5 [s] } attribute :>> limit = 9 [L]; }
        requirement <'10'> initial : AtLeast { attribute :>> limit = 1 [L]; }
        requirement <'11'> several : AtLeast { attribute :>> limit = 1 [L]; }
        requirement <'12'> celsius { attribute temp : CelsiusTemperatureValue; require constraint { temp >= 300 [K] } }
        requirement <'13'> itself : AtLeast { attribute :>> limit = 1 [L]; }
        requirement <'14'> subject_ { subject m : Machine; attribute c : VolumeValue = m.tank.volume; require constraint { c >= 1 [L] } }
        requirement <'15'> wrongKind : AtLeast { attribute :>> limit = 1 [L]; }
        requirement <'16'> equal { attribute a : MassValue; require constraint { a == 0.3 [kg] } }
        requirement <'17'> range { attribute a : MassValue; require constraint { a >= 7 [g] and a <= 16 [g] } }
        requirement <'18'> either { attribute a : MassValue; require constraint { a >= 7 [g] or a <= 1 [g] } }
        requirement <'19'> nestedPart : AtLeast { attribute :>> limit = 1.5 [L]; }
        requirement <'20'> plain;
    }
    part def Tank { attribute area : AreaValue = 0.01 [m^2]; attribute height : LengthValue = 100 [mm]; attribute volume : VolumeValue = area * height; attribute start : VolumeValue := 5 [L]; }
    part def Pod { part tank : Tank; }
    part def Machine {
        part tank : Tank { attribute :>> height = 160 [mm]; }
        part small : Tank;
        part tanks : Tank[4];
        part pod : Pod { part :>> tank { attribute :>> height = 170 [mm]; } }
        part pod2 : Pod;
        satisfy Reqs::redefinedInUsage { attribute :>> actual = tank.volume; }
        satisfy Reqs::computed { attribute :>> actual = small.volume; }
        satisfy Reqs::defaultLimit { attribute :>> actual = tank.volume + small.volume; }
        satisfy Reqs::overriddenDefault { attribute :>> actual = tank.volume; }
        satisfy Reqs::outer { attribute :>> n = 4 [m]; requirement :>> inner { attribute :>> actual = small.volume; } }
        satisfy Reqs::assumedUnknown { attribute :>> actual = 1 [L]; }
        satisfy Reqs::assumedFalse { attribute :>> actual = 1 [L]; }
        satisfy Reqs::assumedTrue { attribute :>> actual = 1 [L]; }
        satisfy Reqs::initial { attribute :>> actual = tank.start; }
        satisfy Reqs::several { attribute :>> actual = tanks.volume; }
        satisfy Reqs::celsius { attribute :>> temp = 92 ['°C']; }
        satisfy Reqs::itself { attribute :>> actual = actual; }
        satisfy Reqs::subject_;
        satisfy Reqs::wrongKind { attribute :>> actual = 5 [kg]; }
        satisfy Reqs::equal { attribute :>> a = 100 [g] + 200 [g]; }
        satisfy Reqs::range { attribute :>> a = 17 [g]; }
        satisfy Reqs::either { attribute :>> a = 5 [g]; }
        satisfy Reqs::nestedPart { attribute :>> actual = pod.tank.volume; }
        satisfy Reqs::plain;
    }
    part def Box { attribute v : VolumeValue = 2 [L]; satisfy Reqs::ownerRedefines { attribute :>> actual = v; } }
    part small : Tank { attribute :>> height = 50 [mm]; satisfy Reqs::ownerRedefines { attribute :>> actual = volume; } }
    view table : GridView { expose Reqs; }
}"#;

/// The ID and the *Satisfied by* cell of each row of the table, without links.
fn satisfied_by(workspace: &Workspace) -> Vec<(String, String)> {
    let content = render_views(workspace, &LIGHT, ".").unwrap().rendered.remove(0).result.content;
    let table = content.split("## Traceability").nth(1).unwrap();
    let plain = |cell: &str| {
        let mut text = String::new();
        let mut rest = cell.trim().trim_start_matches("&emsp;");
        while let Some(at) = rest.find("](") {
            text.push_str(&rest[..at]);
            rest = rest[at..].split_once(')').map_or("", |(_, after)| after);
        }
        (text + rest).replace("\\", "").replace('[', "")
    };
    let rows = table.lines().filter(|line| line.starts_with("| [")).map(|line| {
        let cells: Vec<&str> = line.trim_matches('|').split(" | ").collect();
        (plain(cells[0]), plain(cells[2]))
    });
    rows.collect()
}

#[test]
fn says_of_each_requirement_whether_the_values_its_satisfy_gives_meet_it() {
    let workspace = parse_ok(CASES);
    let expected = [
        // The part's own height, in a volume its definition computes.
        ("01", "Machine: met, 1.6 L ≥ 1.5 L"),
        ("02", "Machine: not met, 1 L < 1.5 L"),
        ("03", "Machine: not met, 2.6 L < 3 L"),
        ("04", "Machine: met, 1.6 L ≥ 1 L"),
        ("05", "Box: met, 2 L ≥ 1.5 L<br>small: not met, 0.5 L < 1.5 L"),
        ("06", "Machine: not met, as 06.1 is not"),
        ("06.1", "through 06: not met, 1 L < 1.5 L"),
        // A requirement is its `require` constraints, if its `assume` ones hold.
        ("07", "Machine: no value for t"),
        ("08", "Machine: met, as what it assumes does not hold"),
        ("09", "Machine: not met, 1 L < 9 L"),
        // What is not known is said, never taken as met.
        ("10", "Machine: no value for start"),
        ("11", "Machine: tanks is more than one part"),
        ("12", "Machine: °C and K start from different zeros"),
        ("13", "Machine: actual is given as itself"),
        ("14", "Machine: its value comes through the subject, which ortho does not follow"),
        ("15", "Machine: the value of actual is of another kind"),
        // 0.1 + 0.2 is 0.3 but for rounding.
        ("16", "Machine: met, 300 g = 0.3 kg"),
        ("17", "Machine: not met, 17 g > 16 g"),
        ("18", "Machine: not met, 5 g < 7 g and 5 g > 1 g"),
        ("19", "Machine: met, 1.7 L ≥ 1.5 L"),
        ("20", "Machine"),
    ];
    let expected: Vec<(String, String)> = expected.map(|(id, cell)| (id.to_string(), cell.to_string())).to_vec();
    assert_eq!(satisfied_by(&workspace), expected);
}

#[test]
fn warns_of_each_satisfy_the_models_numbers_contradict() {
    let warnings = parse_ok(CASES).reported(Severity::Warning);
    let not_met: Vec<&str> = warnings
        .iter()
        .filter_map(|warning| Some(warning.split_once("does not meet ")?.1.split_once(". ")?.0))
        .collect();
    assert_eq!(
        not_met,
        [
            "'computed': 1 L < 1.5 L",
            "'defaultLimit': 2.6 L < 3 L",
            // Once, for the requirement whose figures fail, not again for the one around it.
            "'inner': 1 L < 1.5 L",
            "'assumedTrue': 1 L < 9 L",
            "'range': 17 g > 16 g",
            "'either': 5 g < 7 g and 5 g > 1 g",
            "'ownerRedefines': 0.5 L < 1.5 L",
        ]
    );
}

#[test]
fn says_when_a_requirement_is_met_itself_but_one_nested_in_it_cannot_be_told() {
    let workspace = parse_ok(
        "package P {
            private import ISQ::*;
            private import SI::*;
            private import StandardViewDefinitions::*;
            requirement <'1'> quick {
                attribute t : DurationValue;
                require constraint { t <= 60 [s] }
                requirement <'1.1'> warm { attribute w : DurationValue; require constraint { w <= 30 [s] } }
            }
            part def Machine { satisfy quick { attribute :>> t = 0.9 [min]; } }
            view table : GridView { expose quick; }
        }",
    );
    let expected = [("1", "Machine: met itself, 0.9 min ≤ 60 s"), ("1.1", "through 1: no value for w")];
    assert_eq!(satisfied_by(&workspace), expected.map(|(id, cell)| (id.to_string(), cell.to_string())));
}
