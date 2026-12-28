//! What an expression comes to, with its units, as KerML evaluates one (§7.4.9):
//! `1.5 [kW]` is a power of 1500 W, and `capacity >= 1.5 [L]` compares two volumes.
//!
//! A unit is one of the standard library's, from `src/model/units.rs`, and only where
//! an import makes it visible, as `private import SI::*;` makes `L`. A name in an
//! expression is looked up as the views look names up (`Linker`), and a feature it
//! names comes to its value, or else to the dimension of its type: a quantity value
//! type of the library, such as `VolumeValue`, a definition that specializes one, or
//! the type of what it redefines or subsets, as `:>> limit` or `:> mass`. What cannot
//! be known comes to nothing, and is never a problem.
use crate::model::expression::{expression_text, name_as_written};
use crate::model::graph::effective_name;
use crate::model::units::{Dimension, PREFIXES, QUANTITIES, QUANTITY_VALUE_TYPES, QuantityValueType, UNITS, Unit};
use crate::parser::ast::{Ast, NodeId, Prop, Type};
use crate::parser::scope::{Linker, Written};
use crate::parser::validator::names_library_element;
use std::collections::{HashMap, HashSet};

const NONE: Dimension = [0; 7];

/// What is known of a value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Known {
    /// A quantity of a dimension, and its size in coherent SI units if that is known.
    Quantity { dimension: Dimension, size: Option<f64> },
    /// A truth, if it is known.
    Truth(Option<bool>),
}

/// A feature's quantity value type: the name written, and the library's type it is.
type Typed = (String, &'static QuantityValueType);

/// The units people measure common quantities in, by unit type, as a fix suggests them:
/// a water tank in litres before `m^3`, the coherent SI unit. Each is one of the
/// library's or made of them, written as in the brackets of a value.
pub const EVERYDAY_UNITS: &[(&str, &[&str])] = &[
    ("AccelerationUnit", &["m/s^2"]),
    ("AngularMeasureUnit", &["'°'", "rad"]),
    ("AreaUnit", &["m^2"]),
    ("CelsiusTemperatureUnit", &["'°C'"]),
    ("DurationUnit", &["s", "min", "h"]),
    ("ElectricPotentialDifferenceUnit", &["V"]),
    ("EnergyUnit", &["J", "kJ", "W*h"]),
    ("LengthUnit", &["mm", "m"]),
    ("MassDensityUnit", &["kg/m^3"]),
    ("MassUnit", &["g", "kg"]),
    ("MomentOfForceUnit", &["N*m"]),
    ("PowerUnit", &["W", "kW"]),
    ("SpeedUnit", &["m/s", "km/h"]),
    ("TorqueUnit", &["N*m"]),
    ("VolumeFlowRateUnit", &["L/min", "m^3/s"]),
    ("VolumeUnit", &["mL", "L", "m^3"]),
];

pub struct Evaluator<'a> {
    ast: &'a Ast,
    linker: Linker<'a>,
    features: HashMap<NodeId, Option<Known>>,
    types: HashMap<NodeId, Option<Typed>>,
    /// Features whose value is being evaluated, so one naming itself ends.
    evaluating: HashSet<NodeId>,
    /// Features and definitions whose type is being read, likewise.
    typing: HashSet<NodeId>,
    /// Expressions whose units do not agree, and what is wrong.
    pub wrong_units: HashMap<NodeId, String>,
    /// What an expression is evaluated for, when that is one part or one satisfied
    /// requirement: what declares its features, the most specific first, so that a
    /// redefinition counts before what it redefines. Empty for a definition as it stands.
    pub(super) scene: Vec<NodeId>,
    /// The values being read in a scene, so one naming itself ends.
    reading: Vec<NodeId>,
    /// Why a value in the scene is not known, the first reason first.
    pub(super) unknown: Vec<String>,
}

/// A feature in a scene: the scene its value is read in, the feature, and the value.
struct Placed {
    scene: Vec<NodeId>,
    feature: NodeId,
    value: Option<NodeId>,
}

/// Every expression in the model whose units do not agree: a feature's value of
/// another dimension than its type, and two sides of a comparison, a sum or a
/// difference of different dimensions.
pub fn wrong_units(ast: &Ast, roots: &[NodeId]) -> HashMap<NodeId, String> {
    let mut evaluator = Evaluator::new(ast, roots);
    for root in roots {
        for node in ast.with_all_contents(*root) {
            if is_expression(ast[node].ty) && ast[node].parent.is_none_or(|parent| !evaluates_through(ast[parent].ty)) {
                evaluator.evaluate(node);
            }
            if let Some(value) = ast.child(node, Prop::Value).filter(|value| is_expression(ast[*value].ty)) {
                evaluator.check_value(node, value);
            }
        }
    }
    evaluator.wrong_units
}

impl<'a> Evaluator<'a> {
    pub fn new(ast: &'a Ast, roots: &'a [NodeId]) -> Evaluator<'a> {
        Evaluator {
            ast,
            linker: Linker::new(ast, roots),
            features: HashMap::new(),
            types: HashMap::new(),
            evaluating: HashSet::new(),
            typing: HashSet::new(),
            wrong_units: HashMap::new(),
            scene: Vec::new(),
            reading: Vec::new(),
            unknown: Vec::new(),
        }
    }

    /// What `expression` comes to.
    pub fn evaluate(&mut self, expression: NodeId) -> Option<Known> {
        self.evaluate_as(expression, false)
    }

    /// `units`: whether names are units, as in the brackets of `1.5 [kW]`.
    fn evaluate_as(&mut self, node: NodeId, units: bool) -> Option<Known> {
        let ast = self.ast;
        let part = |prop: Prop| ast.child(node, prop);
        match ast[node].ty {
            Type::LiteralExpression => match ast.text(node, Prop::Value)? {
                "true" => Some(Known::Truth(Some(true))),
                "false" => Some(Known::Truth(Some(false))),
                number => number.parse().ok().map(|size| Known::Quantity { dimension: NONE, size: Some(size) }),
            },
            Type::SequenceExpression => match ast.children(node, Prop::Items).collect::<Vec<_>>()[..] {
                [item] => self.evaluate_as(item, units),
                _ => None,
            },
            Type::FeatureReferenceExpression | Type::FeatureChainExpression if !ast.flag(node, Prop::Invocation) => {
                let chain = chain_of(ast, node)?;
                if units {
                    return self.unit(node, &chain);
                }
                if !self.scene.is_empty() {
                    let placed = self.placed(node)?;
                    return self.value_of(placed);
                }
                let names: Vec<(bool, &str)> = chain.iter().map(|(dotted, name)| (*dotted, name.as_str())).collect();
                let feature = self.linker.names_in_chain(Written::In(owner_of(ast, node)), &names, None, false);
                self.feature(feature.last().copied().flatten()?)
            }
            Type::BracketExpression if !units => {
                let source = self.evaluate(part(Prop::Source)?);
                let unit = match ast.children(node, Prop::Index).collect::<Vec<_>>()[..] {
                    [unit] => self.evaluate_as(unit, true),
                    _ => None,
                };
                match (source?, unit?) {
                    (Known::Quantity { dimension: NONE, size }, Known::Quantity { dimension, size: factor }) => {
                        Some(Known::Quantity { dimension, size: size.zip(factor).map(|(size, factor)| size * factor) })
                    }
                    _ => None,
                }
            }
            Type::PrefixExpression => {
                let operand = self.evaluate_as(part(Prop::Operand)?, units)?;
                match (ast.text(node, Prop::Operator)?, operand) {
                    ("-", Known::Quantity { dimension, size }) => {
                        Some(Known::Quantity { dimension, size: size.map(|s| -s) })
                    }
                    ("+", quantity @ Known::Quantity { .. }) => Some(quantity),
                    ("not", Known::Truth(truth)) => Some(Known::Truth(truth.map(|t| !t))),
                    _ => None,
                }
            }
            Type::IfExpression => {
                let condition = self.evaluate(part(Prop::Condition)?);
                let then = self.evaluate_as(part(Prop::Then)?, units);
                let otherwise = self.evaluate_as(part(Prop::Else)?, units);
                match condition {
                    Some(Known::Truth(Some(true))) => then,
                    Some(Known::Truth(Some(false))) => otherwise,
                    _ => match (then?, otherwise?) {
                        (Known::Quantity { dimension, .. }, Known::Quantity { dimension: other, .. })
                            if dimension == other =>
                        {
                            Some(Known::Quantity { dimension, size: None })
                        }
                        (Known::Truth(_), Known::Truth(_)) => Some(Known::Truth(None)),
                        _ => None,
                    },
                }
            }
            Type::OperatorExpression => {
                let left = self.evaluate_as(part(Prop::Left)?, units);
                let right = self.evaluate_as(part(Prop::Right)?, units);
                if !units && self.zeros_differ(node) {
                    return Some(Known::Truth(None));
                }
                self.operate(node, ast.text(node, Prop::Operator)?, left?, right?)
            }
            _ => None,
        }
    }

    fn operate(&mut self, node: NodeId, operator: &str, left: Known, right: Known) -> Option<Known> {
        use Known::{Quantity, Truth};
        match (left, right) {
            (Quantity { dimension: a, size: x }, Quantity { dimension: b, size: y }) => {
                let both = |f: fn(f64, f64) -> f64| x.zip(y).map(|(x, y)| f(x, y));
                let compared = |f: fn(f64, f64) -> bool| x.zip(y).map(|(x, y)| f(x, y));
                if ["+", "-", "<", ">", "<=", ">=", "==", "!="].contains(&operator) && a != b {
                    self.wrong_units.insert(node, mismatch(self.ast, node, operator, a, b));
                    return None;
                }
                match operator {
                    "+" => Some(Quantity { dimension: a, size: both(|x, y| x + y) }),
                    "-" => Some(Quantity { dimension: a, size: both(|x, y| x - y) }),
                    "*" => Some(Quantity { dimension: std::array::from_fn(|i| a[i] + b[i]), size: both(|x, y| x * y) }),
                    "/" => Some(Quantity { dimension: std::array::from_fn(|i| a[i] - b[i]), size: both(|x, y| x / y) }),
                    "^" | "**" if b == NONE => match y {
                        Some(power) if power.fract() == 0.0 => {
                            Some(Quantity { dimension: a.map(|d| d * power as i32), size: x.map(|x| x.powf(power)) })
                        }
                        _ if a == NONE => Some(Quantity { dimension: NONE, size: both(f64::powf) }),
                        _ => None,
                    },
                    "<" => Some(Truth(compared(|x, y| x < y && !same(x, y)))),
                    ">" => Some(Truth(compared(|x, y| x > y && !same(x, y)))),
                    "<=" => Some(Truth(compared(|x, y| x < y || same(x, y)))),
                    ">=" => Some(Truth(compared(|x, y| x > y || same(x, y)))),
                    "==" => Some(Truth(compared(same))),
                    "!=" => Some(Truth(compared(|x, y| !same(x, y)))),
                    _ => None,
                }
            }
            (Truth(p), Truth(q)) => match operator {
                "and" | "&" => Some(Truth(match (p, q) {
                    (Some(false), _) | (_, Some(false)) => Some(false),
                    _ => p.zip(q).map(|_| true),
                })),
                "or" | "|" => Some(Truth(match (p, q) {
                    (Some(true), _) | (_, Some(true)) => Some(true),
                    _ => p.zip(q).map(|_| false),
                })),
                "implies" => Some(Truth(match (p, q) {
                    (Some(false), _) | (_, Some(true)) => Some(true),
                    _ => p.zip(q).map(|_| false),
                })),
                "xor" | "!=" => Some(Truth(p.zip(q).map(|(p, q)| p != q))),
                "==" => Some(Truth(p.zip(q).map(|(p, q)| p == q))),
                _ => None,
            },
            _ => None,
        }
    }

    /// A unit of the library, `kW` or `SI::kW`, where an import makes it visible: one
    /// `kW` of it, in the coherent SI unit of its dimension.
    fn unit(&mut self, node: NodeId, chain: &[(bool, String)]) -> Option<Known> {
        if chain.iter().any(|(dotted, _)| *dotted) {
            return None;
        }
        let owner = owner_of(self.ast, node);
        let names: Vec<(bool, &str)> = chain.iter().map(|(_, name)| (false, name.as_str())).collect();
        let qualified = names.iter().map(|(_, name)| *name).collect::<Vec<_>>().join("::");
        if let Some(unit) =
            self.linker.names_in_chain(Written::In(owner), &names, None, false).last().copied().flatten()
        {
            return self.declared_unit(unit);
        }
        if !names_library_element(self.ast, owner, &qualified) {
            if measures_a_number(self.ast, node) {
                self.wrong_units.insert(node, unknown_unit(&qualified));
            }
            return None;
        }
        let last = names.last()?.1;
        if let Some(prefix) = PREFIXES.iter().find(|prefix| prefix.name == last) {
            return Some(Known::Quantity { dimension: NONE, size: Some(prefix.factor) });
        }
        let unit = UNITS.iter().find(|unit| unit.names.contains(&last))?;
        Some(Known::Quantity { dimension: unit.dimension, size: Some(unit.factor) })
    }

    /// A unit the model declares, as the library declares its own: by its value,
    /// `attribute <kHz> kilohertz : FrequencyUnit = kilo*Hz;`, or by a `unitConversion`
    /// from another. Nothing, if that is of another dimension than its type.
    fn declared_unit(&mut self, unit: NodeId) -> Option<Known> {
        if !self.evaluating.insert(unit) {
            return None;
        }
        let ast = self.ast;
        let size = match ast.child(unit, Prop::Value) {
            Some(value) => self.evaluate_as(value, true),
            None => self.converted_unit(unit),
        };
        self.evaluating.remove(&unit);
        let unit_type = ast.text(unit, Prop::Type).and_then(|name| name.rsplit("::").next());
        let typed = QUANTITY_VALUE_TYPES.iter().find(|t| Some(t.unit) == unit_type).map(|t| t.dimension);
        size.filter(|size| matches!(size, Known::Quantity { dimension, .. } if typed.is_none_or(|t| t == *dimension)))
    }

    fn converted_unit(&mut self, unit: NodeId) -> Option<Known> {
        let conversion = redefinition(self.ast, unit, "unitConversion")?;
        let value = |name: &str| redefinition(self.ast, conversion, name).and_then(|a| self.ast.child(a, Prop::Value));
        let (reference, factor) = (value("referenceUnit")?, value("prefix").or(value("conversionFactor"))?);
        match (self.evaluate_as(reference, true)?, self.evaluate_as(factor, true)?) {
            (Known::Quantity { dimension, size }, Known::Quantity { dimension: NONE, size: factor }) => {
                Some(Known::Quantity { dimension, size: size.zip(factor).map(|(size, factor)| size * factor) })
            }
            _ => None,
        }
    }

    /// What a feature comes to: its value, or else a quantity of its type's dimension.
    fn feature(&mut self, feature: NodeId) -> Option<Known> {
        if let Some(known) = self.features.get(&feature) {
            return *known;
        }
        if !self.evaluating.insert(feature) {
            return None;
        }
        let typed = self.quantity_type(feature).map(|(_, value_type)| value_type.dimension);
        let value = self.ast.child(feature, Prop::Value).and_then(|value| self.evaluate(value));
        let known = match (typed, value) {
            // A value of another dimension than the type is the value's problem, not its users'.
            (Some(dimension), Some(Known::Quantity { dimension: other, size })) => {
                Some(Known::Quantity { dimension, size: size.filter(|_| other == dimension) })
            }
            (Some(dimension), _) => Some(Known::Quantity { dimension, size: None }),
            (None, value) => value,
        };
        self.evaluating.remove(&feature);
        self.features.insert(feature, known);
        known
    }

    /// The feature a reference or chain names, as the scene has it: each name's most
    /// specific redefinition, and after a dot the scene of the part before it.
    fn placed(&mut self, reference: NodeId) -> Option<Placed> {
        let ast = self.ast;
        let chain = chain_of(ast, reference)?;
        let names: Vec<(bool, &str)> = chain.iter().map(|(dotted, name)| (*dotted, name.as_str())).collect();
        let found = self.linker.names_in_chain(Written::In(owner_of(ast, reference)), &names, None, false);
        let mut scene = self.scene.clone();
        for (i, node) in found.iter().enumerate() {
            let node = (*node)?;
            // The subject is whatever satisfies the requirement, not its type as it stands.
            if ast[node].ty == Type::SubjectUsage {
                self.unknown.push("its value comes through the subject, which ortho does not follow".to_string());
                return None;
            }
            let same = self.redefinitions(&scene, node);
            let feature = same.first().copied().unwrap_or(node);
            if i + 1 == found.len() {
                let value =
                    same.iter().chain([&node]).find_map(|f| ast.child(*f, Prop::Value).map(|value| (*f, value)));
                // `:=` is only the value it starts with.
                let value = value.filter(|(f, _)| !ast.flag(*f, Prop::IsInitial)).map(|(_, value)| value);
                return Some(Placed { scene, feature, value });
            }
            if ast[feature].ty.is_feature() {
                // Several parts have as many values.
                let one = |many: NodeId| {
                    ast.text(many, Prop::Lower) == Some("1")
                        && ast.text(many, Prop::Upper).is_none_or(|upper| upper == "1")
                };
                if !ast.children(feature, Prop::Multiplicities).all(one) {
                    let name = effective_name(ast, feature).map(name_as_written).unwrap_or_default();
                    self.unknown.push(format!("{name} is more than one part"));
                    return None;
                }
                scene = self.layers(feature);
            }
        }
        None
    }

    fn value_of(&mut self, placed: Placed) -> Option<Known> {
        let name = effective_name(self.ast, placed.feature).unwrap_or("").to_string();
        let dimension = self.quantity_type(placed.feature).map(|(_, value_type)| value_type.dimension);
        let itself = placed.value.is_some_and(|value| self.reading.contains(&value));
        if itself {
            self.unknown.push(format!("{} is given as itself", name_as_written(&name)));
        }
        let Some(value) = placed.value.filter(|_| !itself) else {
            self.unknown.push(format!("no value for {}", name_as_written(&name)));
            return dimension.map(|dimension| Known::Quantity { dimension, size: None });
        };
        let outer = std::mem::replace(&mut self.scene, placed.scene);
        self.reading.push(value);
        let known = self.evaluate(value);
        self.reading.pop();
        self.scene = outer;
        match (dimension, known) {
            (Some(dimension), Some(Known::Quantity { dimension: other, .. })) if other != dimension => {
                self.unknown.push(format!("the value of {} is of another kind", name_as_written(&name)));
                None
            }
            (_, known) => known,
        }
    }

    /// What a scene has for `feature`: each declaration that redefines the same one, the
    /// most specific first.
    fn redefinitions(&mut self, scene: &[NodeId], feature: NodeId) -> Vec<NodeId> {
        let ast = self.ast;
        let first = self.first_declared(feature);
        let members: Vec<NodeId> = scene.iter().flat_map(|layer| ast.children(*layer, Prop::Members)).collect();
        members.into_iter().filter(|m| ast[*m].ty.is_feature() && self.first_declared(*m) == first).collect()
    }

    /// The feature that `feature` redefines, through every redefinition between.
    pub(super) fn first_declared(&mut self, feature: NodeId) -> NodeId {
        let mut seen = vec![feature];
        loop {
            let last = seen[seen.len() - 1];
            let Some(chain) = self.ast.texts(last, Prop::Redefines).next().map(split_chain) else {
                return last;
            };
            let names: Vec<(bool, &str)> = chain.iter().map(|(dotted, name)| (*dotted, name.as_str())).collect();
            let redefined = self.linker.names_in_chain(Written::On(last), &names, Some(last), false);
            match redefined.last().copied().flatten() {
                Some(redefined) if !seen.contains(&redefined) => seen.push(redefined),
                _ => return last,
            }
        }
    }

    /// What declares the features of an element, the most specific first: itself, what
    /// it redefines, and its types with what they specialize.
    pub(super) fn layers(&mut self, element: NodeId) -> Vec<NodeId> {
        let ast = self.ast;
        let mut layers = vec![element];
        let mut at = 0;
        while at < layers.len() {
            let layer = layers[at];
            at += 1;
            let mut general: Vec<Option<NodeId>> = Vec::new();
            for chain in ast.texts(layer, Prop::Redefines).map(split_chain).collect::<Vec<_>>() {
                let names: Vec<(bool, &str)> = chain.iter().map(|(dotted, name)| (*dotted, name.as_str())).collect();
                let redefined = self.linker.names_in_chain(Written::On(layer), &names, Some(layer), false);
                general.push(redefined.last().copied().flatten());
            }
            for prop in [Prop::Type, Prop::Types, Prop::Supertypes] {
                for name in ast.texts(layer, prop) {
                    let names: Vec<(bool, &str)> = name.split("::").map(|part| (false, part)).collect();
                    let exclude = (prop == Prop::Supertypes).then_some(layer);
                    let found = self.linker.names_in_chain(Written::On(layer), &names, exclude, true);
                    general.push(found.last().copied().flatten());
                }
            }
            for general in general.into_iter().flatten() {
                if !layers.contains(&general) {
                    layers.push(general);
                }
            }
        }
        layers
    }

    /// The unit a value is written in, followed through what it names, and its size:
    /// `L` and 0.001 for a `capacity` that is `tank.volume`, given as `1.9 [L]`.
    pub(super) fn written_unit(&mut self, expression: NodeId) -> Option<(String, f64)> {
        let ast = self.ast;
        match ast[expression].ty {
            Type::BracketExpression => {
                let unit = ast.children(expression, Prop::Index).next()?;
                let Known::Quantity { size: Some(size), .. } = self.evaluate_as(unit, true)? else {
                    return None;
                };
                Some((expression_text(ast, unit).replace(['\'', ' '], ""), size))
            }
            Type::FeatureReferenceExpression | Type::FeatureChainExpression => {
                let placed = self.placed(expression)?;
                let value = placed.value.filter(|value| !self.reading.contains(value))?;
                let outer = std::mem::replace(&mut self.scene, placed.scene);
                self.reading.push(value);
                let unit = self.written_unit(value);
                self.reading.pop();
                self.scene = outer;
                unit
            }
            Type::PrefixExpression => self.written_unit(ast.child(expression, Prop::Operand)?),
            Type::SequenceExpression => self.written_unit(ast.children(expression, Prop::Items).next()?),
            Type::OperatorExpression if matches!(ast.text(expression, Prop::Operator), Some("+" | "-")) => {
                let sides = [Prop::Left, Prop::Right].map(|side| ast.child(expression, side));
                sides.into_iter().flatten().find_map(|side| self.written_unit(side))
            }
            _ => None,
        }
    }

    /// Whether a comparison is of temperatures in scales with different zeros. The
    /// library's `'°C'` is a difference of temperatures, as large as a kelvin, so 92 °C
    /// would come out below 300 K.
    fn zeros_differ(&mut self, node: NodeId) -> bool {
        let ast = self.ast;
        let compares = matches!(ast.text(node, Prop::Operator), Some("<" | ">" | "<=" | ">=" | "==" | "!="));
        if self.scene.is_empty() || !compares {
            return false;
        }
        let sides = [Prop::Left, Prop::Right].map(|side| ast.child(node, side));
        let [Some(left), Some(right)] = sides.map(|side| side.and_then(|side| self.written_unit(side))) else {
            return false;
        };
        let scale = |unit: &str| ["°C", "°F", "K", "°R"].contains(&unit);
        let differ = left.0 != right.0 && scale(&left.0) && scale(&right.0);
        if differ {
            self.unknown.push(format!("{} and {} start from different zeros", left.0, right.0));
        }
        differ
    }

    /// The quantity value type of a feature: its own type, or else that of what it
    /// redefines or subsets.
    pub fn quantity_type(&mut self, feature: NodeId) -> Option<Typed> {
        if let Some(typed) = self.types.get(&feature) {
            return typed.clone();
        }
        if !self.typing.insert(feature) {
            return None;
        }
        let ast = self.ast;
        let types: Vec<&str> =
            ast.text(feature, Prop::Type).into_iter().chain(ast.texts(feature, Prop::Types)).collect();
        let typed = if types.is_empty() {
            let mut found = None;
            for chain in ast.texts(feature, Prop::Redefines).chain(ast.texts(feature, Prop::Subsets)) {
                found = self.feature_type(feature, chain);
                if found.is_some() {
                    break;
                }
            }
            found
        } else {
            types
                .iter()
                .find_map(|name| self.value_type(feature, name).map(|value_type| (name.to_string(), value_type)))
        };
        self.typing.remove(&feature);
        self.types.insert(feature, typed.clone());
        typed
    }

    /// The quantity value type of what `feature` redefines or subsets: a feature of the
    /// model, or a quantity of the library, `mass`.
    fn feature_type(&mut self, feature: NodeId, chain: &str) -> Option<Typed> {
        let names = split_chain(chain);
        let names: Vec<(bool, &str)> = names.iter().map(|(dotted, name)| (*dotted, name.as_str())).collect();
        match self.linker.names_in_chain(Written::On(feature), &names, Some(feature), false).last().copied().flatten() {
            Some(other) => self.quantity_type(other),
            None if names_library_element(self.ast, feature, chain) => {
                let quantity = QUANTITIES.iter().find(|q| Some(q.name) == chain.rsplit("::").next())?;
                let value_type = QUANTITY_VALUE_TYPES.iter().find(|t| t.name == quantity.value_type)?;
                Some((value_type.name.to_string(), value_type))
            }
            None => None,
        }
    }

    /// The quantity value type named where `at` is: the library's, `VolumeValue`, or
    /// the one a definition of the model specializes.
    fn value_type(&mut self, at: NodeId, name: &str) -> Option<&'static QuantityValueType> {
        let names: Vec<(bool, &str)> = name.split("::").map(|part| (false, part)).collect();
        match self.linker.names_in_chain(Written::On(at), &names, None, true).last().copied().flatten() {
            Some(definition) => {
                if !self.typing.insert(definition) {
                    return None;
                }
                let supertypes: Vec<&str> = self.ast.texts(definition, Prop::Supertypes).collect();
                let found = supertypes.iter().find_map(|supertype| self.value_type(definition, supertype));
                self.typing.remove(&definition);
                found
            }
            None if names_library_element(self.ast, at, name) => {
                let last = name.rsplit("::").next()?;
                QUANTITY_VALUE_TYPES.iter().find(|t| t.name == last)
            }
            None => None,
        }
    }

    /// Checks a feature's value against its type: `attribute capacity : VolumeValue = 1.9 [kg];`.
    fn check_value(&mut self, feature: NodeId, value: NodeId) {
        let Some((type_name, value_type)) = self.quantity_type(feature) else {
            return;
        };
        let Some(Known::Quantity { dimension: other, .. }) = self.evaluate(value) else {
            return;
        };
        if other == value_type.dimension {
            return;
        }
        let ast = self.ast;
        let named = effective_name(ast, feature).map_or("This feature".to_string(), |name| format!("'{name}'"));
        let written = expression_text(ast, value);
        let dimensions = format!(
            "{written} is of dimension {}, not {}",
            dimension_text(other),
            dimension_text(value_type.dimension)
        );
        let one_typed = format!("Give it one typed by {}{}.", value_type.unit, such_as(value_type.unit));
        let (problem, fix) = if other == NONE {
            (format!("{written} has no unit"), one_typed)
        } else if let Some(unit) = unit_of(ast, value) {
            (format!("the unit of {written} is typed by {}", unit.kind), one_typed)
        } else if ast[value].ty == Type::BracketExpression {
            (dimensions, format!("Give it a unit typed by {}{}.", value_type.unit, such_as(value_type.unit)))
        } else {
            (dimensions, "Give it a value of that dimension.".to_string())
        };
        self.wrong_units.insert(value, format!("{named} is typed by {type_name}, but {problem}. {fix}"));
    }
}

/// Whether brackets hold a unit for a plain number, `5 [ms]`. Others may hold a
/// coordinate frame, `(0, 1, 0) [source]`, inherited from a library ortho does not load.
fn measures_a_number(ast: &Ast, unit: NodeId) -> bool {
    let mut brackets = std::iter::successors(ast[unit].parent, |node| ast[*node].parent);
    let source =
        brackets.find(|node| ast[*node].ty == Type::BracketExpression).and_then(|b| ast.child(b, Prop::Source));
    source.is_some_and(|source| ast[source].ty == Type::LiteralExpression)
}

/// The attribute in `node`'s body that redefines `name`: `:>> prefix = kilo;`.
fn redefinition(ast: &Ast, node: NodeId, name: &str) -> Option<NodeId> {
    ast.children(node, Prop::Members)
        .find(|member| ast.texts(*member, Prop::Redefines).any(|chain| chain.rsplit("::").next() == Some(name)))
}

/// What is wrong with a unit that names nothing where it is written: no import brings
/// it in; it is one written otherwise, `Nm` for `N⋅m`, `m3` for `m³` or `l` for `L`; it
/// is a prefix and a unit the library does not put together; or nothing declares it.
fn unknown_unit(name: &str) -> String {
    let last = name.rsplit("::").next().unwrap_or(name);
    let written = name_as_written(name);
    if let Some(unit) = UNITS.iter().find(|unit| unit.names.contains(&last)) {
        return format!(
            "No import makes the unit {written} visible here. Import its package: private import {}::*;",
            unit.package
        );
    }
    let known = |same: &dyn Fn(&str) -> bool| UNITS.iter().find(|unit| unit.names.iter().any(|name| same(name)));
    let meant = |unit: &Unit| format!("There is no unit {written}. Did you mean {}?", unit_as_typed(unit));
    if let Some(unit) = known(&|known| plain(known) == plain(last)) {
        return meant(unit);
    }
    for prefix in PREFIXES {
        let base = last.strip_prefix(prefix.symbol);
        if let Some(unit) =
            base.and_then(|base| UNITS.iter().find(|unit| unit.names.len() > 1 && unit.names[0] == base))
        {
            return format!(
                "The library has no unit {written}. Declare it: attribute <{written}> {} : {} = {}*{};",
                name_as_written(&format!("{}{}", prefix.name, unit.names[1])),
                unit.kind,
                prefix.name,
                name_as_written(unit.names[0])
            );
        }
    }
    match known(&|known| plain(known).to_lowercase() == plain(last).to_lowercase()) {
        Some(unit) => meant(unit),
        None => format!("There is no unit {written} in the model or in the library. Declare it, or use one of SI's."),
    }
}

/// A unit as a keyboard writes it in brackets: `N*m` for SI's `'N⋅m'`, which is the same
/// unit, else its name, `'°C'`.
pub fn unit_as_typed(unit: &Unit) -> String {
    let mut typed = String::new();
    let mut raised = false;
    for c in unit.names[0].trim().chars() {
        let power = superscript_digit(c).or((c == '⁻').then_some('-'));
        if power.is_some() && !raised {
            typed.push('^');
        }
        raised = power.is_some();
        typed.push(power.unwrap_or(if c == '⋅' { '*' } else { c }));
    }
    let made = typed.contains(['*', '/', '^']);
    if unit.package == "SI" && made && typed.is_ascii() { typed } else { name_as_written(unit.names[0]) }
}

fn superscript_digit(c: char) -> Option<char> {
    "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|power| power == c).and_then(|n| char::from_digit(n as u32, 10))
}

/// A unit's name without what people leave out: `Nm` for `N⋅m`, `m3` for `m³`.
fn plain(name: &str) -> String {
    let kept = name.chars().filter(|c| !"⋅·*^ ".contains(*c));
    kept.map(|c| if c == '⁻' { '-' } else { superscript_digit(c).unwrap_or(c) }).collect()
}

/// What a comparison, sum or difference of two dimensions says is wrong.
fn mismatch(ast: &Ast, node: NodeId, operator: &str, left: Dimension, right: Dimension) -> String {
    let side = |dimension: Dimension| {
        if dimension == NONE {
            "one with no unit".to_string()
        } else {
            format!("one of dimension {}", dimension_text(dimension))
        }
    };
    let (a, b) = (side(left), side(right));
    let written = expression_text(ast, node);
    let what = match operator {
        "+" => format!("{written} adds {b} to {a}"),
        "-" => format!("{written} subtracts {b} from {a}"),
        _ => format!("{written} compares {a} with {b}"),
    };
    format!("{what}. Give both sides units of one kind.")
}

/// A dimension as ISO 80000 writes it, `L² M T⁻³`, or `one`.
pub fn dimension_text(dimension: Dimension) -> String {
    const BASE: [&str; 7] = ["L", "M", "T", "I", "Θ", "N", "J"];
    let powers: Vec<String> = BASE
        .iter()
        .zip(dimension)
        .filter(|(_, power)| *power != 0)
        .map(|(base, power)| if power == 1 { base.to_string() } else { format!("{base}{}", superscript(power)) })
        .collect();
    if powers.is_empty() { "one".to_string() } else { powers.join(" ") }
}

fn superscript(power: i32) -> String {
    power
        .to_string()
        .chars()
        .map(|c| match c {
            '-' => '⁻',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            '9' => '⁹',
            _ => '⁰',
        })
        .collect()
}

/// The one unit a value is written in, `[kg]`, if its brackets hold no more than a name.
fn unit_of(ast: &Ast, value: NodeId) -> Option<&'static Unit> {
    let mut units = ast.children(value, Prop::Index).filter(|_| ast[value].ty == Type::BracketExpression);
    let unit = units.next().filter(|unit| ast[*unit].ty == Type::FeatureReferenceExpression)?;
    let name = ast.text(unit, Prop::Name)?.rsplit("::").next()?;
    UNITS.iter().find(|unit| unit.names.contains(&name))
}

/// `, such as mm, cm or m`: the everyday units of a unit type, or else its first in SI.
/// A type SI has no unit of gets no example, since one of the same dimension may be of
/// another kind: hertz and baud are both `s⁻¹`.
fn such_as(unit_type: &str) -> String {
    let everyday = EVERYDAY_UNITS.iter().find(|(name, _)| *name == unit_type);
    let units: Vec<String> = match everyday {
        Some((_, units)) => units.iter().map(|unit| unit.to_string()).collect(),
        None => {
            let first = UNITS.iter().find(|unit| unit.package == "SI" && unit.kind == unit_type);
            first.map(unit_as_typed).into_iter().collect()
        }
    };
    match units.split_last() {
        None => String::new(),
        Some((only, [])) => format!(", such as {only}"),
        Some((last, others)) => format!(", such as {} or {last}", others.join(", ")),
    }
}

/// Whether two sizes are the same but for rounding: `16 [g] == 0.016 [kg]`.
fn same(x: f64, y: f64) -> bool {
    (x - y).abs() <= 1e-9 * x.abs().max(y.abs())
}

/// The names of `A::b.c`, each with whether a dot comes before it.
fn split_chain(chain: &str) -> Vec<(bool, String)> {
    let mut names = Vec::new();
    for (i, feature) in chain.split('.').enumerate() {
        for (j, name) in feature.split("::").enumerate() {
            names.push((i > 0 && j == 0, name.to_string()));
        }
    }
    names
}

/// The names a reference or a chain of them is written with: `tank.capacity`.
fn chain_of(ast: &Ast, node: NodeId) -> Option<Vec<(bool, String)>> {
    match ast[node].ty {
        Type::FeatureReferenceExpression => Some(split_chain(ast.text(node, Prop::Name)?)),
        Type::FeatureChainExpression => {
            let source = ast.child(node, Prop::Source)?;
            if ast.flag(source, Prop::Invocation) {
                return None;
            }
            let mut chain = chain_of(ast, source)?;
            chain.push((true, ast.text(node, Prop::Member)?.to_string()));
            Some(chain)
        }
        _ => None,
    }
}

/// The element an expression is written in, where its names are looked up.
fn owner_of(ast: &Ast, node: NodeId) -> NodeId {
    let mut owner = node;
    while is_expression(ast[owner].ty)
        && let Some(parent) = ast[owner].parent
    {
        owner = parent;
    }
    owner
}

fn is_expression(ty: Type) -> bool {
    use Type::*;
    matches!(
        ty,
        IfExpression
            | OperatorExpression
            | PrefixExpression
            | ClassificationExpression
            | ExtentExpression
            | FeatureChainExpression
            | MetadataAccessExpression
            | CollectExpression
            | SelectExpression
            | InvocationOperation
            | BracketExpression
            | IndexExpression
            | LiteralExpression
            | ConstructorExpression
            | FeatureReferenceExpression
            | SequenceExpression
    )
}

/// An expression whose parts it evaluates itself, so they are not evaluated on their own.
fn evaluates_through(ty: Type) -> bool {
    use Type::*;
    matches!(
        ty,
        IfExpression
            | OperatorExpression
            | PrefixExpression
            | BracketExpression
            | SequenceExpression
            | FeatureChainExpression
    )
}
