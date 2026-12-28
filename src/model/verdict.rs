//! Whether what satisfies a requirement meets it: its constraints, with the values the
//! `satisfy` gives its attributes, `satisfy waterCapacity { attribute :>> capacity =
//! tank.volume; }`.
//!
//! A `satisfy` asserts that the requirement holds (§7.21.4), and a requirement holds when
//! its `require` constraints do, if its `assume` constraints do (`RequirementCheck` in the
//! library's `Requirements`). What the model gives no value for is not known, never met.
use crate::diagrams::requirements::chain_target;
use crate::model::evaluate::{Evaluator, Known};
use crate::model::expression::expression_text;
use crate::model::views::is_requirement;
use crate::parser::ast::{Ast, NodeId, Prop, Type};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Met,
    NotMet,
    Unknown,
}

/// What one `satisfy` comes to for a requirement, and the figures that say so: `1.9 L ≥
/// 1.5 L`, or why it is not known, `no value for capacity`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub outcome: Outcome,
    pub figures: String,
}

/// For each `satisfy` and each requirement it satisfies, the one it names and those
/// nested in that, whether it is met. A requirement with no constraint has no verdict.
pub fn verdicts(ast: &Ast, roots: &[NodeId]) -> HashMap<(NodeId, NodeId), Verdict> {
    let mut evaluator = Evaluator::new(ast, roots);
    let mut found = HashMap::new();
    for satisfy in roots.iter().flat_map(|root| ast.with_all_contents(*root)) {
        if ast[satisfy].ty != Type::SatisfyUsage || ast.flag(satisfy, Prop::Negated) {
            continue;
        }
        let Some(requirement) = ast.child(satisfy, Prop::Requirement).and_then(|end| chain_target(ast, end)) else {
            continue;
        };
        let around = ast[satisfy].parent.map(|owner| evaluator.layers(owner)).unwrap_or_default();
        check(ast, &mut evaluator, satisfy, requirement, vec![satisfy], &around, &mut found);
    }
    found
}

/// Checks `requirement` as `bodies` redefine it, in the `satisfy` or in a requirement
/// nested there, then those nested in it.
fn check(
    ast: &Ast,
    evaluator: &mut Evaluator,
    satisfy: NodeId,
    requirement: NodeId,
    bodies: Vec<NodeId>,
    around: &[NodeId],
    found: &mut HashMap<(NodeId, NodeId), Verdict>,
) {
    if !is_requirement(ast, requirement) || found.contains_key(&(satisfy, requirement)) {
        return;
    }
    let mut own = bodies.clone();
    own.extend(evaluator.layers(requirement));
    let scene: Vec<NodeId> = own.iter().chain(around).copied().collect();
    evaluator.scene = scene.clone();
    if let Some(verdict) = verdict(ast, evaluator, &own) {
        found.insert((satisfy, requirement), verdict);
    }
    evaluator.scene.clear();
    for nested in ast.children(requirement, Prop::Members).filter(|member| is_requirement(ast, *member)) {
        let first = evaluator.first_declared(nested);
        let members = bodies.iter().flat_map(|body| ast.children(*body, Prop::Members));
        let inner = members.filter(|m| is_requirement(ast, *m) && evaluator.first_declared(*m) == first).collect();
        check(ast, evaluator, satisfy, nested, inner, &scene, found);
    }
}

fn verdict(ast: &Ast, evaluator: &mut Evaluator, layers: &[NodeId]) -> Option<Verdict> {
    let assumed = constraints(ast, evaluator, layers, "assume");
    let required = constraints(ast, evaluator, layers, "require");
    if required.is_empty() {
        return None;
    }
    evaluator.unknown.clear();
    let holds = all_hold(ast, evaluator, &required);
    let reasons = std::mem::take(&mut evaluator.unknown);
    let assumption = all_hold(ast, evaluator, &assumed);
    let first = |reasons: Vec<String>| reasons.into_iter().next().unwrap_or("cannot be computed".to_string());
    let expressions: Vec<NodeId> =
        required.iter().filter_map(|constraint| ast.child(*constraint, Prop::Result)).collect();
    let (outcome, figures) = match (assumption, holds) {
        (_, Some(true)) => (Outcome::Met, joined(expressions.iter().map(|e| figures(ast, evaluator, *e, true)))),
        (Some(false), _) => (Outcome::Met, "as what it assumes does not hold".to_string()),
        (Some(true), Some(false)) => {
            let failing = expressions.iter().filter(|e| evaluator.evaluate(**e) == Some(Known::Truth(Some(false))));
            let failing: Vec<NodeId> = failing.copied().collect();
            (Outcome::NotMet, joined(failing.iter().map(|e| figures(ast, evaluator, *e, false))))
        }
        (None, Some(false)) => (Outcome::Unknown, first(std::mem::take(&mut evaluator.unknown))),
        (_, None) => (Outcome::Unknown, first(reasons)),
    };
    Some(Verdict { outcome, figures })
}

fn joined(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join(" and ")
}

/// The `assume` or `require` constraints of a requirement, but for those that one of a
/// more specific layer redefines.
fn constraints(ast: &Ast, evaluator: &mut Evaluator, layers: &[NodeId], kind: &str) -> Vec<NodeId> {
    let members = layers.iter().flat_map(|layer| ast.children(*layer, Prop::Members));
    let mut redefined = HashSet::new();
    members
        .filter(|member| ast[*member].ty == Type::OtherUsage && ast.text(*member, Prop::Kind) == Some(kind))
        .filter(|member| redefined.insert(evaluator.first_declared(*member)))
        .collect()
}

/// Whether all of some constraints hold: one that does not settles it, and else one that
/// is not known, such as one named rather than written out, `require massLimit;`.
fn all_hold(ast: &Ast, evaluator: &mut Evaluator, constraints: &[NodeId]) -> Option<bool> {
    let mut all = Some(true);
    for constraint in constraints {
        let known = ast.child(*constraint, Prop::Result).and_then(|result| evaluator.evaluate(result));
        match known {
            Some(Known::Truth(Some(false))) => return Some(false),
            Some(Known::Truth(Some(true))) => {}
            _ => all = None,
        }
    }
    all
}

/// A constraint with its values in place of its names, `1.9 L ≥ 1.5 L`; for one that does
/// not hold, what is the case instead, `1.2 L < 1.5 L`.
fn figures(ast: &Ast, evaluator: &mut Evaluator, expression: NodeId, holds: bool) -> String {
    let operator = ast.text(expression, Prop::Operator).unwrap_or("");
    let sides = (ast.child(expression, Prop::Left), ast.child(expression, Prop::Right));
    let (Type::OperatorExpression, (Some(left), Some(right))) = (ast[expression].ty, sides) else {
        let written = expression_text(ast, expression);
        return if holds { written } else { format!("{written} does not hold") };
    };
    // Of `a and b` that fails, and `a or b` that holds, the sides that make it so.
    if ["and", "&", "or", "|"].contains(&operator) {
        let telling =
            [left, right].into_iter().filter(|side| evaluator.evaluate(*side) == Some(Known::Truth(Some(holds))));
        let telling: Vec<NodeId> = telling.collect();
        return joined(telling.into_iter().map(|side| figures(ast, evaluator, side, holds)));
    }
    let sign = match (operator, holds) {
        ("<=", true) | (">", false) => "≤",
        (">=", true) | ("<", false) => "≥",
        ("<", true) | (">=", false) => "<",
        (">", true) | ("<=", false) => ">",
        ("==", true) | ("!=", false) => "=",
        ("!=", true) | ("==", false) => "≠",
        _ => {
            let written = expression_text(ast, expression);
            return if holds { written } else { format!("{written} does not hold") };
        }
    };
    let units = [left, right].map(|side| evaluator.written_unit(side));
    let shown = |evaluator: &mut Evaluator, side: NodeId, unit: Option<&(String, f64)>| match evaluator.evaluate(side) {
        Some(Known::Quantity { size: Some(size), .. }) => match unit {
            Some((unit, factor)) => format!("{} {unit}", figure(size / factor)),
            None => figure(size),
        },
        _ => expression_text(ast, side),
    };
    // A side computed from others, as a power is, is shown in the unit of the other.
    let left = shown(evaluator, left, units[0].as_ref().or(units[1].as_ref()));
    let right = shown(evaluator, right, units[1].as_ref().or(units[0].as_ref()));
    format!("{left} {sign} {right}")
}

/// A number to six figures, without the zeros at its end: `1.9`, `0.0025`, `2400000000`.
fn figure(value: f64) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    let decimals = (5 - value.abs().log10().floor() as i32).clamp(0, 12) as usize;
    let text = format!("{value:.decimals$}");
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text }
}
