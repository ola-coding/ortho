//! What a model reports once linked. Most of it is names that resolve to nothing,
//! and ortho does not load the standard library, so some references name nothing it
//! has and are not errors: see `may_name_nothing`.
//!
//! The rest keeps a model ortho accepts a valid SysML v2 model, where the grammar
//! alone cannot. A reserved word as a name needs no check here: the grammar's
//! keywords include them all, so it does not parse.
use super::ast::{Ast, NodeId, Prop, Type};
use super::scope::Logged;
use super::workspace::{Diagnostic, Severity};
use crate::diagrams::requirements::{
    chain_target, covering, derivation_role, has_verification_case, is_derivation, is_derivation_end, is_verify,
    satisfactions, tabled_requirements, verifications, written_chain,
};
use crate::diagrams::use_case::drawn_use_cases;
use crate::model::graph::effective_name;
use crate::model::library::{BASES, LIBRARY, LibraryPackage};
use crate::model::packages::{collect_packages, exposed_members};
use crate::model::verdict::{Outcome, verdicts};
use crate::model::views::{
    DiagramKind, declared_views, diagram_kind, exposed_elements, is_deployment_allocation, is_requirement,
    is_sub_function, why_undrawable,
};
use std::collections::{HashMap, HashSet};

/// A problem's code, and the standard's name for the rule when it has one.
type Code = (&'static str, Option<&'static str>);

/// What a model leaves undone across its files, found once for the whole model and
/// reported by each file where it is. A function and what performs it, or a tree
/// and the use case it refines, may be in different files.
pub struct Gaps {
    unperformed: HashSet<NodeId>,
    unrefined: HashSet<NodeId>,
    unrefined_use_cases: HashSet<NodeId>,
    /// `allocate` ends, the software's or the host's, that no other view draws.
    foreign_software: HashSet<NodeId>,
    foreign_hosts: HashSet<NodeId>,
    /// Software that no deployment view allocates to a host.
    unhosted: HashSet<NodeId>,
    /// Requirements a table lists that nothing satisfies.
    unsatisfied: HashSet<NodeId>,
    /// Requirements a table lists that no verification case verifies.
    unverified: HashSet<NodeId>,
    /// Requirements a table lists without an ID, and those with the ID of one before them.
    without_id: HashSet<NodeId>,
    same_id: HashMap<NodeId, NodeId>,
    /// Each `satisfy` whose satisfier is not the requirement's subject, with the subject's type.
    not_subject: HashMap<NodeId, NodeId>,
    /// Expressions whose units do not agree, and what is wrong.
    wrong_units: HashMap<NodeId, String>,
    /// Each `satisfy` of a requirement that the model's numbers do not meet, with the
    /// requirement, or one nested in it, and the figures.
    not_met: HashMap<NodeId, Vec<(NodeId, String)>>,
}

impl Gaps {
    pub fn of(ast: &Ast, roots: &[NodeId]) -> Gaps {
        let (foreign_software, foreign_hosts) = foreign_allocation_ends(ast, roots);
        let (without_id, same_id) = unidentified_requirements(ast, roots);
        Gaps {
            unperformed: unperformed_functions(ast, roots),
            unrefined: unrefined_trees(ast, roots),
            unrefined_use_cases: unrefined_use_cases(ast, roots),
            foreign_software,
            foreign_hosts,
            unhosted: unhosted_software(ast, roots),
            unsatisfied: unsatisfied_requirements(ast, roots),
            unverified: unverified_requirements(ast, roots),
            without_id,
            same_id,
            not_subject: satisfiers_not_subject(ast, roots),
            wrong_units: crate::model::evaluate::wrong_units(ast, roots),
            not_met: requirements_not_met(ast, roots),
        }
    }
}

/// What one file reports: its unresolved references, then each node's checks,
/// with the model's `gaps` among them.
pub fn validate(ast: &Ast, root: NodeId, _text: &str, log: &[Logged], gaps: &Gaps) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for logged in log {
        if let Some(message) = &logged.error
            && !may_name_nothing(ast, logged)
        {
            let offset = ast[logged.reference.node].fields[logged.reference.field as usize].offset as usize;
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "unresolved-name",
                rule: None,
                offset,
                message: message.clone(),
            });
        }
    }
    for node in ast.with_all_contents(root) {
        if gaps.foreign_software.contains(&node) {
            let problem = "is not a module the implementation view draws";
            warn_foreign_end(ast, node, problem, "allocated-module-not-drawn", &mut diagnostics);
        }
        if gaps.unhosted.contains(&node) {
            warn_unhosted(ast, node, &mut diagnostics);
        }
        if gaps.foreign_hosts.contains(&node) {
            let problem = "is not a part the physical view draws";
            warn_foreign_end(ast, node, problem, "allocated-part-not-drawn", &mut diagnostics);
        }
        if gaps.unperformed.contains(&node) {
            warn_unperformed(ast, node, &mut diagnostics);
        }
        if gaps.unrefined.contains(&node) {
            warn_unrefined(ast, node, &mut diagnostics);
        }
        if gaps.unrefined_use_cases.contains(&node) {
            warn_unrefined_use_case(ast, node, &mut diagnostics);
        }
        if gaps.unsatisfied.contains(&node) {
            warn_unsatisfied(ast, node, &mut diagnostics);
        }
        if gaps.unverified.contains(&node) {
            warn_unverified(ast, node, &mut diagnostics);
        }
        if gaps.without_id.contains(&node) {
            warn_without_id(ast, node, &mut diagnostics);
        }
        if let Some(first) = gaps.same_id.get(&node) {
            warn_same_id(ast, node, *first, &mut diagnostics);
        }
        if let Some(subject) = gaps.not_subject.get(&node) {
            warn_not_subject(ast, node, *subject, &mut diagnostics);
        }
        for (requirement, figures) in gaps.not_met.get(&node).into_iter().flatten() {
            warn_not_met(ast, node, *requirement, figures, &mut diagnostics);
        }
        if let Some(message) = gaps.wrong_units.get(&node) {
            diagnostics.push(Diagnostic {
                code: "wrong-unit",
                rule: None,
                severity: Severity::Warning,
                offset: ast[node].offset as usize,
                message: message.clone(),
            });
        }
        match ast[node].ty {
            Type::ConnectorEnd if !is_unchecked_end_reference(ast, node) => {
                check_end_starts_at_accessible_feature(ast, node, &mut diagnostics)
            }
            Type::PackageDecl => check_package_not_named_after_library(ast, node, &mut diagnostics),
            Type::PerformUsage => check_perform_target(ast, node, &mut diagnostics),
            Type::SatisfyUsage => check_satisfied_requirement(ast, node, &mut diagnostics),
            Type::OtherUsage if is_verify(ast, node) => check_verified_requirement(ast, node, &mut diagnostics),
            _ if is_derivation(ast, node) => check_derivation(ast, node, &mut diagnostics),
            Type::UseCaseDef | Type::UseCaseUsage => check_subject_before_actors(ast, node, &mut diagnostics),
            Type::PartUsage | Type::ActorUsage => check_typed_by_part_definition(ast, node, &mut diagnostics),
            _ => {}
        }
    }
    diagnostics
}

/// Where a property's first value starts, or else the node.
fn offset_of(ast: &Ast, node: NodeId, prop: Prop) -> usize {
    let field = ast[node].fields.iter().find(|field| field.prop == prop);
    field.map_or(ast[node].offset, |field| field.offset) as usize
}

/// A top-level package named after a standard library package hides it, and which
/// of the two a reference finds depends on the tool. ortho finds the model's; OMG's
/// pilot implementation finds the library's when the reference is in the same file.
/// So the model renders here and may fail elsewhere, which is worth a warning but no
/// reason to stop.
fn check_package_not_named_after_library(ast: &Ast, package: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let top_level = ast[package].parent.is_some_and(|parent| ast[parent].ty == Type::Model);
    let Some(name) = ast.text(package, Prop::Name) else {
        return;
    };
    if top_level && !ast.flag(package, Prop::IsLibrary) && !name.is_empty() && library_package(name).is_some() {
        diagnostics.push(Diagnostic {
            code: "library-package-name",
            rule: None,
            severity: Severity::Warning,
            offset: offset_of(ast, package, Prop::Name),
            message: format!(
                "Package '{name}' has the name of a standard library package and hides it, and other tools may find the library's instead. Rename it."
            ),
        });
    }
}

/// A qualified name may walk through packages only. `Hardware::CoffeeMachine::controller`
/// names a feature through the definition that owns it, which SysML v2 rejects: the
/// chain has to start at a usage and continue with dots, as in `Hardware::machine.controller`.
fn check_end_starts_at_accessible_feature(ast: &Ast, end: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let Some(first) = ast.references_of(end, Prop::Segments).first().copied() else {
        return;
    };
    let text = ast.reference_text(first);
    if let Some(target) = ast.reference_target(first)
        && text.contains("::")
        && ast[target].parent.is_none_or(|owner| ast[owner].ty != Type::PackageDecl)
    {
        diagnostics.push(Diagnostic {
            code: "feature-through-owner",
            rule: None,
            severity: Severity::Error,
            offset: offset_of(ast, end, Prop::Segments),
            message: format!("'{text}' names a feature through its owner. Start at a usage and continue with dots."),
        });
    }
}

/// The subject is a use case's first parameter and its actors follow, so a use case
/// that declares an actor has to declare its subject before it, even when its
/// definition already has one. A secondary actor, added on a single use case,
/// therefore comes with that use case's own `subject` line.
fn check_subject_before_actors(ast: &Ast, use_case: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let first =
        ast.children(use_case, Prop::Members).find(|m| matches!(ast[*m].ty, Type::SubjectUsage | Type::ActorUsage));
    if let Some(first) = first
        && ast[first].ty == Type::ActorUsage
    {
        // The standard's constraint, a use case being a case.
        let subject_rule = if ast[use_case].ty == Type::UseCaseDef {
            "validateCaseDefinitionSubjectParameterPosition"
        } else {
            "validateCaseUsageSubjectParameterPosition"
        };
        let named = match effective_name(ast, use_case) {
            Some(name) => format!("the subject of '{name}'"),
            None => "the use case's subject".to_string(),
        };
        diagnostics.push(Diagnostic {
            code: "subject-first",
            rule: Some(subject_rule),
            severity: Severity::Error,
            offset: ast[first].offset as usize,
            message: format!("Declare {named} before its actors: the subject is a use case's first parameter."),
        });
    }
}

/// `perform` names something its owner can carry out: an action of the function
/// tree, a use case, or other behaviour such as a calculation or a verification
/// case. A part, a port or an attribute is structure, not behaviour. The chain is
/// otherwise the same as any connector end, so it is checked there.
fn check_perform_target(ast: &Ast, perform: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let Some(target) = ast.child(perform, Prop::Target) else {
        return;
    };
    let segments = ast.references_of(target, Prop::Segments);
    if let Some(found) = segments.last().and_then(|segment| ast.reference_target(*segment))
        && is_structure(ast, found)
    {
        let written: Vec<&str> = segments.iter().map(|segment| ast.reference_text(*segment)).collect();
        diagnostics.push(Diagnostic {
            code: "perform-target",
            rule: Some("validatePerformActionUsageReference"),
            severity: Severity::Error,
            offset: offset_of(ast, perform, Prop::Target),
            message: format!("'{}' is not an action or a use case, so it cannot be performed.", written.join(".")),
        });
    }
}

/// `satisfy` names a requirement: a requirement usage, or one of its kinds, a
/// concern or a viewpoint, or a requirement a `satisfy requirement` declares.
fn check_satisfied_requirement(ast: &Ast, satisfy: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    check_names_requirement(
        ast,
        satisfy,
        "satisfied",
        ("satisfy-target", Some("validateSatisfyRequirementUsageReference")),
        diagnostics,
    );
}

/// A `verify` names a requirement too: the standard's `verify r;` is a requirement
/// verification, whose `r` subsets a requirement.
fn check_verified_requirement(ast: &Ast, verify: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    check_names_requirement(ast, verify, "verified", ("verify-target", None), diagnostics);
}

/// A derivation, as the standard library's DerivationConnections defines it: each
/// of its ends is a requirement, which `end #original ::> name;` names; it has one
/// original requirement and one or more derived from it; and the original is none of
/// those derived from it. A derivation typed by a derivation def of the model has
/// that def's ends, which its own ends redefine, so only what they name is checked.
fn check_derivation(ast: &Ast, connection: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let ends: Vec<NodeId> =
        ast.children(connection, Prop::Members).filter(|member| ast.flag(*member, Prop::IsEnd)).collect();
    for end in &ends {
        let (done, code) = ("an end of a derivation", ("derivation-end-not-requirement", None));
        check_names_requirement_by(ast, *end, Prop::Referenced, done, code, diagnostics);
    }
    let typed_by_model = ast[connection].ty == Type::ConnectionUsage
        && ast.target(connection, Prop::Type).is_some()
        && ast.text(connection, Prop::Type).is_none_or(|ty| ty.rsplit("::").next() != Some("Derivation"));
    if typed_by_model {
        return;
    }
    let originals: Vec<NodeId> = ends.iter().copied().filter(|end| derivation_role(ast, *end, "original")).collect();
    let derived: Vec<NodeId> = ends.iter().copied().filter(|end| derivation_role(ast, *end, "derive")).collect();
    let offset = ast[connection].offset as usize;
    let mut problem = |code: &'static str, rule: Option<&'static str>, message: String| {
        diagnostics.push(Diagnostic { severity: Severity::Error, code, rule, offset, message });
    };
    if originals.len() != 1 {
        problem(
            "derivation-one-original",
            None,
            format!(
                "A derivation has one original requirement, its end tagged #original, but this one has {}.",
                originals.len()
            ),
        );
    }
    if derived.is_empty() {
        problem("derivation-none-derived", None, "A derivation has one or more requirements derived from the original, its ends tagged #derive, but this one has none.".to_string());
    }
    let named = |end: NodeId| ast.child(end, Prop::Referenced).and_then(|reference| chain_target(ast, reference));
    if let Some(original) = originals.first().and_then(|end| named(*end))
        && derived.iter().any(|end| named(*end) == Some(original))
    {
        let name = effective_name(ast, original).unwrap_or("The original requirement");
        // The standard library's own name for the rule, in DerivationConnections.
        problem(
            "derivation-original-derived",
            Some("originalNotDerived"),
            format!("'{name}' is the original requirement of this derivation, so it cannot be derived in it too."),
        );
    }
}

/// A reference an end keeps of what it references, `end ::> a.b;`, is checked only
/// where an end has to resolve: in a derivation.
fn is_unchecked_end_reference(ast: &Ast, reference: NodeId) -> bool {
    ast[reference]
        .parent
        .is_some_and(|end| ast.child(end, Prop::Referenced) == Some(reference) && !is_derivation_end(ast, end))
}

fn check_names_requirement(ast: &Ast, usage: NodeId, done: &str, code: Code, diagnostics: &mut Vec<Diagnostic>) {
    check_names_requirement_by(ast, usage, Prop::Requirement, done, code, diagnostics);
}

fn check_names_requirement_by(
    ast: &Ast,
    usage: NodeId,
    prop: Prop,
    done: &str,
    code: Code,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(end) = ast.child(usage, prop) else {
        return;
    };
    let Some(found) = chain_target(ast, end) else {
        return;
    };
    let is_requirement = match ast[found].ty {
        Type::OtherUsage => {
            matches!(ast.text(found, Prop::Kind), Some("requirement" | "concern" | "viewpoint" | "verify"))
        }
        Type::SatisfyUsage | Type::DefaultUsage => true,
        _ => false,
    };
    if !is_requirement {
        diagnostics.push(Diagnostic {
            code: code.0,
            rule: code.1,
            severity: Severity::Error,
            offset: offset_of(ast, usage, prop),
            message: format!("'{}' is not a requirement, so it cannot be {done}.", written_chain(ast, end)),
        });
    }
}

/// A part is typed by a part definition: the standard requires one among its
/// definitions (`validatePartUsagePartDefinition`), and an actor is a part. A part
/// definition's own kinds count, interfaces, connections, allocations, views and
/// renderings among them. So does an item definition, which a part definition
/// specializes, and a metadata definition, one kind of it: OMG's own examples
/// type parts by one, and ortho loads every one of them. What is caught is a part
/// typed by behaviour or data, an action or an attribute definition, say. Only a
/// part with one type, written as a reference, is
/// checked: further types are kept as written, and one of them may be the part
/// definition. A port, an action or a use case already resolves only to its own
/// kind of definition.
fn check_typed_by_part_definition(ast: &Ast, part: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    if ast.texts(part, Prop::Types).next().is_some() {
        return;
    }
    let Some(definition) = ast.target(part, Prop::Type).filter(|definition| ast[*definition].ty.is_definition()) else {
        return;
    };
    let kind = match ast[definition].ty {
        Type::PartDef | Type::InterfaceDef => return,
        Type::OtherDefinition => match ast.text(definition, Prop::Kind) {
            Some("connection" | "allocation" | "view" | "rendering" | "item" | "metadata") | None => return,
            Some(kind) => kind,
        },
        Type::ActionDef => "action",
        Type::UseCaseDef => "use case",
        Type::PortDef => "port",
        Type::AttributeDef => "attribute",
        _ => return,
    };
    let usage = if ast[part].ty == Type::ActorUsage { "An actor" } else { "A part" };
    let name = ast.text(definition, Prop::Name).unwrap_or("");
    diagnostics.push(Diagnostic {
        code: "part-type",
        rule: Some("validatePartUsagePartDefinition"),
        severity: Severity::Error,
        offset: offset_of(ast, part, Prop::Type),
        message: format!("'{name}' is {} {kind} definition. {usage} is typed by a part definition.", article(kind)),
    });
}

fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o']) { "an" } else { "a" }
}

fn is_structure(ast: &Ast, node: NodeId) -> bool {
    use Type::*;
    matches!(ast[node].ty, PartUsage | PortUsage | AttributeUsage | ActorUsage | SubjectUsage | ConnectionUsage)
        || (ast[node].ty == OtherUsage && matches!(ast.text(node, Prop::Kind), Some("item" | "occurrence" | "enum")))
}

/// The functions in scope that no part or module of the solution performs.
///
/// A logical view and a solution view, an implementation or physical one, have to
/// agree: once a model declares both, every function at the bottom of a tree a
/// logical view draws needs a module the implementation view draws, or a part the
/// physical view draws, to perform it. A model without a solution view is not
/// warned of, as `perform` is optional; neither is one without a logical view, such
/// as a cloud solution drawn as an implementation view alone. In a model with a use
/// case view, only a tree that refines a use case, at its top or in one of its
/// branches, is in scope, so a catalogue of functions needs no solution until a
/// use case asks for it.
///
/// Performing a function performs everything under it, and performing a typed
/// action, `perform beverage;`, performs its definition's tree. A typed action
/// inside a tree stands for its definition's tree, which is checked where a view
/// draws it.
fn unperformed_functions(ast: &Ast, roots: &[NodeId]) -> HashSet<NodeId> {
    if !has_view(ast, roots, &[DiagramKind::Implementation, DiagramKind::Physical]) {
        return HashSet::new();
    }
    let owners = solution_owners(ast, roots);
    let scoped_by_use_cases = has_view(ast, roots, &[DiagramKind::UseCase]);
    let refined = refined_trees(ast, roots);
    let mut seen = HashSet::new();
    let mut leaves = Vec::new();
    for view in views_of(ast, roots, DiagramKind::Logical) {
        for member in exposed_members(ast, &exposed_elements(ast, view)) {
            if is_function(ast, member) && (!scoped_by_use_cases || refined.contains(&top_of_tree(ast, member))) {
                collect_leaves(ast, member, &mut seen, &mut leaves);
            }
        }
    }
    let mut performed = HashSet::new();
    for perform in roots.iter().flat_map(|root| ast.with_all_contents(*root)) {
        if ast[perform].ty != Type::PerformUsage || !ast[perform].parent.is_some_and(|owner| owners.contains(&owner)) {
            continue;
        }
        let last = ast.child(perform, Prop::Target).and_then(|end| ast.references_of(end, Prop::Segments).pop());
        if let Some(function) = last.and_then(|segment| ast.reference_target(segment)) {
            performed.insert(function);
            performed.extend(ast.target(function, Prop::Type));
        }
    }
    let is_performed = |leaf: &NodeId| {
        std::iter::successors(Some(*leaf), |node| ast[*node].parent).any(|node| performed.contains(&node))
    };
    leaves.into_iter().filter(|leaf| !is_performed(leaf)).collect()
}

/// What may perform a function: the modules an implementation view draws, the part
/// definitions in the packages it exposes, and the parts a physical view draws, with
/// their definitions and what those specialize, whose performs the parts list too.
fn solution_owners(ast: &Ast, roots: &[NodeId]) -> HashSet<NodeId> {
    let mut owners = implementation_modules(ast, roots);
    owners.extend(physical_parts(ast, roots));
    owners
}

/// The modules the implementation views draw: the part definitions in the packages
/// they expose, nested packages' included.
fn implementation_modules(ast: &Ast, roots: &[NodeId]) -> HashSet<NodeId> {
    let mut modules = HashSet::new();
    for view in views_of(ast, roots, DiagramKind::Implementation) {
        let exposed = exposed_elements(ast, view);
        let packages: Vec<NodeId> =
            exposed.into_iter().filter(|element| ast[*element].ty == Type::PackageDecl).collect();
        for package in collect_packages(ast, &packages) {
            modules.extend(ast.children(package, Prop::Members).filter(|member| ast[*member].ty == Type::PartDef));
        }
    }
    modules
}

/// The parts the physical views draw, with their definitions and what those specialize.
fn physical_parts(ast: &Ast, roots: &[NodeId]) -> HashSet<NodeId> {
    let mut parts = HashSet::new();
    for view in views_of(ast, roots, DiagramKind::Physical) {
        for part in exposed_elements(ast, view) {
            drawn_parts(ast, part, &mut parts);
        }
    }
    parts
}

/// The `allocate` ends of the deployment views that no other view draws: software
/// that is not a usage of a module the implementation view draws, and hosts that
/// are not parts the physical view draws. A deployment view maps the other two onto
/// each other and adds nothing of its own; an end is checked only once the model
/// declares the view it comes from.
fn foreign_allocation_ends(ast: &Ast, roots: &[NodeId]) -> (HashSet<NodeId>, HashSet<NodeId>) {
    let (mut software, mut hosts) = (HashSet::new(), HashSet::new());
    let deployments = views_of(ast, roots, DiagramKind::Deployment);
    if deployments.is_empty() {
        return (software, hosts);
    }
    let modules = has_view(ast, roots, &[DiagramKind::Implementation]).then(|| implementation_modules(ast, roots));
    let parts = has_view(ast, roots, &[DiagramKind::Physical]).then(|| physical_parts(ast, roots));
    let named =
        |end: NodeId| ast.references_of(end, Prop::Segments).pop().and_then(|segment| ast.reference_target(segment));
    let allocations = deployments
        .into_iter()
        .flat_map(|view| exposed_elements(ast, view))
        .flat_map(|element| ast.with_all_contents(element))
        .filter(|node| is_deployment_allocation(ast, *node));
    for allocation in allocations {
        if let (Some(modules), Some(end)) = (&modules, ast.child(allocation, Prop::Source))
            && let Some(usage) = named(end)
            && !ast.target(usage, Prop::Type).is_some_and(|module| modules.contains(&module))
        {
            software.insert(end);
        }
        if let (Some(parts), Some(end)) = (&parts, ast.child(allocation, Prop::Target))
            && let Some(mut host) = named(end)
        {
            // A port stands for the part it is on.
            if ast[host].ty == Type::PortUsage {
                host = ast[host].parent.unwrap_or(host);
            }
            if !parts.contains(&host) {
                hosts.insert(end);
            }
        }
    }
    (software, hosts)
}

/// The software that runs on no host: once a model declares a deployment view and
/// an implementation view, every usage of a module the implementation view draws,
/// in the tree of deployable parts a package declares, `part sw { part
/// recipeEngine : RecipeEngine; }`, is allocated to a host. A module used inside
/// another module runs where that one does, so it is not one of them.
fn unhosted_software(ast: &Ast, roots: &[NodeId]) -> HashSet<NodeId> {
    let deployments = views_of(ast, roots, DiagramKind::Deployment);
    if deployments.is_empty() {
        return HashSet::new();
    }
    // Without an implementation view there are no modules, so no software either.
    let modules = implementation_modules(ast, roots);
    let in_package = |node: NodeId| ast[node].parent.is_some_and(|owner| ast[owner].ty == Type::PackageDecl);
    let deployable = |usage: NodeId| {
        ast[usage].ty == Type::PartUsage
            && ast.target(usage, Prop::Type).is_some_and(|module| modules.contains(&module))
            && (in_package(usage)
                || ast[usage].parent.is_some_and(|owner| ast[owner].ty == Type::PartUsage && in_package(owner)))
    };
    let allocated: HashSet<NodeId> = deployments
        .into_iter()
        .flat_map(|view| exposed_elements(ast, view))
        .flat_map(|element| ast.with_all_contents(element))
        .filter(|node| is_deployment_allocation(ast, *node))
        .filter_map(|allocation| ast.child(allocation, Prop::Source))
        .filter_map(|end| ast.references_of(end, Prop::Segments).pop())
        .filter_map(|segment| ast.reference_target(segment))
        .collect();
    let all = roots.iter().flat_map(|root| ast.with_all_contents(*root));
    all.filter(|usage| deployable(*usage) && !allocated.contains(usage)).collect()
}

fn warn_unhosted(ast: &Ast, software: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let named = effective_name(ast, software).map_or("This software".to_string(), |name| format!("'{name}'"));
    diagnostics.push(Diagnostic {
        code: "unhosted-software",
        rule: None,
        severity: Severity::Warning,
        offset: offset_of(ast, software, Prop::Name),
        message: format!(
            "{named} runs on no host: no deployment view allocates it. Allocate it to the part of the physical view that runs it."
        ),
    });
}

fn warn_foreign_end(ast: &Ast, end: NodeId, problem: &str, code: &'static str, diagnostics: &mut Vec<Diagnostic>) {
    let written: Vec<&str> = ast.texts(end, Prop::Segments).collect();
    diagnostics.push(Diagnostic {
        code,
        rule: None,
        severity: Severity::Warning,
        offset: ast[end].offset as usize,
        message: format!(
            "'{}' {problem}. A deployment view allocates what the other views draw, and adds nothing of its own.",
            written.join(".")
        ),
    });
}

/// A part, its definition and what that specializes, and the parts nested in them.
fn drawn_parts(ast: &Ast, part: NodeId, owners: &mut HashSet<NodeId>) {
    if !owners.insert(part) {
        return;
    }
    let mut definitions = Vec::new();
    let mut next: Vec<NodeId> = ast.target(part, Prop::Type).into_iter().collect();
    while let Some(definition) = next.pop() {
        if owners.insert(definition) {
            definitions.push(definition);
            next.extend(
                ast.references_of(definition, Prop::Supertypes).into_iter().filter_map(|s| ast.reference_target(s)),
            );
        }
    }
    let nested: Vec<NodeId> = std::iter::once(part)
        .chain(definitions)
        .flat_map(|owner| ast.children(owner, Prop::Members))
        .filter(|member| ast[*member].ty == Type::PartUsage)
        .collect();
    for child in nested {
        drawn_parts(ast, child, owners);
    }
}

/// The functions with none under them, from `function` down, each once.
fn collect_leaves(ast: &Ast, function: NodeId, seen: &mut HashSet<NodeId>, leaves: &mut Vec<NodeId>) {
    if !seen.insert(function) {
        return;
    }
    let children: Vec<NodeId> =
        ast.children(function, Prop::Members).filter(|member| ast[*member].ty == Type::ActionUsage).collect();
    if children.is_empty() {
        if is_function(ast, function) {
            leaves.push(function);
        }
        return;
    }
    for child in children {
        collect_leaves(ast, child, seen, leaves);
    }
}

fn warn_unperformed(ast: &Ast, function: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let named = effective_name(ast, function).map_or("this function".to_string(), |name| format!("'{name}'"));
    diagnostics.push(Diagnostic {
        code: "unperformed-function",
        rule: None,
        severity: Severity::Warning,
        offset: offset_of(ast, function, Prop::Name),
        message: format!(
            "No part or module of the implementation or physical view performs {named}. Perform it, or a function above it, in the one that realizes it."
        ),
    });
}

/// The function trees that refine no use case, though a logical view draws them
/// beside use cases.
///
/// A refinement is optional, but a logical view that shows use cases is there to
/// tie its trees to them. Asked to fix an error, an agent may delete the
/// refinement it points at, and the view would then draw as if complete, the tree
/// without its arrow up to its use case. A tree is named by the function at its
/// top, also where a view draws one of its branches; a dependency from a typed
/// action, `beverage : MakeBeverage`, refines its definition's tree, and one from
/// a branch refines the tree it is in.
fn unrefined_trees(ast: &Ast, roots: &[NodeId]) -> HashSet<NodeId> {
    let mut drawn = Vec::new();
    for view in views_of(ast, roots, DiagramKind::Logical) {
        let members = exposed_members(ast, &exposed_elements(ast, view));
        if members.iter().any(|member| is_use_case(ast, *member)) {
            drawn.extend(members.into_iter().filter(|member| is_function(ast, *member)).map(|f| top_of_tree(ast, f)));
        }
    }
    let refined = refined_trees(ast, roots);
    drawn.into_iter().filter(|tree| !refined.contains(tree)).collect()
}

/// The use cases of the model that no function refines: the other end of
/// `unrefined_trees`, checked across the model rather than on one view.
///
/// Once a model has both a use case view and a logical view, each use case the
/// use case view draws needs a function tree, or a branch of one, that details it,
/// wherever the `#refinement` is written and whether or not a logical view draws
/// the use case too. A model with only one of the two views is not warned of: the
/// other half is missing, not wrong. A use case a logical view draws beside its
/// trees is checked as well. A refinement of a use case def refines every use case
/// of that kind; one of the use case that includes another does not refine the
/// included one, which is a use case of its own.
fn unrefined_use_cases(ast: &Ast, roots: &[NodeId]) -> HashSet<NodeId> {
    let logical = views_of(ast, roots, DiagramKind::Logical);
    if logical.is_empty() {
        return HashSet::new();
    }
    let mut checked = Vec::new();
    for view in views_of(ast, roots, DiagramKind::UseCase) {
        checked.extend(drawn_use_cases(ast, &exposed_elements(ast, view)));
    }
    // A logical view always draws a tree: one that exposes none is a use case view.
    for view in logical {
        let members = exposed_members(ast, &exposed_elements(ast, view));
        checked.extend(members.into_iter().filter(|member| is_use_case(ast, *member)));
    }
    let refined: HashSet<NodeId> = refinements(ast, roots).into_iter().map(|(_, use_case)| use_case).collect();
    let is_refined = |use_case: &NodeId| {
        refined.contains(use_case) || ast.target(*use_case, Prop::Type).is_some_and(|kind| refined.contains(&kind))
    };
    checked.into_iter().filter(|use_case| !is_refined(use_case)).collect()
}

fn warn_unrefined_use_case(ast: &Ast, use_case: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let named = effective_name(ast, use_case).map_or("this use case".to_string(), |name| format!("'{name}'"));
    diagnostics.push(Diagnostic {
        code: "unrefined-use-case",
        rule: None,
        severity: Severity::Warning,
        offset: offset_of(ast, use_case, Prop::Name),
        message: format!(
            "No function of the logical view refines {named}. Add a #refinement dependency to it from the function tree, or the branch of one, that details it."
        ),
    });
}

/// Each dependency from a function to a use case, as the pair it joins.
fn refinements(ast: &Ast, roots: &[NodeId]) -> Vec<(NodeId, NodeId)> {
    let is_function = |node: NodeId| matches!(ast[node].ty, Type::ActionDef | Type::ActionUsage);
    let mut pairs = Vec::new();
    for dependency in roots.iter().flat_map(|root| ast.with_all_contents(*root)) {
        if ast[dependency].ty != Type::Dependency {
            continue;
        }
        let ends = |prop: Prop| -> Vec<NodeId> {
            ast.references_of(dependency, prop).into_iter().filter_map(|end| ast.reference_target(end)).collect()
        };
        let suppliers: Vec<NodeId> = ends(Prop::Suppliers).into_iter().filter(|s| is_use_case(ast, *s)).collect();
        for client in ends(Prop::Clients).into_iter().filter(|client| is_function(*client)) {
            pairs.extend(suppliers.iter().map(|use_case| (client, *use_case)));
        }
    }
    pairs
}

/// The trees that refine a use case: each function a refinement starts at, for a
/// typed action its definition too, and the tree each of those is in.
fn refined_trees(ast: &Ast, roots: &[NodeId]) -> HashSet<NodeId> {
    let mut refined = HashSet::new();
    for (client, _) in refinements(ast, roots) {
        refined.insert(client);
        refined.insert(top_of_tree(ast, client));
        refined.extend(ast.target(client, Prop::Type));
    }
    refined
}

fn is_use_case(ast: &Ast, node: NodeId) -> bool {
    matches!(ast[node].ty, Type::UseCaseDef | Type::UseCaseUsage)
}

/// The function at the top of the tree `function` is in.
fn top_of_tree(ast: &Ast, function: NodeId) -> NodeId {
    let mut top = function;
    while let Some(parent) =
        ast[top].parent.filter(|parent| matches!(ast[*parent].ty, Type::ActionDef | Type::ActionUsage))
    {
        top = parent;
    }
    top
}

fn warn_unrefined(ast: &Ast, tree: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let named = effective_name(ast, tree).map_or("This tree".to_string(), |name| format!("'{name}'"));
    diagnostics.push(Diagnostic {
        code: "unrefined-function-tree",
        rule: None,
        severity: Severity::Warning,
        offset: offset_of(ast, tree, Prop::Name),
        message: format!(
            "{named} refines no use case, though a logical view draws it beside use cases. Add a #refinement dependency from it to the use case it details."
        ),
    });
}

/// The requirements a table lists that nothing satisfies.
///
/// Once a model has a solution view, an implementation or physical one, each
/// requirement a GridView lists needs a part or module that satisfies it. A model
/// without one is not warned of: its requirements wait for a solution. Satisfying a
/// requirement satisfies those nested in it, which are its subrequirements.
fn unsatisfied_requirements(ast: &Ast, roots: &[NodeId]) -> HashSet<NodeId> {
    if !has_view(ast, roots, &[DiagramKind::Implementation, DiagramKind::Physical]) {
        return HashSet::new();
    }
    let satisfied = satisfactions(ast, roots);
    let tabled = all_tabled_requirements(ast, roots);
    tabled.into_iter().filter(|requirement| covering(ast, *requirement, &satisfied).is_none()).collect()
}

/// The requirements a table lists that no verification case verifies.
///
/// Once a model has a verification case, each requirement a GridView lists needs one
/// whose objective names it with `verify`. A model without one is not warned of: its
/// verification is not planned yet. Unlike satisfying, verifying a requirement does
/// not verify those nested in it, as each states a figure of its own to show.
fn unverified_requirements(ast: &Ast, roots: &[NodeId]) -> HashSet<NodeId> {
    if !has_verification_case(ast, roots) {
        return HashSet::new();
    }
    let verified = verifications(ast, roots);
    let tabled = all_tabled_requirements(ast, roots);
    tabled.into_iter().filter(|requirement| !verified.contains_key(requirement)).collect()
}

/// The requirements the tables list, each once, in the order the tables list them.
fn all_tabled_requirements(ast: &Ast, roots: &[NodeId]) -> Vec<NodeId> {
    let mut seen = HashSet::new();
    let views = views_of(ast, roots, DiagramKind::Requirements);
    let tabled = views.into_iter().flat_map(|view| tabled_requirements(ast, &exposed_elements(ast, view)));
    tabled.map(|(requirement, _)| requirement).filter(|requirement| seen.insert(*requirement)).collect()
}

/// The requirements the tables list without an ID, and each with the ID of one
/// listed before it, with that one. A requirement's ID is its short name, which
/// identifies it in a specification, so it is one of its own.
fn unidentified_requirements(ast: &Ast, roots: &[NodeId]) -> (HashSet<NodeId>, HashMap<NodeId, NodeId>) {
    let mut without_id = HashSet::new();
    let mut same_id = HashMap::new();
    let mut ids: HashMap<&str, NodeId> = HashMap::new();
    for requirement in all_tabled_requirements(ast, roots) {
        match ast.text(requirement, Prop::ShortName) {
            None => {
                without_id.insert(requirement);
            }
            Some(id) => {
                if let Some(first) = ids.get(id) {
                    same_id.insert(requirement, *first);
                } else {
                    ids.insert(id, requirement);
                }
            }
        }
    }
    (without_id, same_id)
}

/// Each `satisfy` whose satisfier is not the requirement's subject, with the type of
/// the subject.
///
/// A `satisfy` binds the requirement's subject to its satisfier, the feature its
/// `by` names or else the element it is in (§7.21.4, §8.4.17.3), and a requirement
/// nested in another without a subject of its own has the other's (§7.21.2). So a
/// part that satisfies a requirement whose subject is the machine is made that
/// machine. Only a subject typed by a definition of the model is compared, and only
/// a satisfier whose type ortho resolves: what cannot be known is not warned of.
fn satisfiers_not_subject(ast: &Ast, roots: &[NodeId]) -> HashMap<NodeId, NodeId> {
    let mut found = HashMap::new();
    for satisfy in roots.iter().flat_map(|root| ast.with_all_contents(*root)) {
        if ast[satisfy].ty != Type::SatisfyUsage || ast.flag(satisfy, Prop::Negated) {
            continue;
        }
        let Some(requirement) = ast.child(satisfy, Prop::Requirement).and_then(|end| chain_target(ast, end)) else {
            continue;
        };
        let Some(subject) = subject_type(ast, requirement) else {
            continue;
        };
        let satisfier = match ast.child(satisfy, Prop::Satisfier) {
            Some(end) => chain_target(ast, end),
            None => ast[satisfy].parent,
        };
        let Some(satisfier_type) = satisfier.and_then(|satisfier| definition_of(ast, satisfier)) else {
            continue;
        };
        if !specializes(ast, satisfier_type, subject, &mut HashSet::new()) {
            found.insert(satisfy, subject);
        }
    }
    found
}

/// The definition a requirement's subject is typed by: its own subject's, or for a
/// requirement nested in another without one, the other's.
fn subject_type(ast: &Ast, requirement: NodeId) -> Option<NodeId> {
    let own = ast.children(requirement, Prop::Members).find(|member| ast[*member].ty == Type::SubjectUsage);
    match own {
        Some(subject) => ast.target(subject, Prop::Type),
        None => ast[requirement]
            .parent
            .filter(|parent| is_requirement(ast, *parent))
            .and_then(|parent| subject_type(ast, parent)),
    }
}

/// A definition itself, or what a usage is typed by.
fn definition_of(ast: &Ast, element: NodeId) -> Option<NodeId> {
    if ast[element].ty.is_definition() { Some(element) } else { ast.target(element, Prop::Type) }
}

/// Whether `definition` is `general` or specializes it, through `:>`.
fn specializes(ast: &Ast, definition: NodeId, general: NodeId, seen: &mut HashSet<NodeId>) -> bool {
    if definition == general {
        return true;
    }
    if !seen.insert(definition) {
        return false;
    }
    let supertypes = ast.references_of(definition, Prop::Supertypes);
    supertypes
        .into_iter()
        .filter_map(|supertype| ast.reference_target(supertype))
        .any(|supertype| specializes(ast, supertype, general, seen))
}

fn warn_not_subject(ast: &Ast, satisfy: NodeId, subject: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let requirement = ast.child(satisfy, Prop::Requirement).and_then(|end| chain_target(ast, end));
    let required = requirement
        .and_then(|r| effective_name(ast, r))
        .map_or("the requirement".to_string(), |name| format!("'{name}'"));
    let subject = effective_name(ast, subject).unwrap_or("its subject");
    let satisfier = match ast.child(satisfy, Prop::Satisfier) {
        Some(end) => format!("'{}'", written_chain(ast, end)),
        None => ast[satisfy]
            .parent
            .and_then(|owner| effective_name(ast, owner))
            .map_or("this element".to_string(), |name| format!("'{name}'")),
    };
    diagnostics.push(Diagnostic {
        code: "satisfier-not-subject",
        rule: None,
        severity: Severity::Warning,
        offset: ast[satisfy].offset as usize,
        message: format!(
            "{satisfier} satisfies {required}, whose subject is a {subject}, which {satisfier} is not: a satisfy makes its satisfier the requirement's subject. Satisfy it in {subject}, or in what specializes it, and give {satisfier} a requirement derived from it to satisfy."
        ),
    });
}

/// Each `satisfy` that the model's own numbers contradict: it asserts that the
/// requirement holds (§7.21.4), and with the values it gives, a constraint does not.
fn requirements_not_met(ast: &Ast, roots: &[NodeId]) -> HashMap<NodeId, Vec<(NodeId, String)>> {
    let mut found: HashMap<NodeId, Vec<(NodeId, String)>> = HashMap::new();
    for ((satisfy, requirement), verdict) in verdicts(ast, roots) {
        if verdict.outcome == Outcome::NotMet {
            found.entry(satisfy).or_default().push((requirement, verdict.figures));
        }
    }
    // As declared, since a map has no order.
    for requirements in found.values_mut() {
        requirements.sort_by_key(|(requirement, _)| ast[*requirement].offset);
    }
    found
}

fn warn_not_met(ast: &Ast, satisfy: NodeId, requirement: NodeId, figures: &str, diagnostics: &mut Vec<Diagnostic>) {
    let named = effective_name(ast, requirement).map_or("a requirement".to_string(), |name| format!("'{name}'"));
    let satisfier = match ast.child(satisfy, Prop::Satisfier) {
        Some(end) => format!("'{}'", written_chain(ast, end)),
        None => ast[satisfy]
            .parent
            .and_then(|owner| effective_name(ast, owner))
            .map_or("What satisfies it".to_string(), |name| format!("'{name}'")),
    };
    diagnostics.push(Diagnostic {
        code: "requirement-not-met",
        rule: None,
        severity: Severity::Warning,
        offset: ast[satisfy].offset as usize,
        message: format!(
            "{satisfier} does not meet {named}: {figures}. Change the design, or the value if it is wrong; the requirement only with those who own it."
        ),
    });
}

fn warn_unsatisfied(ast: &Ast, requirement: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let named = effective_name(ast, requirement).map_or("this requirement".to_string(), |name| format!("'{name}'"));
    diagnostics.push(Diagnostic {
        code: "unsatisfied-requirement",
        rule: None,
        severity: Severity::Warning,
        offset: offset_of(ast, requirement, Prop::Name),
        message: format!(
            "Nothing satisfies {named}. Satisfy it, or a requirement it is in, by what it is a requirement of: the system, or for a derived one its part."
        ),
    });
}

fn warn_unverified(ast: &Ast, requirement: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let named = effective_name(ast, requirement).map_or("this requirement".to_string(), |name| format!("'{name}'"));
    diagnostics.push(Diagnostic {
        code: "unverified-requirement",
        rule: None,
        severity: Severity::Warning,
        offset: offset_of(ast, requirement, Prop::Name),
        message: format!(
            "No verification case verifies {named}. Name it with `verify` in the objective of the case that shows it is met."
        ),
    });
}

fn warn_without_id(ast: &Ast, requirement: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let name = effective_name(ast, requirement);
    let named = name.map_or("This requirement".to_string(), |name| format!("'{name}'"));
    let example = name.map_or("requirement <'REQ-1'>".to_string(), |name| format!("requirement <'REQ-1'> '{name}'"));
    diagnostics.push(Diagnostic {
        code: "requirement-without-id",
        rule: None,
        severity: Severity::Warning,
        offset: offset_of(ast, requirement, Prop::Name),
        message: format!(
            "{named} has no ID for the table of requirements to list it by. Give it one as its short name, as in {example}."
        ),
    });
}

fn warn_same_id(ast: &Ast, requirement: NodeId, first: NodeId, diagnostics: &mut Vec<Diagnostic>) {
    let id = ast.text(requirement, Prop::ShortName).unwrap_or("");
    let other = effective_name(ast, first).map_or("another requirement".to_string(), |name| format!("'{name}'"));
    diagnostics.push(Diagnostic {
        code: "duplicate-requirement-id",
        rule: None,
        severity: Severity::Warning,
        offset: offset_of(ast, requirement, Prop::ShortName),
        message: format!("'{id}' is the ID of {other} too. Give each requirement an ID of its own."),
    });
}

/// The views of `kind` that ortho draws.
fn views_of(ast: &Ast, roots: &[NodeId], kind: DiagramKind) -> Vec<NodeId> {
    let views = roots.iter().flat_map(|root| declared_views(ast, *root));
    views.filter(|view| diagram_kind(ast, *view) == kind && why_undrawable(ast, *view).is_none()).collect()
}

fn has_view(ast: &Ast, roots: &[NodeId], kinds: &[DiagramKind]) -> bool {
    kinds.iter().any(|kind| !views_of(ast, roots, *kind).is_empty())
}

/// Whether a logical view draws `node` as a function: an action definition, or an
/// action of its own. A typed action is one use of a tree, drawn from its definition.
fn is_function(ast: &Ast, node: NodeId) -> bool {
    ast[node].ty == Type::ActionDef || is_sub_function(ast, node)
}

/// ortho does not load the standard library, so some references name nothing it
/// has, and are not errors:
///
/// - an import of a library package, such as `ScalarValues`, which imports nothing:
///   a name it would have supplied fails where it is used instead;
/// - a name of the library itself, `SpatialItems::SpatialItem`, or one an import of
///   the library brings in, which a view shows as written;
/// - a feature the library gives every element of a kind, as each part has `ownedPorts`.
///
/// A typo is still an error: the library has to have the name. And a chain's later
/// segments, after one that failed, are not reported again.
fn may_name_nothing(ast: &Ast, logged: &Logged) -> bool {
    let container = logged.reference.node;
    if ast[container].ty == Type::ImportDecl || is_unchecked_end_reference(ast, container) {
        return true;
    }
    let index = logged.index.unwrap_or(0);
    if ast[container].ty == Type::ConnectorEnd && index > 0 {
        let previous = ast.references_of(container, Prop::Segments).get(index - 1).copied();
        let Some(feature) = previous.and_then(|segment| ast.reference_target(segment)) else {
            return true;
        };
        if base_of(ast, feature).is_some_and(|base| base_has(base, ast.reference_text(logged.reference))) {
            return true;
        }
    }
    names_library_element(ast, container, ast.reference_text(logged.reference))
}

/// What SysML v2 makes a usage of this kind specialize, said or not: a part is a
/// `Parts::Part` (§8.4). None where ortho does not know the kind, as for `ref x : Pump;`.
fn base_of(ast: &Ast, usage: NodeId) -> Option<&'static str> {
    use Type::*;
    Some(match ast[usage].ty {
        PartUsage | ActorUsage => "Parts::Part",
        PortUsage => "Ports::Port",
        ActionUsage | PerformUsage | StateAction | AssignAction | TerminateAction | IfAction | LoopAction
        | ForAction => "Actions::Action",
        AcceptAction => "Actions::AcceptAction",
        SendAction => "Actions::SendAction",
        UseCaseUsage | IncludeUsage => "UseCases::UseCase",
        ConnectionUsage => "Connections::Connection",
        AllocationUsage => "Allocations::Allocation",
        SatisfyUsage => "Requirements::RequirementCheck",
        OtherUsage => match ast.text(usage, Prop::Kind)? {
            "item" => "Items::Item",
            "occurrence" => "Occurrences::Occurrence",
            "state" | "exhibit" => "States::StateAction",
            "calc" => "Calculations::Calculation",
            "constraint" => "Constraints::ConstraintCheck",
            "requirement" | "concern" | "objective" | "verify" => "Requirements::RequirementCheck",
            "case" => "Cases::Case",
            "analysis" => "AnalysisCases::AnalysisCase",
            "verification" => "VerificationCases::VerificationCase",
            _ => return None,
        },
        _ => return None,
    })
}

/// Whether the library's definition `base`, or one it specializes, has a feature `name`.
fn base_has(base: &str, name: &str) -> bool {
    BASES.iter().find(|entry| entry.name == base).is_some_and(|entry| {
        entry.features.contains(&name) || entry.supertypes.iter().any(|supertype| base_has(supertype, name))
    })
}

/// Whether `text`, written in `container`, names an element of the standard library:
/// qualified, `ISQ::MassValue`, or brought in by an import around it.
pub(crate) fn names_library_element(ast: &Ast, container: NodeId, text: &str) -> bool {
    if let Some((package, name)) = text.rsplit_once("::") {
        return library_names(package, false).contains(name);
    }
    std::iter::successors(Some(container), |namespace| ast[*namespace].parent)
        .any(|namespace| imports_from_library(ast, namespace, text, false, &mut HashSet::new()))
}

/// Whether an import of `namespace` brings in the library's `name`: an import of the
/// library, or of a package of the model that passes the library on, as
/// `public import SI::*;` in it does.
fn imports_from_library(
    ast: &Ast,
    namespace: NodeId,
    name: &str,
    public_only: bool,
    seen: &mut HashSet<NodeId>,
) -> bool {
    if !seen.insert(namespace) {
        return false;
    }
    ast.children(namespace, Prop::Imports).any(|import| {
        if public_only && ast.text(import, Prop::Visibility) != Some("public") {
            return false;
        }
        let recursive = ast.flag(import, Prop::Recursive);
        let wildcard = ast.flag(import, Prop::Wildcard) || recursive;
        if let Some(target) = ast.target(import, Prop::Target) {
            let nested = if recursive { ast.with_all_contents(target) } else { vec![target] };
            return wildcard && nested.into_iter().any(|inner| imports_from_library(ast, inner, name, true, seen));
        }
        let path = ast.text(import, Prop::Target).unwrap_or("");
        if wildcard {
            return library_names(path, recursive).contains(name);
        }
        match path.rsplit_once("::") {
            Some((package, last)) => last == name && library_names(package, false).contains(name),
            None => path == name && library_names("", false).contains(name),
        }
    })
}

fn library_package(name: &str) -> Option<&'static LibraryPackage> {
    LIBRARY.iter().find(|package| package.name == name)
}

/// The names a library package shows: its own and its public imports'; with `nested`, its packages' too.
fn library_names(package: &str, nested: bool) -> HashSet<&'static str> {
    fn visit(name: &str, seen: &mut HashSet<&'static str>, found: &mut HashSet<&'static str>) {
        let Some(entry) = library_package(name) else {
            return;
        };
        if !seen.insert(entry.name) {
            return;
        }
        found.extend(entry.names.iter().copied());
        for import in entry.imports {
            visit(import, seen, found);
        }
    }
    let mut found = HashSet::new();
    let mut seen = HashSet::new();
    visit(package, &mut seen, &mut found);
    if nested {
        let prefix = format!("{package}::");
        for entry in LIBRARY.iter().filter(|entry| entry.name.starts_with(&prefix)) {
            visit(entry.name, &mut seen, &mut found);
        }
    }
    found
}
