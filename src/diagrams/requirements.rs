//! The table of requirements: each requirement a GridView exposes, with its ID, its
//! text and rationale, its formal part, and what satisfies it.
use crate::model::expression::{expression_text, name_as_written};
use crate::model::graph::{effective_name, qualified_name};
use crate::model::packages::exposed_members;
use crate::model::verdict::{Outcome, Verdict, verdicts};
use crate::model::views::{allocated_requirement, is_requirement};
use crate::parser::ast::{Ast, NodeId, Prop, Type};
use std::collections::{HashMap, HashSet};

/// A requirement as its table lists it.
pub struct Row {
    pub element: NodeId,
    /// Its short name, `<'REQ-1.2'>`, which is its `reqId`.
    pub id: Option<String>,
    pub name: Option<String>,
    /// How many requirements of the table it is nested in.
    pub depth: usize,
    /// Its `text`: the bodies of its own `doc` comments, a paragraph each.
    pub text: Vec<String>,
    /// The text of each `Rationale` metadata it holds.
    pub rationale: Vec<String>,
    /// The parts and modules responsible for it: what each `allocate` of it names, by
    /// type. That says who has to meet it, not that it is met.
    pub allocated_to: Vec<(NodeId, String)>,
    /// What satisfies it, as each `satisfy` that names it writes it, and the element that is.
    pub satisfied_by: Vec<Satisfaction>,
    /// The requirement it is nested in that is satisfied, when nothing satisfies it itself:
    /// satisfying a requirement satisfies the requirements nested in it. With it, what each
    /// `satisfy` of that one comes to for this one.
    pub covered_by: Option<(NodeId, Vec<Checked>)>,
    /// Its `StatusInfo`'s status as written, `tbr`, when it has one.
    pub status: Option<String>,
    /// The verification cases whose objective verifies it, each with its name and
    /// the `VerificationMethod` kinds it holds, `test`. Verifying a requirement does not
    /// verify the requirements nested in it: each has its own figure to show.
    pub verified_by: Vec<Verification>,
    /// The requirements it is derived from: the original of each derivation that
    /// derives it, as the standard library's DerivationConnections has it, each
    /// with its ID, or else its name, for a table that does not list it.
    pub derived_from: Vec<(NodeId, String)>,
    /// The package it is declared in, which is its section once the table has more than one.
    pub section: Section,
    /// What it says formally, besides its text.
    pub formal: Formal,
}

/// What satisfies a requirement.
#[derive(Clone)]
pub struct Satisfaction {
    /// The `satisfy` that says so.
    pub satisfy: NodeId,
    pub by: NodeId,
    /// Its name, as the `satisfy` writes it.
    pub name: String,
    /// What the model's numbers say of it, for a requirement with constraints.
    pub checked: Option<Checked>,
}

/// What the model's numbers say of a satisfied requirement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    Is(Verdict),
    /// Met itself, though one nested in it cannot be told, by the figures.
    MetItself(String),
    /// Not met, as these nested in it are not, by ID or name.
    NotMetBelow(Vec<String>),
}

impl Checked {
    pub fn is_not_met(&self) -> bool {
        matches!(self, Checked::Is(Verdict { outcome: Outcome::NotMet, .. }) | Checked::NotMetBelow(_))
    }
}

/// What a requirement says formally, in the compartments SysML's requirement
/// notation has: the requirement defs it is defined by, its subject, its
/// attributes, and its assume and require constraints. What a def gives it comes
/// with what it adds, so that its box holds its whole criterion: an attribute it
/// redefines keeps the def's type and takes its own value.
#[derive(Default)]
pub struct Formal {
    /// The requirement defs it is defined by, each as written, and the def the
    /// model declares by that name, when it does.
    pub defined_by: Vec<(String, Option<NodeId>)>,
    /// Its subject: `machine : CoffeeMachine`.
    pub subject: Option<String>,
    /// Its attributes: `limit : DurationValue = 30 [s]`.
    pub attributes: Vec<String>,
    /// Its assume constraints, each its expression: `start == 20 ['°C']`.
    pub assumed: Vec<String>,
    /// Its require constraints: `actual <= limit`.
    pub required: Vec<String>,
}

impl Formal {
    pub fn is_empty(&self) -> bool {
        self.defined_by.is_empty()
            && self.subject.is_none()
            && self.attributes.is_empty()
            && self.assumed.is_empty()
            && self.required.is_empty()
    }
}

/// A package a table's requirements are declared in, with its name and its own `doc`.
#[derive(Clone, PartialEq)]
pub struct Section {
    pub package: Option<NodeId>,
    pub name: String,
    pub introduction: Vec<String>,
}

/// A verification case that verifies a requirement.
#[derive(Clone)]
pub struct Verification {
    pub case: NodeId,
    pub name: String,
    pub methods: Vec<String>,
}

impl Row {
    pub fn is_satisfied(&self) -> bool {
        !self.satisfied_by.is_empty() || self.covered_by.is_some()
    }

    /// Whether the model's numbers show that what satisfies it does not meet it.
    pub fn is_not_met(&self) -> bool {
        let own = self.satisfied_by.iter().filter_map(|satisfaction| satisfaction.checked.as_ref());
        own.chain(self.covered_by.iter().flat_map(|(_, checked)| checked)).any(Checked::is_not_met)
    }
}

/// The requirements a GridView exposing `exposed` lists, in the order they are
/// declared, each followed by those nested in it. An exposed package stands for the
/// requirements in it.
pub fn tabled_requirements(ast: &Ast, exposed: &[NodeId]) -> Vec<(NodeId, usize)> {
    fn visit(
        ast: &Ast,
        requirement: NodeId,
        depth: usize,
        seen: &mut HashSet<NodeId>,
        rows: &mut Vec<(NodeId, usize)>,
    ) {
        if !seen.insert(requirement) {
            return;
        }
        rows.push((requirement, depth));
        for nested in ast.children(requirement, Prop::Members).filter(|member| is_requirement(ast, *member)) {
            visit(ast, nested, depth + 1, seen, rows);
        }
    }
    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    for member in exposed_members(ast, exposed).into_iter().filter(|member| is_requirement(ast, *member)) {
        visit(ast, member, 0, &mut seen, &mut rows);
    }
    rows
}

/// The rows of a GridView exposing `exposed`, in a model whose files' roots are `roots`.
pub fn extract_requirements(ast: &Ast, roots: &[NodeId], exposed: &[NodeId]) -> Vec<Row> {
    let allocated = allocations(ast, roots);
    let satisfied = satisfactions(ast, roots);
    let verdicts = verdicts(ast, roots);
    let checked = |satisfy, requirement| checked(ast, &verdicts, &satisfied, satisfy, requirement);
    let verified = verifications(ast, roots);
    let derived = derivations(ast, roots);
    let definitions = requirement_definitions(ast, roots);
    tabled_requirements(ast, exposed)
        .into_iter()
        .map(|(element, depth)| {
            let mut satisfied_by = satisfied.get(&element).cloned().unwrap_or_default();
            for satisfaction in &mut satisfied_by {
                satisfaction.checked = checked(satisfaction.satisfy, element);
            }
            let above = if satisfied_by.is_empty() { covering(ast, element, &satisfied) } else { None };
            let covered_by = above
                .map(|above| (above, satisfied[&above].iter().filter_map(|s| checked(s.satisfy, element)).collect()));
            Row {
                element,
                id: ast.text(element, Prop::ShortName).map(String::from),
                name: effective_name(ast, element).map(String::from),
                depth,
                text: documentation(ast, element),
                rationale: rationale(ast, element),
                allocated_to: allocated.get(&element).cloned().unwrap_or_default(),
                satisfied_by,
                covered_by,
                status: status(ast, element),
                verified_by: verified.get(&element).cloned().unwrap_or_default(),
                derived_from: derived
                    .get(&element)
                    .into_iter()
                    .flatten()
                    .map(|original| {
                        let label = ast.text(*original, Prop::ShortName).or(effective_name(ast, *original));
                        (*original, label.unwrap_or("").to_string())
                    })
                    .collect(),
                section: section(ast, element),
                formal: formal(ast, &definitions, element),
            }
        })
        .collect()
}

/// The requirement defs of the model.
fn requirement_definitions(ast: &Ast, roots: &[NodeId]) -> Vec<NodeId> {
    let all = roots.iter().flat_map(|root| ast.with_all_contents(*root));
    all.filter(|node| ast[*node].ty == Type::OtherDefinition && ast.text(*node, Prop::Kind) == Some("requirement"))
        .collect()
}

/// The requirement def of `definitions` that a name, as written, names: the one
/// whose qualified name ends in it. ortho keeps a requirement's type as written.
fn named_definition(ast: &Ast, definitions: &[NodeId], written: &str) -> Option<NodeId> {
    definitions.iter().copied().find(|definition| {
        let qualified = qualified_name(ast, *definition);
        qualified == written || qualified.ends_with(&format!("::{written}"))
    })
}

/// A requirement's formal part: what each def it is defined by gives it, the most
/// general first, then what it says itself, each redefining what came before by name.
fn formal(ast: &Ast, definitions: &[NodeId], requirement: NodeId) -> Formal {
    fn general_first(
        ast: &Ast,
        definitions: &[NodeId],
        definition: NodeId,
        seen: &mut HashSet<NodeId>,
        layers: &mut Vec<NodeId>,
    ) {
        if !seen.insert(definition) {
            return;
        }
        for supertype in ast.texts(definition, Prop::Supertypes) {
            if let Some(supertype) = named_definition(ast, definitions, supertype) {
                general_first(ast, definitions, supertype, seen, layers);
            }
        }
        layers.push(definition);
    }
    let written: Vec<&str> = ast.texts(requirement, Prop::Type).chain(ast.texts(requirement, Prop::Types)).collect();
    let defined_by: Vec<(String, Option<NodeId>)> =
        written.iter().map(|name| (name.to_string(), named_definition(ast, definitions, name))).collect();
    let mut layers = Vec::new();
    let mut seen = HashSet::new();
    for definition in defined_by.iter().filter_map(|(_, definition)| *definition) {
        general_first(ast, definitions, definition, &mut seen, &mut layers);
    }
    layers.push(requirement);

    let mut subject = None;
    let mut attributes: Vec<Declared> = Vec::new();
    let mut assumed: Vec<(Option<String>, String)> = Vec::new();
    let mut required: Vec<(Option<String>, String)> = Vec::new();
    for layer in layers {
        for member in ast.children(layer, Prop::Members) {
            match ast[member].ty {
                Type::SubjectUsage => subject = Some(Declared::of(ast, member).to_string()),
                Type::AttributeUsage => {
                    let declared = Declared::of(ast, member);
                    match attributes.iter_mut().find(|known| known.name.is_some() && known.name == declared.name) {
                        Some(known) => known.redefine(declared),
                        None => attributes.push(declared),
                    }
                }
                Type::OtherUsage => {
                    let constraints = match ast.text(member, Prop::Kind) {
                        Some("assume") => &mut assumed,
                        Some("require") => &mut required,
                        _ => continue,
                    };
                    let name = effective_name(ast, member).map(String::from);
                    let text = constraint_text(ast, member);
                    match constraints.iter_mut().find(|(known, _)| known.is_some() && *known == name) {
                        Some(known) => known.1 = text,
                        None => constraints.push((name, text)),
                    }
                }
                _ => {}
            }
        }
    }
    Formal {
        defined_by,
        subject,
        attributes: attributes.iter().map(Declared::to_string).collect(),
        assumed: assumed.into_iter().map(|(_, text)| text).collect(),
        required: required.into_iter().map(|(_, text)| text).collect(),
    }
}

/// A subject or an attribute as a compartment lists it: `limit : DurationValue = 30 [s]`.
struct Declared {
    name: Option<String>,
    types: Vec<String>,
    /// Its value with what gives it, `= 30 [s]`.
    value: Option<String>,
}

impl Declared {
    fn of(ast: &Ast, usage: NodeId) -> Declared {
        let types = ast.texts(usage, Prop::Type).chain(ast.texts(usage, Prop::Types)).map(name_as_written);
        let value = ast.child(usage, Prop::Value).map(|value| {
            let given = if ast.flag(usage, Prop::IsDefault) {
                if ast.flag(usage, Prop::IsInitial) { "default :=" } else { "default =" }
            } else if ast.flag(usage, Prop::IsInitial) {
                ":="
            } else {
                "="
            };
            format!("{given} {}", expression_text(ast, value))
        });
        Declared { name: effective_name(ast, usage).map(String::from), types: types.collect(), value }
    }

    /// What a redefinition says replaces what was said before; what it leaves out stays.
    fn redefine(&mut self, by: Declared) {
        if !by.types.is_empty() {
            self.types = by.types;
        }
        if by.value.is_some() {
            self.value = by.value;
        }
    }
}

impl std::fmt::Display for Declared {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mut parts: Vec<String> = Vec::new();
        if let Some(name) = &self.name {
            parts.push(name_as_written(name));
        }
        if !self.types.is_empty() {
            parts.push(format!(": {}", self.types.join(", ")));
        }
        if let Some(value) = &self.value {
            parts.push(value.clone());
        }
        write!(f, "{}", parts.join(" "))
    }
}

/// A constraint as a compartment lists it: its expression, `actual <= limit`, after
/// its name when it has one, `fast { actual <= limit }`; or, without a body, what it
/// is declared as, `ok : MassOK`.
fn constraint_text(ast: &Ast, constraint: NodeId) -> String {
    let name = ast.text(constraint, Prop::Name).map(name_as_written);
    if let Some(result) = ast.child(constraint, Prop::Result) {
        let expression = expression_text(ast, result);
        return match name {
            Some(name) => format!("{name} {{ {expression} }}"),
            None => expression,
        };
    }
    if let Some(reference) = ast.text(constraint, Prop::Reference) {
        return reference.to_string();
    }
    Declared::of(ast, constraint).to_string()
}

/// What each requirement of the model is allocated to, each once, in the order the
/// allocations are declared. A part goes by its type, `WaterTank`, as what satisfies a
/// requirement does; one with no type of the model, or of the same type as another the
/// requirement is allocated to, by its path as written, `water.tank`.
fn allocations(ast: &Ast, roots: &[NodeId]) -> HashMap<NodeId, Vec<(NodeId, String)>> {
    let mut paths: HashMap<NodeId, Vec<(NodeId, String)>> = HashMap::new();
    for allocation in roots.iter().flat_map(|root| ast.with_all_contents(*root)) {
        if let Some(requirement) = allocated_requirement(ast, allocation)
            && let Some(end) = ast.child(allocation, Prop::Target)
            && let Some(responsible) = chain_target(ast, end)
        {
            let listed = paths.entry(requirement).or_default();
            if !listed.iter().any(|(other, _)| *other == responsible) {
                listed.push((responsible, written_chain(ast, end)));
            }
        }
    }
    let type_of = |part: NodeId| ast.target(part, Prop::Type);
    let by_type = |listed: Vec<(NodeId, String)>| {
        let types: Vec<Option<NodeId>> = listed.iter().map(|(part, _)| type_of(*part)).collect();
        let named = |(part, path): (NodeId, String)| {
            let only = type_of(part).filter(|ty| types.iter().filter(|other| **other == Some(*ty)).count() == 1);
            match only.and_then(|ty| effective_name(ast, ty).map(|name| (ty, name.to_string()))) {
                Some(named) => named,
                None => (part, path),
            }
        };
        listed.into_iter().map(named).collect()
    };
    paths.into_iter().map(|(requirement, listed)| (requirement, by_type(listed))).collect()
}

/// What each requirement of the model is satisfied by, for every `satisfy` that
/// names it: the feature its `by` names, or else the element the `satisfy` is in,
/// with its name as written there.
pub fn satisfactions(ast: &Ast, roots: &[NodeId]) -> HashMap<NodeId, Vec<Satisfaction>> {
    let mut satisfied: HashMap<NodeId, Vec<Satisfaction>> = HashMap::new();
    for satisfy in roots.iter().flat_map(|root| ast.with_all_contents(*root)) {
        if ast[satisfy].ty != Type::SatisfyUsage || ast.flag(satisfy, Prop::Negated) {
            continue;
        }
        let Some(requirement) = ast.child(satisfy, Prop::Requirement).and_then(|end| chain_target(ast, end)) else {
            continue;
        };
        let by = match ast.child(satisfy, Prop::Satisfier) {
            Some(end) => (chain_target(ast, end), written_chain(ast, end)),
            None => {
                let owner = ast[satisfy].parent;
                (owner, owner.and_then(|owner| effective_name(ast, owner)).unwrap_or("").to_string())
            }
        };
        let satisfaction = Satisfaction { satisfy, by: by.0.unwrap_or(satisfy), name: by.1, checked: None };
        satisfied.entry(requirement).or_default().push(satisfaction);
    }
    satisfied
}

/// Whether `connection` is a derivation, as the standard library's
/// RequirementDerivation and DerivationConnections define it: a connection or a
/// connection def marked `#derivation`, or typed by `Derivation`.
pub fn is_derivation(ast: &Ast, connection: NodeId) -> bool {
    let connects = ast[connection].ty == Type::ConnectionUsage
        || (ast[connection].ty == Type::OtherDefinition && ast.text(connection, Prop::Kind) == Some("connection"));
    connects
        && (ast.texts(connection, Prop::PrefixMetadata).any(|tag| last_name(tag) == "derivation")
            || ast.text(connection, Prop::Type).is_some_and(|ty| last_name(ty) == "Derivation"))
}

/// What a `satisfy` comes to for a requirement and those nested in it, which it
/// satisfies too: each by the `satisfy` that names it, or else by this one.
fn checked(
    ast: &Ast,
    verdicts: &HashMap<(NodeId, NodeId), Verdict>,
    satisfied: &HashMap<NodeId, Vec<Satisfaction>>,
    satisfy: NodeId,
    requirement: NodeId,
) -> Option<Checked> {
    let own = verdicts.get(&(satisfy, requirement));
    if own.is_some_and(|own| own.outcome != Outcome::Met) {
        return own.cloned().map(Checked::Is);
    }
    let (mut not_met, mut unknown) = (Vec::new(), false);
    for nested in ast.children(requirement, Prop::Members).filter(|member| is_requirement(ast, *member)) {
        let by = satisfied.get(&nested).map_or(vec![satisfy], |by| by.iter().map(|s| s.satisfy).collect());
        for below in by.into_iter().filter_map(|by| checked(ast, verdicts, satisfied, by, nested)) {
            if below.is_not_met() {
                let label = ast.text(nested, Prop::ShortName).or(effective_name(ast, nested)).unwrap_or("");
                if !not_met.iter().any(|other| other == label) {
                    not_met.push(label.to_string());
                }
            }
            unknown |= !matches!(below, Checked::Is(Verdict { outcome: Outcome::Met, .. }));
        }
    }
    match own {
        _ if !not_met.is_empty() => Some(Checked::NotMetBelow(not_met)),
        Some(own) if unknown => Some(Checked::MetItself(own.figures.clone())),
        own => own.cloned().map(Checked::Is),
    }
}

/// The package a requirement is declared in, its nested requirements' too.
fn section(ast: &Ast, requirement: NodeId) -> Section {
    let package = std::iter::successors(ast[requirement].parent, |node| ast[*node].parent)
        .find(|node| ast[*node].ty == Type::PackageDecl);
    Section {
        package,
        name: package.and_then(|package| effective_name(ast, package)).unwrap_or("").to_string(),
        introduction: package.map(|package| documentation(ast, package)).unwrap_or_default(),
    }
}

/// The originals each requirement of the model is derived from, each once, in the
/// order the derivations are declared. A derivation's end tagged `#original` names
/// the original, those tagged `#derive` what is derived from it. An end of a
/// derivation typed by a derivation def takes its tag from the def's end it
/// redefines, by name, as in OMG's RequirementDerivationExample.
pub fn derivations(ast: &Ast, roots: &[NodeId]) -> HashMap<NodeId, Vec<NodeId>> {
    let mut derived: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    for connection in roots.iter().flat_map(|root| ast.with_all_contents(*root)) {
        if !is_derivation(ast, connection) || ast[connection].ty != Type::ConnectionUsage {
            continue;
        }
        let definition = ast.target(connection, Prop::Type);
        let role = |end: NodeId, role: &str| {
            derivation_role(ast, end, role)
                || definition.is_some_and(|definition| {
                    let name = effective_name(ast, end);
                    ast.children(definition, Prop::Members).any(|own| {
                        ast.flag(own, Prop::IsEnd)
                            && name.is_some()
                            && effective_name(ast, own) == name
                            && derivation_role(ast, own, role)
                    })
                })
        };
        let named = |end: NodeId| ast.child(end, Prop::Referenced).and_then(|reference| chain_target(ast, reference));
        let ends: Vec<NodeId> =
            ast.children(connection, Prop::Members).filter(|member| ast.flag(*member, Prop::IsEnd)).collect();
        let Some(original) = ends.iter().find(|end| role(**end, "original")).and_then(|end| named(*end)) else {
            continue;
        };
        for end in ends.iter().filter(|end| role(**end, "derive")) {
            if let Some(requirement) = named(*end) {
                let originals = derived.entry(requirement).or_default();
                if !originals.contains(&original) {
                    originals.push(original);
                }
            }
        }
    }
    derived
}

/// Whether `end` is an end of a derivation.
pub fn is_derivation_end(ast: &Ast, end: NodeId) -> bool {
    ast.flag(end, Prop::IsEnd) && ast[end].parent.is_some_and(|connection| is_derivation(ast, connection))
}

/// Whether a derivation's end is tagged `#original` or `#derive`, which the
/// library's RequirementDerivation defines.
pub fn derivation_role(ast: &Ast, end: NodeId, role: &str) -> bool {
    ast.texts(end, Prop::PrefixMetadata).any(|tag| last_name(tag) == role)
}

/// A name without what qualifies it, and without a `#`: `#RequirementDerivation::derive` is `derive`.
fn last_name(name: &str) -> &str {
    let name = name.strip_prefix('#').unwrap_or(name);
    name.rsplit("::").next().unwrap_or(name)
}

/// Whether `node` is a `verify` of a requirement: `verify r;`, or `verify requirement r : R;`.
pub fn is_verify(ast: &Ast, node: NodeId) -> bool {
    ast[node].ty == Type::OtherUsage && ast.text(node, Prop::Kind) == Some("verify")
}

/// Whether `node` is a verification case: `verification def`, or `verification`.
pub fn is_verification_case(ast: &Ast, node: NodeId) -> bool {
    matches!(ast[node].ty, Type::OtherDefinition | Type::OtherUsage)
        && ast.text(node, Prop::Kind) == Some("verification")
}

/// Whether the model has a verification case.
pub fn has_verification_case(ast: &Ast, roots: &[NodeId]) -> bool {
    roots.iter().flat_map(|root| ast.with_all_contents(*root)).any(|node| is_verification_case(ast, node))
}

/// The verification cases that verify each requirement of the model, each once:
/// a case's objective names a requirement with `verify`, as the standard library's
/// VerificationCases defines it.
pub fn verifications(ast: &Ast, roots: &[NodeId]) -> HashMap<NodeId, Vec<Verification>> {
    let mut verified: HashMap<NodeId, Vec<Verification>> = HashMap::new();
    for verify in roots.iter().flat_map(|root| ast.with_all_contents(*root)) {
        if !is_verify(ast, verify) {
            continue;
        }
        let Some(requirement) = ast.child(verify, Prop::Requirement).and_then(|end| chain_target(ast, end)) else {
            continue;
        };
        let Some(case) = std::iter::successors(ast[verify].parent, |node| ast[*node].parent)
            .find(|node| is_verification_case(ast, *node))
        else {
            continue;
        };
        let cases = verified.entry(requirement).or_default();
        if cases.iter().all(|known| known.case != case) {
            let name = effective_name(ast, case).unwrap_or("").to_string();
            cases.push(Verification { case, name, methods: verification_methods(ast, case) });
        }
    }
    verified
}

/// The kinds of each `VerificationMethod` a case holds, as written and without the
/// enumeration's name: `@VerificationMethod { kind = (VerificationMethodKind::test, analyze); }`
/// is `test` and `analyze`.
fn verification_methods(ast: &Ast, case: NodeId) -> Vec<String> {
    let mut kinds = Vec::new();
    for value in metadata_values(ast, case, "VerificationMethod", "kind") {
        let items: Vec<NodeId> = if ast[value].ty == Type::SequenceExpression {
            ast.children(value, Prop::Items).collect()
        } else {
            vec![value]
        };
        kinds.extend(items.into_iter().filter_map(|item| enumeration_value(ast, item)));
    }
    kinds
}

/// A requirement's status, `@StatusInfo { status = StatusKind::tbr; }`, as written
/// without the enumeration's name: `tbr`.
fn status(ast: &Ast, element: NodeId) -> Option<String> {
    metadata_values(ast, element, "StatusInfo", "status").into_iter().find_map(|value| enumeration_value(ast, value))
}

/// The value an expression names, without what qualifies it: `StatusKind::tbr` is `tbr`.
fn enumeration_value(ast: &Ast, value: NodeId) -> Option<String> {
    if ast[value].ty != Type::FeatureReferenceExpression {
        return None;
    }
    ast.text(value, Prop::Name).and_then(|name| name.rsplit("::").next()).map(String::from)
}

/// The values given to `feature` in each metadata of the definition `definition`
/// that an element holds, `@Rationale { text = "..."; }`. A definition is matched by
/// its last name, since the library is not loaded.
fn metadata_values(ast: &Ast, element: NodeId, definition: &str, feature: &str) -> Vec<NodeId> {
    let held = ast.children(element, Prop::Members).chain(ast.children(element, Prop::Annotations));
    let metadata = held.filter(|node| {
        ast[*node].ty == Type::MetadataUsage
            && ast.text(*node, Prop::Type).is_some_and(|ty| ty.rsplit("::").next() == Some(definition))
    });
    let values = metadata.filter_map(|metadata| {
        let given = ast.children(metadata, Prop::Members).find(|member| {
            ast.text(*member, Prop::Name) == Some(feature) || ast.texts(*member, Prop::Redefines).any(|r| r == feature)
        })?;
        ast.child(given, Prop::Value)
    });
    values.collect()
}

/// The requirement nearest above `requirement`, it included, that `satisfied` has.
pub fn covering<T>(ast: &Ast, requirement: NodeId, satisfied: &HashMap<NodeId, T>) -> Option<NodeId> {
    std::iter::successors(Some(requirement), |node| ast[*node].parent)
        .take_while(|node| is_requirement(ast, *node))
        .find(|node| satisfied.contains_key(node))
}

/// What a chain, `machine.heater`, names: what its last segment resolved to.
pub fn chain_target(ast: &Ast, end: NodeId) -> Option<NodeId> {
    ast.references_of(end, Prop::Segments).last().and_then(|segment| ast.reference_target(*segment))
}

/// A chain as written: `Physical::machine.heater`.
pub fn written_chain(ast: &Ast, end: NodeId) -> String {
    ast.texts(end, Prop::Segments).collect::<Vec<_>>().join(".")
}

/// The bodies of an element's own `doc` comments, each as its paragraphs.
pub fn documentation(ast: &Ast, element: NodeId) -> Vec<String> {
    ast.children(element, Prop::Annotations)
        .filter(|annotation| ast[*annotation].ty == Type::Documentation)
        .filter_map(|doc| ast.text(doc, Prop::Body))
        .flat_map(comment_paragraphs)
        .collect()
}

/// A comment's body as text: without its `/*` and `*/`, each line without the
/// spaces and the `*` it starts with, and its lines joined into paragraphs at each
/// empty line.
pub fn comment_paragraphs(body: &str) -> Vec<String> {
    let inner = body.strip_prefix("/*").unwrap_or(body);
    let inner = inner.strip_suffix("*/").unwrap_or(inner);
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in inner.lines() {
        let line = line.trim();
        let line = line.strip_prefix('*').map_or(line, str::trim_start);
        if line.is_empty() {
            if !current.is_empty() {
                paragraphs.push(current.join(" "));
                current.clear();
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        paragraphs.push(current.join(" "));
    }
    paragraphs
}

/// The text of each `Rationale` an element holds, `@Rationale { text = "..."; }`,
/// as the standard library's ModelingMetadata defines it. Matched by its last name,
/// since the library is not loaded.
fn rationale(ast: &Ast, element: NodeId) -> Vec<String> {
    let values = metadata_values(ast, element, "Rationale", "text").into_iter();
    let literals = values.filter(|value| ast[*value].ty == Type::LiteralExpression);
    literals.filter_map(|value| ast.text(value, Prop::Value).map(String::from)).collect()
}
