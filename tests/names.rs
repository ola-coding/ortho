//! Names that name nothing, which the standard makes an error wherever they are written
//! (KerML §8.2.3.5.1). OMG's pilot implementation was asked about each of these models,
//! and refuses the same ones.
mod common;

use common::errors_of;

const MODEL: &str = "
    private import ScalarValues::*;
    private import ISQ::*;
    private import SI::*;
    metadata def Safe { attribute level : Real; }
    attribute def Sig { attribute x : Real; }
    calc def Double { in v : Real; return : Real = v * 2; }
    requirement def R;
    requirement r : R;
    concern con;
    constraint def K;
    constraint k : K;
    rendering ren;
    action def Heat;
    action heat : Heat;
    state off;
    part def Engine { attribute power : Real; port p; }
    part engine : Engine;
    attribute n : Natural = 2;
";

/// What is reported of `body` in a package with `MODEL`, `%` in it standing for `name`.
fn errors_with(body: &str, name: &str) -> Vec<String> {
    let errors = errors_of(&format!("package P {{{MODEL}{}\n}}", body.replace('%', name)));
    errors.iter().map(|error| error.split_once(": ").unwrap().1.to_string()).collect()
}

/// For each `(body, right, wrong)`: no error with the right name, and one for the wrong.
fn assert_catches(places: &[(&str, &str, &str)]) {
    for (body, right, wrong) in places {
        assert_eq!(errors_with(body, right), Vec::<String>::new(), "{body} with {right}");
        let errors = errors_with(body, wrong);
        let name = format!("{}'", wrong.rsplit("::").next().unwrap());
        assert!(errors.len() == 1 && errors[0].contains(&name), "{body} with {wrong}: {errors:?}");
    }
}

#[test]
fn reports_an_unknown_name_in_every_place_a_declaration_has_one() {
    assert_catches(&[
        ("part x :> %;", "engine", "enginee"),
        ("part x :> engine, %;", "engine", "enginee"),
        ("attribute x :> engine.%;", "power", "powr"),
        ("part x ::> %;", "engine", "enginee"),
        ("part def E :> Engine { attribute :>> %; }", "power", "powr"),
        ("part e : Engine { attribute :>> % = 2.0; }", "power", "powr"),
        ("attribute x : %;", "Real", "Reall"),
        ("item x : Engine, %;", "Engine", "Enginee"),
        ("ref x : %;", "Engine", "Enginee"),
        ("view def V; view v : %;", "V", "Vv"),
        ("action def H :> %;", "Heat", "Heatt"),
        ("requirement def Q :> %;", "R", "RR"),
        ("bind engine.% = engine.p;", "p", "q"),
        ("connection { end ::> engine; end ::> %; }", "engine", "enginee"),
        ("dependency from engine to %;", "heat", "heatt"),
        ("alias A for %;", "engine", "enginee"),
        ("comment about % /* x */", "engine", "enginee"),
        ("private import %::*;", "Engine", "Nope"),
        ("private import Engine::%;", "power", "powr"),
        ("view v { expose %; }", "engine", "enginee"),
        ("#% part x;", "Safe", "Saf"),
        ("part x { @%; }", "Safe", "Saf"),
        ("part x { @Safe { % = 2.0; } }", "level", "levl"),
        ("metadata m : Safe about %;", "engine", "enginee"),
    ]);
}

#[test]
fn reports_an_unknown_name_where_a_usage_refers_to_another() {
    assert_catches(&[
        ("part def P { perform %; }", "heat", "heatt"),
        ("part def P { exhibit %; }", "off", "offf"),
        ("part def P { action a; event %; }", "a", "aa"),
        ("part def P { assert %; }", "k", "kk"),
        ("requirement q { require %; }", "k", "kk"),
        ("requirement q { assume %; }", "k", "kk"),
        ("requirement q { frame %; }", "con", "conn"),
        ("view v { render %; }", "ren", "renn"),
        ("variation part def V { variant %; }", "engine", "enginee"),
        ("state s { do %; }", "heat", "heatt"),
        ("state s { entry %; }", "heat", "heatt"),
        ("state def M { state a; state b; transition first a do % then b; }", "heat", "heatt"),
        ("state def M { state a; state b; transition first a then %; }", "b", "bb"),
        ("state def M { entry; then %; state a; }", "a", "aa"),
        ("action def M { action a; then %; }", "done", "donee"),
        ("action def M { action a; action b; first a then %; }", "b", "bb"),
        ("action def M { action t accept %; }", "Sig", "Sigg"),
        ("package Q { attribute def S; } action def M { action t accept %; }", "Q::S", "Q::SS"),
        ("action def M { action t accept s : %; }", "Sig", "Sigg"),
        // The state's own `do` action takes the place of the library's.
        ("state s { do action warm; } perform s.%;", "warm", "doAction"),
        ("state s { do action warm; } perform s.%;", "exitAction", "doAction"),
    ]);
}

#[test]
fn reports_an_unknown_name_in_an_expression() {
    assert_catches(&[
        ("attribute a = % + 1.0;", "engine.power", "powr"),
        ("attribute a : Real = % + 1.0;", "engine.power", "powr"),
        ("attribute a : VolumeValue = %;", "n", "nn"),
        ("attribute a :> ISQ::mass = % * 2;", "n", "nn"),
        ("attribute a : Real = engine.% + 1.0;", "power", "powr"),
        ("constraint c { engine.% > 1.0 }", "power", "powr"),
        ("constraint c { engine istype % }", "Engine", "Enginee"),
        // A feature is a type too (KerML §8.2.5.8.1).
        ("constraint c { engine istype % }", "Engine::power", "Engine::powr"),
        ("view v { filter (istype %); }", "Engine::power", "Engine::powr"),
        ("ref c = new %();", "engine", "enginee"),
        ("attribute a : Real = %(2.0);", "Double", "Doubl"),
        ("attribute a : Real = Double(% = 2.0);", "v", "vv"),
        ("attribute a = new %();", "Sig", "Sigg"),
        ("attribute xs : Real [*]; attribute a = xs->%();", "SequenceFunctions::size", "size"),
        ("attribute a = (1, 2)->ControlFunctions::collect { in x : Integer; % + 1 };", "x", "xx"),
        ("part x [%];", "n", "nn"),
        ("view v { filter @%; }", "Safe", "Saf"),
        ("view v { filter @%; }", "SysML::PartUsage", "SysML::PartUsge"),
        ("state def M { attribute t : Real; state a; state b; transition first a if % > 1.0 then b; }", "t", "tt"),
        ("state def M { state a; state b; transition first a accept s : Sig if s.% > 1.0 then b; }", "x", "y"),
        ("action def M { attribute q : Real; action t assign % := 2.0; }", "q", "qq"),
        ("action def M { attribute xs : Real [*]; attribute y : Real; for i in xs { assign y := %; } }", "i", "j"),
        ("action def M { attribute go : Boolean; while % { action z; } }", "go", "goo"),
    ]);
}

/// A usage of every kind, and a definition that specializes another, has the features of
/// what it is typed by or specializes, and no others.
#[test]
fn knows_what_every_kind_of_element_inherits() {
    for kind in [
        "part",
        "item",
        "attribute",
        "port",
        "action",
        "state",
        "calc",
        "constraint",
        "requirement",
        "concern",
        "case",
        "analysis",
        "verification",
        "use case",
        "view",
        "viewpoint",
        "rendering",
        "occurrence",
    ] {
        let declared = format!("{kind} def D {{ attribute a : Real; }} ");
        for body in [
            format!("{declared} {kind} def E :> D {{ attribute :>> %; }}"),
            format!("{declared} {kind} d : D {{ attribute :>> % = 1.0; }}"),
            format!("{declared} {kind} d : D {{ attribute q = %; }}"),
            format!("{declared} {kind} d : D; {kind} e :> d {{ attribute :>> % = 1.0; }}"),
            format!("{declared} {kind} d : D; attribute q = d.%;"),
        ] {
            assert_catches(&[(&body, "a", "aa")]);
        }
    }
}

#[test]
fn knows_what_an_element_has_without_saying_so() {
    for body in [
        // A definition inherits nested definitions and aliases, not features alone.
        "part def A { part def In; alias Out for In; } part def B :> A { part i : In; part o : Out; }",
        // A parameter redefines the one in its place, and an objective the objective.
        "calc def Half :> Double { in w; return : Real = w / 2; }",
        "case def C { subject s : Engine; } case c : C { subject t; attribute a = t.power; }",
        // What redefines a feature, or refers to one, has its name in its own body too.
        "part def E :> Engine { attribute :>> power : Real { assert constraint { power < 9.0 } } }",
        "action fly { action up; } part def Q { perform fly { action again :> fly.up; } }",
        // An attribute that says no type has that of its value.
        "attribute s : Sig; attribute a = s; attribute b = a.x;",
        // What the library gives: to a quantity, a feature, and with one of its keywords.
        "attribute v : VolumeValue = 2 [L]; attribute b : Real = v.num;",
        "part def Q { attribute q { attribute same = that; } }",
        "private import RequirementDerivation::*; requirement a; requirement b;
         #derivation connection d { end #original ::> a; end #derive ::> b; } ref o = d.originalRequirement;",
        // A frame in brackets is the library's, of a transformation ortho knows nothing of.
        "private import MeasurementReferences::*; private import SpatialItems::*;
         part strut :> SpatialItem { attribute :>> coordinateFrame {
             :>> transformation : TranslationRotationSequence { :>> elements = (new Translation((0, 1, 0)[source])); }
         } }",
    ] {
        assert_eq!(errors_with(body, ""), Vec::<String>::new(), "{body}");
    }
}

#[test]
fn leaves_a_name_that_may_come_from_what_names_nothing_to_that_error() {
    let unknown = |kind: &str, name: &str| format!("Could not resolve reference to {kind} named '{name}'.");
    assert_eq!(errors_with("part def E :> Enginee { attribute :>> powr; }", ""), [unknown("Definition", "Enginee")]);
    assert_eq!(errors_with("package Q { private import Nope::*; part x : Pump; }", ""), [unknown("Member", "Nope")]);
    // Two in one place are two, and neither may come from the other.
    let errors = errors_with("view v { expose aa; expose bb; }", "");
    assert_eq!(errors.len(), 2, "{errors:?}");
}

#[test]
fn says_what_to_import_where_the_library_has_the_name() {
    let hint = |name: &str, package: &str| {
        format!(
            "Could not resolve reference to Definition named '{name}'. The standard library has it: private import {package}::*;"
        )
    };
    let error = |body: &str| errors_of(&format!("package P {{ {body} }}"))[0].split_once(": ").unwrap().1.to_string();
    assert_eq!(error("view v : GeneralView;"), hint("GeneralView", "StandardViewDefinitions"));
    assert_eq!(error("attribute a : Real;"), hint("Real", "ScalarValues"));
    assert_eq!(error("attribute a : TorqueValue;"), hint("TorqueValue", "ISQ"));
    assert_eq!(error("part a { @Rationale; }"), hint("Rationale", "ModelingMetadata"));
    // Nothing to import for a name the library does not have, or has in its package.
    assert_eq!(error("part a : Pump;"), "Could not resolve reference to Definition named 'Pump'.");
    assert_eq!(
        errors_with("view v { filter @SysML::PartUsge; }", ""),
        ["Could not resolve reference to Member named 'PartUsge'. Did you mean 'PartUsage'?"]
    );
}
