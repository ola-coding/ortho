//! Values with units: what ortho computes with the standard library's units, and the
//! units of the wrong kind it warns of.
mod common;

use common::parse_ok;
use ortho::model::evaluate::{EVERYDAY_UNITS, Evaluator, Known, unit_as_typed};
use ortho::model::units::{QUANTITIES, QUANTITY_VALUE_TYPES, UNITS};
use ortho::parser::ast::{NodeId, Prop};
use ortho::parser::workspace::{Severity, Workspace};

fn unit(name: &str) -> &'static ortho::model::units::Unit {
    UNITS.iter().find(|unit| unit.names.contains(&name)).unwrap_or_else(|| panic!("no unit {name}"))
}

#[test]
fn sizes_each_unit_of_the_library_in_the_coherent_si_unit_of_its_dimension() {
    for (name, factor) in [
        ("kg", 1.0),
        ("g", 1e-3),
        ("kW", 1e3),
        ("L", 1e-3),
        ("mm", 1e-3),
        ("h", 3600.0),
        ("W⋅h", 3600.0),
        ("°F", 5.0 / 9.0),
        // OMG's library makes a tonne a gram.
        ("tonne", 1e3),
    ] {
        let size = unit(name).factor;
        assert!((size - factor).abs() <= 1e-12 * factor, "{name}: {size}");
    }
    assert_eq!(unit("W").dimension, [2, 1, -3, 0, 0, 0, 0]);
    assert_eq!(unit("watt").dimension, unit("J/s").dimension);
    let volume = QUANTITY_VALUE_TYPES.iter().find(|t| t.name == "VolumeValue").unwrap();
    assert_eq!(volume.dimension, unit("L").dimension);
    assert!(QUANTITIES.iter().any(|q| q.name == "mass" && q.value_type == "MassValue"));
}

fn named(workspace: &Workspace, name: &str) -> NodeId {
    let document = &workspace.documents[0];
    let all = workspace.ast.with_all_contents(document.root);
    all.into_iter().find(|n| workspace.ast.text(*n, Prop::Name) == Some(name)).unwrap()
}

#[test]
fn computes_a_value_in_coherent_si_units_and_compares_values_of_one_dimension() {
    let workspace = parse_ok(
        "package Tanks {
            private import ScalarValues::*;
            private import ISQ::*;
            private import SI::*;
            part def Tank {
                attribute capacity : VolumeValue = 1.9 [L];
                attribute heater : PowerValue = 1.5 [kW];
                attribute enough : Boolean = capacity >= 1.5 [L] and capacity <= 2 [L];
                attribute same : Boolean = 1500 [mL] == 1.5 [L];
            }
        }",
    );
    let roots = [workspace.documents[0].root];
    let mut evaluator = Evaluator::new(&workspace.ast, &roots);
    let mut value = |name: &str| evaluator.evaluate(workspace.ast.child(named(&workspace, name), Prop::Value).unwrap());
    assert_eq!(value("heater"), Some(Known::Quantity { dimension: [2, 1, -3, 0, 0, 0, 0], size: Some(1500.0) }));
    assert_eq!(value("enough"), Some(Known::Truth(Some(true))));
    assert_eq!(value("same"), Some(Known::Truth(Some(true))));
}

fn warnings_of(text: &str) -> Vec<String> {
    parse_ok(text).reported(Severity::Warning)
}

#[test]
fn warns_of_a_value_of_another_dimension_than_its_type_and_of_sides_of_two_dimensions() {
    let warnings = warnings_of(
        "package Tanks {
            private import ISQ::*;
            private import SI::*;
            attribute def Capacity :> VolumeValue;
            requirement def PowerLimit {
                attribute limit : PowerValue;
            }
            requirement <'R-1'> 'Power' : PowerLimit {
                attribute :>> limit = 1.5 [kg];
            }
            requirement <'R-2'> 'Water' {
                attribute capacity : VolumeValue;
                require constraint { capacity >= 250 [g] }
            }
            part def Tank {
                attribute capacity : Capacity = 1.9;
                attribute weight :> mass = 2 [m];
                attribute heater : PowerValue = 1 [kW] + 300 [J];
                attribute fine : PowerValue = 1 [kW] + 300 [W];
                attribute temperature : CelsiusTemperatureValue = 92 ['°C'];
                attribute wall : LengthValue = 3 [SI::mm];
                attribute band : FrequencyValue = 2 [m / s];
                attribute copied : MassValue = fine;
            }
        }",
    );
    assert_eq!(
        warnings,
        [
            "model.sysml line 9: 'limit' is typed by PowerValue, but the unit of 1.5 [kg] is typed by MassUnit. Give it one typed by PowerUnit, such as W or kW.",
            "model.sysml line 13: capacity >= 250 [g] compares one of dimension L³ with one of dimension M. Give both sides units of one kind.",
            "model.sysml line 16: 'capacity' is typed by Capacity, but 1.9 has no unit. Give it one typed by VolumeUnit, such as mL, L or m^3.",
            "model.sysml line 17: 'weight' is typed by MassValue, but the unit of 2 [m] is typed by LengthUnit. Give it one typed by MassUnit, such as g or kg.",
            "model.sysml line 18: 1 [kW] + 300 [J] adds one of dimension L² M T⁻² to one of dimension L² M T⁻³. Give both sides units of one kind.",
            // Hertz, though baud is of the same dimension.
            "model.sysml line 22: 'band' is typed by FrequencyValue, but 2 [m / s] is of dimension L T⁻¹, not T⁻¹. Give it a unit typed by FrequencyUnit, such as Hz.",
            "model.sysml line 23: 'copied' is typed by MassValue, but fine is of dimension L² M T⁻³, not M. Give it a value of that dimension.",
        ]
    );
}

#[test]
fn suggests_only_units_that_a_value_of_their_type_accepts() {
    for (unit_type, units) in EVERYDAY_UNITS {
        let value_type =
            QUANTITY_VALUE_TYPES.iter().find(|t| t.unit == *unit_type).unwrap_or_else(|| panic!("{unit_type}"));
        for unit in *units {
            let workspace = parse_ok(&format!(
                "package P {{ private import ISQ::*; private import SI::*; attribute it : {} = 1 [{unit}]; }}",
                value_type.name
            ));
            assert_eq!(workspace.reported(Severity::Warning), Vec::<String>::new(), "{unit}");
            let roots = [workspace.documents[0].root];
            let value = workspace.ast.child(named(&workspace, "it"), Prop::Value).unwrap();
            // A unit ortho did not know would draw no warning either.
            let known = Evaluator::new(&workspace.ast, &roots).evaluate(value);
            assert!(
                matches!(known, Some(Known::Quantity { dimension, size: Some(_) }) if dimension == value_type.dimension),
                "{unit}: {known:?}"
            );
        }
    }
}

/// What is wrong with a tank with a capacity of `value`, in a package with `imports`: an
/// error for a unit that nothing names, or else a warning.
fn tank(imports: &str, value: &str) -> Vec<String> {
    let text = format!(
        "package Tanks {{ private import ISQ::*; {imports} part def Tank {{ attribute capacity : VolumeValue = {value}; }} }}"
    );
    let workspace = Workspace::build(vec![("model.sysml".to_string(), text)]).unwrap();
    let found = [Severity::Error, Severity::Warning].map(|severity| workspace.reported(severity)).concat();
    found.iter().map(|problem| problem.replace("model.sysml line 1: ", "")).collect()
}

#[test]
fn reports_a_unit_that_nothing_names() {
    let si = "private import SI::*;";
    assert_eq!(tank(si, "1.9 [l]"), ["There is no unit l. Did you mean L?"]);
    assert_eq!(
        tank(si, "1.9 [cup]"),
        ["There is no unit cup in the model or in the library. Declare it, or use one of SI's."]
    );
    // As people type a unit, and one the library has no prefix for.
    assert_eq!(tank(si, "5 [Nm]"), ["There is no unit Nm. Did you mean N*m?"]);
    assert_eq!(tank(si, "5 [m3]"), ["There is no unit m3. Did you mean m^3?"]);
    assert_eq!(
        tank(si, "5 [kHz]"),
        ["The library has no unit kHz. Declare it: attribute <kHz> kilohertz : FrequencyUnit = kilo*Hz;"]
    );
    let unimported = "No import makes the unit L visible here. Import its package: private import SI::*;";
    assert_eq!(tank("", "1.9 [L]"), [unimported]);
    // A name the model declares is the model's.
    assert_eq!(tank(&format!("{si} attribute kg : VolumeUnit;"), "1.9 [kg]"), Vec::<String>::new());
}

#[test]
fn finds_a_unit_of_either_system_and_through_a_package_that_passes_it_on() {
    let wrong = |unit: &str| {
        format!(
            "'capacity' is typed by VolumeValue, but the unit of 1.9 [{unit}] is typed by MassUnit. Give it one typed by VolumeUnit, such as mL, L or m^3."
        )
    };
    for package in ["USCustomaryUnits", "USCU"] {
        assert_eq!(tank(&format!("private import {package}::*;"), "1.9 [lb]"), [wrong("lb")]);
        assert_eq!(tank(&format!("private import {package}::*;"), "0.5 [gal]"), Vec::<String>::new());
    }
    let passed_on = "package Common { public import SI::*; } private import Common::*;";
    assert_eq!(tank(passed_on, "1.9 [kg]"), [wrong("kg")]);
    let kept = "package Common { private import SI::*; } private import Common::*;";
    assert_eq!(tank(kept, "1.9 [kg]").len(), 1);
    assert!(tank(kept, "1.9 [kg]")[0].starts_with("No import makes the unit kg visible"));
}

#[test]
fn reads_a_unit_the_model_declares_as_the_library_declares_its_own() {
    let workspace = parse_ok(
        "package Radio {
            private import ISQ::*;
            private import SI::*;
            private import MeasurementReferences::*;
            attribute <GHz> gigahertz : FrequencyUnit = giga*Hz;
            attribute <MHz> megahertz : FrequencyUnit {
                :>> unitConversion : ConversionByPrefix { :>> prefix = mega; :>> referenceUnit = Hz; }
            }
            attribute band : FrequencyValue = 2.4 [GHz];
            attribute same : ScalarValues::Boolean = 2.4 [GHz] == 2400 [MHz];
            attribute wrong : MassValue = 2.4 [GHz];
        }",
    );
    let roots = [workspace.documents[0].root];
    let mut evaluator = Evaluator::new(&workspace.ast, &roots);
    let mut value = |name: &str| evaluator.evaluate(workspace.ast.child(named(&workspace, name), Prop::Value).unwrap());
    assert_eq!(value("band"), Some(Known::Quantity { dimension: [0, 0, -1, 0, 0, 0, 0], size: Some(2.4e9) }));
    assert_eq!(value("same"), Some(Known::Truth(Some(true))));
    assert_eq!(
        workspace.reported(Severity::Warning),
        [
            "model.sysml line 11: 'wrong' is typed by MassValue, but 2.4 [GHz] is of dimension T⁻¹, not M. Give it a unit typed by MassUnit, such as g or kg."
        ]
    );
}

#[test]
fn types_each_unit_of_si_as_the_same_unit() {
    let si: Vec<_> = UNITS.iter().filter(|unit| unit.package == "SI").collect();
    let values: String =
        si.iter().enumerate().map(|(i, unit)| format!("attribute a{i} = 1 [{}];", unit_as_typed(unit))).collect();
    let workspace = parse_ok(&format!("package P {{ private import SI::*; {values} }}"));
    let roots = [workspace.documents[0].root];
    let mut evaluator = Evaluator::new(&workspace.ast, &roots);
    for (i, unit) in si.iter().enumerate() {
        let value = workspace.ast.child(named(&workspace, &format!("a{i}")), Prop::Value).unwrap();
        let typed = unit_as_typed(unit);
        let Some(Known::Quantity { dimension, size: Some(size) }) = evaluator.evaluate(value) else {
            panic!("{typed} is unknown");
        };
        assert_eq!(dimension, unit.dimension, "{typed}");
        assert!((size - unit.factor).abs() <= 1e-9 * unit.factor, "{typed}: {size}, not {}", unit.factor);
    }
}
