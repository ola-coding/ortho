//! Resolves names as SysML v2 does. A name's first segment is looked up in the
//! namespace it is written in, among its own members and aliases, what a definition
//! inherits through `:>` and what a namespace imports, then in each namespace around
//! it, and last among the top-level elements. Each further `::` segment is a member
//! of the one before, or something it imports publicly. An element answers to its
//! short name too, and an unnamed one to the name it takes on (`effective_name`).
//!
//! Connector-end chains continue with dots: each segment after the first is a
//! feature of the one before: of its own, of its type, inherited ones included, or of
//! what it subsets or references.
//!
//! A reference is resolved the first time something needs it, which may be while
//! resolving another, so what is found depends on the order; this keeps the order
//! of the TypeScript version, which was built on Langium.
use super::ast::{Ast, NodeId, Prop, RefId, Type};
use crate::model::expression::{chain_of, owner_of};
use crate::model::graph::{effective_name, qualified_name};
use crate::model::views::is_requirement;
use std::collections::{HashMap, HashSet};

/// What a lookup that ran into a reference still being resolved gives up with.
type R<T> = Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Link {
    Resolving,
    To(NodeId),
    Failed,
}

/// A lookup under way, which another may come back to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lookup {
    /// A reference being resolved, which would be resolved by itself: a usage's type is not
    /// looked for among the features that type gives it.
    Link(RefId),
    /// A namespace whose import is being resolved, and a view whose expose is.
    Imports(NodeId),
    Exposes(NodeId),
    /// An alias being followed, which may name itself.
    Alias(NodeId),
    /// A feature whose features are being gathered, which may subset itself.
    Features(NodeId),
    /// An element whose generals are being looked up, which are not looked for among
    /// what those generals pass on.
    Inherited(NodeId),
}

/// A reference resolved, in the order its file's references were.
#[derive(Debug)]
pub struct Logged {
    pub reference: RefId,
    pub error: Option<String>,
}

pub struct Linked {
    pub targets: HashMap<RefId, NodeId>,
    /// Per file, in the order the files were given.
    pub logs: Vec<Vec<Logged>>,
}

/// What a reference may name.
#[derive(Clone, Copy)]
enum Kind {
    Member,
    Definition,
    PortDef,
    ActionDef,
    UseCaseDef,
    Feature,
}

impl Kind {
    fn of(container: Type, prop: Prop) -> Kind {
        use Type::*;
        match (container, prop) {
            (ImportDecl | Expose | Dependency, _) => Kind::Member,
            (ConnectorEnd, _) => Kind::Feature,
            (ActionUsage, _) => Kind::ActionDef,
            (UseCaseUsage | IncludeUsage, _) => Kind::UseCaseDef,
            (PortUsage, _) => Kind::PortDef,
            _ => Kind::Definition,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Kind::Member => "Member",
            Kind::Definition => "Definition",
            Kind::PortDef => "PortDef",
            Kind::ActionDef => "ActionDef",
            Kind::UseCaseDef => "UseCaseDef",
            Kind::Feature => "Feature",
        }
    }

    fn fits(self, ty: Type) -> bool {
        match self {
            Kind::Member => ty.is_member(),
            Kind::Definition => ty.is_definition(),
            Kind::PortDef => ty == Type::PortDef,
            Kind::ActionDef => ty == Type::ActionDef,
            Kind::UseCaseDef => ty == Type::UseCaseDef,
            Kind::Feature => ty.is_feature(),
        }
    }
}

pub struct Linker<'a> {
    ast: &'a Ast,
    roots: &'a [NodeId],
    links: HashMap<RefId, Link>,
    logs: Vec<Vec<Logged>>,
    /// The elements outside any package, by name and by short name.
    top_level: Option<HashMap<&'a str, NodeId>>,
    /// What is being looked up, the outermost first, so that what comes back to itself
    /// ends rather than loops.
    under_way: Vec<Lookup>,
    /// The outermost lookup under way that cut another short since this was last reset.
    /// What is found with no cut by a lookup outside it is all there is, and is kept:
    /// models that subset in several levels ask for the same features very many times.
    cut_by: usize,
    features: HashMap<(NodeId, bool), Vec<NodeId>>,
    /// What each namespace holds, by every name it answers to.
    members: HashMap<NodeId, HashMap<&'a str, Vec<NodeId>>>,
    chains: HashMap<(NodeId, &'a str), Option<NodeId>>,
    generals: HashMap<NodeId, Vec<NodeId>>,
    /// References that named nothing and were reported for it.
    reported: HashSet<RefId>,
    /// Whether the references are linked already, and what they name is on the tree.
    linked: bool,
}

impl<'a> Linker<'a> {
    pub fn new(ast: &'a Ast, roots: &'a [NodeId]) -> Linker<'a> {
        Linker {
            ast,
            roots,
            links: HashMap::new(),
            logs: roots.iter().map(|_| Vec::new()).collect(),
            top_level: None,
            under_way: Vec::new(),
            cut_by: usize::MAX,
            features: HashMap::new(),
            members: HashMap::new(),
            chains: HashMap::new(),
            generals: HashMap::new(),
            reported: HashSet::new(),
            linked: false,
        }
    }

    /// One that looks up names in a model whose references are linked.
    pub fn after_linking(ast: &'a Ast, roots: &'a [NodeId]) -> Linker<'a> {
        Linker { linked: true, ..Linker::new(ast, roots) }
    }

    /// Looks something up, which `look_up` may come back to.
    fn within<T>(&mut self, lookup: Lookup, look_up: impl FnOnce(&mut Self) -> T) -> T {
        self.under_way.push(lookup);
        let found = look_up(self);
        self.under_way.pop();
        found
    }

    /// Whether a lookup is under way already, and so is cut short here.
    fn is_under_way(&mut self, lookup: Lookup) -> bool {
        // Resolving a reference may need features that are being gathered outside it, afresh.
        let from = match lookup {
            Lookup::Features(_) => self.under_way.iter().rposition(|other| matches!(other, Lookup::Link(_))),
            _ => None,
        };
        let from = from.unwrap_or(0);
        let at = self.under_way[from..].iter().position(|other| *other == lookup);
        if let Some(at) = at {
            self.cut_by = self.cut_by.min(from + at);
        }
        at.is_some()
    }

    /// Runs `look_up`, and says whether what it finds is all there is: no lookup under
    /// way outside it cut it short.
    fn in_full<T>(&mut self, look_up: impl FnOnce(&mut Self) -> T) -> (T, bool) {
        let depth = self.under_way.len();
        let outside = std::mem::replace(&mut self.cut_by, usize::MAX);
        let found = look_up(self);
        let whole = self.cut_by >= depth;
        self.cut_by = outside.min(if whole { usize::MAX } else { self.cut_by });
        (found, whole)
    }

    /// Resolves every reference, file by file, each in its turn unless something
    /// needed it sooner.
    pub fn link(mut self) -> Linked {
        for root in self.roots {
            for node in self.ast.with_all_contents(*root) {
                for (reference, index) in self.ast.references(node) {
                    if !self.links.contains_key(&reference) {
                        self.resolve_reference(reference, index);
                    }
                }
            }
        }
        let targets = self.links.iter().filter_map(|(reference, link)| match link {
            Link::To(target) => Some((*reference, *target)),
            _ => None,
        });
        Linked { targets: targets.collect(), logs: self.logs }
    }

    fn resolve_reference(&mut self, reference: RefId, index: Option<usize>) {
        self.links.insert(reference, Link::Resolving);
        let text = self.ast.reference_text(reference);
        let found = self.candidate(reference, index, text);
        let (link, error) = match found {
            Ok(Some(target)) => (Link::To(target), None),
            Ok(None) if self.on_an_action_in_a_flow(reference, index) => (Link::Failed, None),
            Ok(None) if self.after_a_reported_failure(reference, index) => (Link::Failed, None),
            Ok(None) => {
                let kind = Kind::of(self.ast[reference.node].ty, self.prop_of(reference));
                let hint = self.chain_hint(reference, index, text);
                (Link::Failed, Some(format!("Could not resolve reference to {} named '{text}'.{hint}", kind.name())))
            }
            Err(thrown) => {
                (Link::Failed, Some(format!("An error occurred while resolving reference to '{text}': {thrown}")))
            }
        };
        self.links.insert(reference, link);
        if error.is_some() {
            self.reported.insert(reference);
        }
        let root = self.ast.root_of(reference.node);
        let file = self.roots.iter().position(|candidate| *candidate == root).unwrap();
        self.logs[file].push(Logged { reference, error });
    }

    /// Whether this is a later segment of a flow's end that follows anything but a
    /// part or a port: `flow aa.target to snd.receiver`. An action has features of
    /// the standard library, a send action's `receiver` among them, which ortho does
    /// not load, so only what a part or a port has is known in full.
    fn on_an_action_in_a_flow(&mut self, reference: RefId, index: Option<usize>) -> bool {
        let end = reference.node;
        let in_flow = self.ast[end].parent.is_some_and(|parent| self.ast[parent].ty == Type::FlowUsage);
        if self.ast[end].ty != Type::ConnectorEnd || !in_flow {
            return false;
        }
        let segments = self.ast.references_of(end, Prop::Segments);
        let index = index.or_else(|| segments.iter().position(|segment| *segment == reference)).unwrap_or(0);
        if index == 0 {
            return false;
        }
        let previous = self.target_of(segments[index - 1]).ok().flatten();
        !previous.is_some_and(|previous| matches!(self.ast[previous].ty, Type::PartUsage | Type::PortUsage))
    }

    /// Whether a chain's later segment names nothing only because what it is looked
    /// up in failed already, and was reported: the segment before it, or what gives
    /// that segment its features, such as its type. In `heater.waterIn`, with `part
    /// heater : Thermoblockz;`, only the type is reported; one wrong name is one
    /// error, as a compiler gives it. Nothing is resolved here that was not already.
    fn after_a_reported_failure(&self, reference: RefId, index: Option<usize>) -> bool {
        let end = reference.node;
        if self.ast[end].ty != Type::ConnectorEnd {
            return false;
        }
        let segments = self.ast.references_of(end, Prop::Segments);
        let index = index.or_else(|| segments.iter().position(|segment| *segment == reference)).unwrap_or(0);
        if index == 0 {
            return false;
        }
        let previous = segments[index - 1];
        if self.reported.contains(&previous) {
            return true;
        }
        match self.links.get(&previous) {
            Some(Link::To(feature)) => self.features_rest_on_a_reported_failure(*feature, &mut HashSet::new()),
            _ => false,
        }
    }

    /// Whether what gives a feature its features named nothing and was reported: its
    /// type, a supertype of that, or what a perform or a connector's end names.
    fn features_rest_on_a_reported_failure(&self, feature: NodeId, seen: &mut HashSet<NodeId>) -> bool {
        if !seen.insert(feature) {
            return false;
        }
        let ast = self.ast;
        let mut followed = Vec::new();
        followed.extend(ast.reference_of(feature, Prop::Type));
        if matches!(ast[feature].ty, Type::PerformUsage | Type::ConnectorEnd) {
            let end =
                if ast[feature].ty == Type::PerformUsage { ast.child(feature, Prop::Target) } else { Some(feature) };
            followed.extend(end.and_then(|end| ast.references_of(end, Prop::Segments).pop()));
        }
        for reference in followed {
            if self.reported.contains(&reference) {
                return true;
            }
            if let Some(Link::To(target)) = self.links.get(&reference)
                && self.supertypes_rest_on_a_reported_failure(*target, seen)
            {
                return true;
            }
        }
        false
    }

    /// Whether a definition, or a feature, gets features from a supertype that named
    /// nothing and was reported.
    fn supertypes_rest_on_a_reported_failure(&self, node: NodeId, seen: &mut HashSet<NodeId>) -> bool {
        if self.ast[node].ty.is_feature() {
            return self.features_rest_on_a_reported_failure(node, seen);
        }
        if !seen.insert(node) {
            return false;
        }
        for supertype in self.ast.references_of(node, Prop::Supertypes) {
            if self.reported.contains(&supertype) {
                return true;
            }
            if let Some(Link::To(resolved)) = self.links.get(&supertype)
                && self.supertypes_rest_on_a_reported_failure(*resolved, seen)
            {
                return true;
            }
        }
        false
    }

    /// For a chain's later segment that names nothing, what the segment before it
    /// does have: the names closest to the one written, `Did you mean 'storeMrBeans'?`,
    /// or, when none is close, its features by name. A rename or a typo is then
    /// fixed from the message, by a person or an agent, without searching the model.
    /// The first segment, and any other name, is looked up through packages and
    /// imports, and gets no hint.
    fn chain_hint(&mut self, reference: RefId, index: Option<usize>, text: &str) -> String {
        let container = reference.node;
        if self.ast[container].ty != Type::ConnectorEnd {
            return String::new();
        }
        let segments = self.ast.references_of(container, Prop::Segments);
        let index = index.or_else(|| segments.iter().position(|segment| *segment == reference)).unwrap_or(0);
        if index == 0 {
            return self.requirement_hint(container, text);
        }
        let Ok(Some(previous)) = self.target_of(segments[index - 1]) else {
            return String::new();
        };
        let owner = self.ast.reference_text(segments[index - 1]);
        self.feature_hint(previous, owner, text)
    }

    /// `chain_hint` for a name `text` that `previous`, written `owner`, has no feature of.
    pub fn feature_hint(&mut self, previous: NodeId, owner: &str, text: &str) -> String {
        let features = self.features_of(Some(previous), true).unwrap_or_default();
        let mut names: Vec<&str> = Vec::new();
        for name in features.iter().filter_map(|feature| effective_name(self.ast, *feature)) {
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        if names.is_empty() {
            return String::new();
        }
        let closest = closest_names(text, &names);
        if !closest.is_empty() {
            return did_you_mean(&closest);
        }
        const SHOWN: usize = 8;
        let mut listed = names.iter().take(SHOWN).copied().collect::<Vec<_>>().join(", ");
        if names.len() > SHOWN {
            listed.push_str(&format!(" and {} more", names.len() - SHOWN));
        }
        format!(" '{owner}' has {listed}.")
    }

    /// For the requirement a `satisfy`, a `verify` or a derivation's end names, the requirements of the model named
    /// closest to it, each by the path that names it from anywhere:
    /// `Did you mean 'Requirements::brewTime.heatUp'?`.
    fn requirement_hint(&self, end: NodeId, text: &str) -> String {
        use crate::diagrams::requirements::{is_derivation_end, is_verify};
        let owner = self.ast[end].parent;
        let names_requirement = owner.is_some_and(|owner| {
            let named = |prop| self.ast.child(owner, prop) == Some(end);
            ((self.ast[owner].ty == Type::SatisfyUsage || is_verify(self.ast, owner)) && named(Prop::Requirement))
                || (is_derivation_end(self.ast, owner) && named(Prop::Referenced))
        });
        if !names_requirement {
            return String::new();
        }
        let mut paths: HashMap<&str, Vec<String>> = HashMap::new();
        for node in self.roots.iter().flat_map(|root| self.ast.with_all_contents(*root)) {
            if let Some(name) = effective_name(self.ast, node).filter(|_| is_requirement(self.ast, node)) {
                paths.entry(name).or_default().push(requirement_path(self.ast, node));
            }
        }
        let mut names: Vec<&str> = paths.keys().copied().collect();
        names.sort();
        let last = text.rsplit("::").next().unwrap_or(text);
        let closest = closest_names(last, &names);
        let meant: Vec<&String> =
            closest.iter().flat_map(|name| &paths[name]).filter(|path| path.as_str() != text).collect();
        did_you_mean(&meant)
    }

    fn prop_of(&self, reference: RefId) -> Prop {
        self.ast[reference.node].fields[reference.field as usize].prop
    }

    /// What a reference names, resolving it if nothing has yet.
    fn target_of(&mut self, reference: RefId) -> R<Option<NodeId>> {
        if self.linked {
            return Ok(self.ast.reference_target(reference));
        }
        if !self.links.contains_key(&reference) {
            self.resolve_reference(reference, None);
        }
        match self.links[&reference] {
            Link::To(target) => Ok(Some(target)),
            Link::Failed => Ok(None),
            Link::Resolving => Err(format!(
                "Cyclic reference resolution detected: {}/{} (symbol '{}')",
                self.ast.node_path(reference.node),
                self.prop_of(reference).name(),
                self.ast.reference_text(reference)
            )),
        }
    }

    /// What a reference names, unless it is being resolved.
    fn follow(&mut self, reference: Option<RefId>) -> R<Option<NodeId>> {
        match reference {
            Some(reference) if self.is_under_way(Lookup::Link(reference)) => Ok(None),
            Some(reference) => self.target_of(reference),
            None => Ok(None),
        }
    }

    fn candidate(&mut self, reference: RefId, index: Option<usize>, text: &'a str) -> R<Option<NodeId>> {
        let container = reference.node;
        let ty = self.ast[container].ty;
        let found = if ty == Type::ConnectorEnd {
            // A reference resolved on demand comes without its index, so a chain's
            // segment finds its own.
            let segments = self.ast.references_of(container, Prop::Segments);
            let index = index.or_else(|| segments.iter().position(|segment| *segment == reference)).unwrap_or(0);
            if index > 0 {
                let previous = self.target_of(segments[index - 1])?;
                self.within(Lookup::Link(reference), |linker| linker.feature_named(previous, text))?
            } else {
                self.within(Lookup::Link(reference), |linker| {
                    linker.resolve(container, text, Some(Kind::Feature), None)
                })?
            }
        } else {
            let kind = Kind::of(ty, self.prop_of(reference));
            let importer =
                if matches!(ty, Type::ImportDecl | Type::Expose) { self.ast[container].parent } else { None };
            // What a view exposes may come in by an import of its own, so only its other
            // exposes are left out.
            if ty == Type::Expose {
                let view = importer.unwrap_or(container);
                return self.within(Lookup::Link(reference), |linker| {
                    linker.within(Lookup::Exposes(view), |linker| linker.resolve(container, text, Some(kind), None))
                });
            }
            self.within(Lookup::Link(reference), |linker| {
                if let Some(namespace) = importer {
                    let imports = Lookup::Imports(namespace);
                    let found = linker.within(imports, |linker| linker.resolve(container, text, Some(kind), None))?;
                    if found.is_some() {
                        return Ok(found);
                    }
                    // An import may name what another beside it brings in.
                }
                linker.resolve(container, text, Some(kind), None)
            })?
        };
        if let Some(found) = found
            && text.is_empty()
        {
            return Err(format!("Node at path {} has no name.", self.ast.node_path(found)));
        }
        Ok(found)
    }

    /// A name's `::` segments, the first looked up from `from`, each next a member of the one before.
    fn resolve(&mut self, from: NodeId, text: &str, kind: Option<Kind>, exclude: Option<NodeId>) -> R<Option<NodeId>> {
        let segments: Vec<&str> = text.split("::").collect();
        let fits = |i: usize| if i == segments.len() - 1 { kind } else { None };
        let mut found = self.look_up(from, segments[0], fits(0), exclude)?;
        for (i, segment) in segments.iter().enumerate().skip(1) {
            let Some(current) = found else {
                break;
            };
            found = self.visible_member(current, segment, fits(i), exclude, &mut HashSet::new(), false)?;
        }
        Ok(found)
    }

    fn look_up(&mut self, from: NodeId, name: &str, kind: Option<Kind>, exclude: Option<NodeId>) -> R<Option<NodeId>> {
        self.look_up_in(from, name, kind, exclude, false)
    }

    /// `look_up` for a name written on `from`, or in its body.
    fn look_up_in(
        &mut self,
        from: NodeId,
        name: &str,
        kind: Option<Kind>,
        exclude: Option<NodeId>,
        in_body: bool,
    ) -> R<Option<NodeId>> {
        // What an element inherits is visible in its body, not in its own
        // declaration: a part def's supertypes, a connection's ends.
        let declaring = match self.ast[from].ty {
            _ if in_body => None,
            Type::ConnectorEnd => self.ast[from].parent,
            _ => Some(from),
        };
        let mut namespace = Some(from);
        while let Some(current) = namespace {
            let inherited = (in_body || current != from) && Some(current) != declaring;
            let written = if in_body { Written::In(from) } else { Written::On(from) };
            if let Some(found) = self.owned_member(current, name, kind, inherited, Some(written), exclude)? {
                return Ok(Some(found));
            }
            if let Some(found) = self.imported(current, name, kind, exclude, false, &mut HashSet::new())? {
                return Ok(Some(found));
            }
            namespace = self.ast[current].parent;
        }
        let found = self.top_level_elements().get(name).copied();
        Ok(found.filter(|found| self.fits(*found, kind)))
    }

    /// What a namespace shows outside: its own members and its public imports, or
    /// all its imports for an `import all`.
    fn visible_member(
        &mut self,
        namespace: NodeId,
        name: &str,
        kind: Option<Kind>,
        exclude: Option<NodeId>,
        seen: &mut HashSet<NodeId>,
        all: bool,
    ) -> R<Option<NodeId>> {
        if let Some(found) = self.owned_member(namespace, name, kind, true, None, exclude)? {
            return Ok(Some(found));
        }
        self.imported(namespace, name, kind, exclude, !all, seen)
    }

    /// An unnamed element takes its name from what it refers to, so it does not
    /// answer that reference itself: `perform fly` names fly. What its body names may
    /// be the element: `:>> speed { assert constraint { speed < 9 } }`.
    fn eligible(&self, member: NodeId, from: Option<Written>, exclude: Option<NodeId>) -> bool {
        // A name used in an expression, `x` in `= x + 1` or `f(x = 1)`, declares nothing.
        if Some(member) == exclude
            || matches!(self.ast[member].ty, Type::FeatureReferenceExpression | Type::Argument)
            || is_succession_target(self.ast, member)
        {
            return false;
        }
        if self.ast.text(member, Prop::Name).is_some() {
            return true;
        }
        // `fly` in `perform fly` is on an end of its own.
        let referring = match from {
            Some(Written::On(element)) if self.ast[element].ty == Type::ConnectorEnd => self.ast[element].parent,
            Some(Written::On(element)) => Some(element),
            _ => None,
        };
        referring != Some(member)
    }

    /// What `namespace` holds that answers to `name`, in the order it is written.
    fn members_named(&mut self, namespace: NodeId, name: &str) -> Vec<NodeId> {
        let ast = self.ast;
        let members = self.members.entry(namespace).or_insert_with(|| {
            let mut members: HashMap<&str, Vec<NodeId>> = HashMap::new();
            for member in ast.contents(namespace).into_iter().map(|member| declared_in(ast, member)) {
                let (name, short) = (effective_name(ast, member), ast.text(member, Prop::ShortName));
                for name in name.into_iter().chain(short.filter(|short| Some(*short) != name)) {
                    members.entry(name).or_default().push(member);
                }
            }
            members
        });
        members.get(name).cloned().unwrap_or_default()
    }

    fn owned_member(
        &mut self,
        namespace: NodeId,
        name: &str,
        kind: Option<Kind>,
        inherited: bool,
        from: Option<Written>,
        exclude: Option<NodeId>,
    ) -> R<Option<NodeId>> {
        for member in self.members_named(namespace, name) {
            if !self.eligible(member, from, exclude) {
                continue;
            }
            if self.ast[member].ty == Type::AliasMember {
                if let Some(target) = self.aliased(member)?
                    && self.fits(target, kind)
                {
                    return Ok(Some(target));
                }
            } else if self.fits(member, kind) {
                return Ok(Some(member));
            }
        }
        // A definition's body sees what it inherits, a usage's what its type has, and a
        // perform's what it performs.
        let ty = self.ast[namespace].ty;
        let reachable = if !inherited {
            Vec::new()
        } else if ty.is_definition() && exclude.is_some_and(|own| self.ast[own].parent == Some(namespace)) {
            // What `attribute :>> limit` names is what it hides from everything else.
            self.definition_features(namespace, &mut HashSet::new())?
        } else if ty.is_definition() {
            self.inherited_features(namespace)?
        } else if ty.is_feature() {
            self.features_of(Some(namespace), true)?
        } else {
            Vec::new()
        };
        let eligible = |linker: &Self, feature: NodeId| {
            linker.eligible(feature, from, exclude) && linker.answers_to(feature, name) && linker.fits(feature, kind)
        };
        let named: Vec<NodeId> = reachable.into_iter().filter(|feature| eligible(self, *feature)).collect();
        if let Some(found) = self.not_redefined(named)? {
            return Ok(Some(found));
        }
        if inherited { self.inherited_member(namespace, name, kind, &mut HashSet::new()) } else { Ok(None) }
    }

    /// A definition or an alias that an element has from what it specializes, which
    /// passes on all its members, not its features alone (KerML §8.3.3.1.10).
    fn inherited_member(
        &mut self,
        element: NodeId,
        name: &str,
        kind: Option<Kind>,
        seen: &mut HashSet<NodeId>,
    ) -> R<Option<NodeId>> {
        let ty = self.ast[element].ty;
        if !(ty.is_definition() || ty.is_feature()) || !seen.insert(element) {
            return Ok(None);
        }
        if self.is_under_way(Lookup::Inherited(element)) {
            return Ok(None);
        }
        for general in self.within(Lookup::Inherited(element), |linker| linker.generals(element))? {
            for member in self.members_named(general, name) {
                let found = match self.ast[member].ty {
                    Type::AliasMember => self.aliased(member)?,
                    ty if ty.is_definition() => Some(member),
                    _ => None,
                };
                if let Some(found) = found.filter(|found| self.fits(*found, kind)) {
                    return Ok(Some(found));
                }
            }
            if let Some(found) = self.inherited_member(general, name, kind, seen)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// Of features of one name that an element has from several generals, the one no
    /// other redefines: a redefined feature is not inherited (KerML §8.3.3.1.10).
    fn not_redefined(&mut self, named: Vec<NodeId>) -> R<Option<NodeId>> {
        let Some(mut found) = named.first().copied() else {
            return Ok(None);
        };
        let mut left: Vec<NodeId> = named.into_iter().skip(1).filter(|other| *other != found).collect();
        while let Some(at) = {
            let mut redefining = None;
            for (i, other) in left.iter().enumerate() {
                for chain in self.ast.texts(*other, Prop::Redefines) {
                    if self.resolve_chain(*other, chain)? == Some(found) {
                        redefining = Some(i);
                    }
                }
            }
            redefining
        } {
            found = left.remove(at);
        }
        Ok(Some(found))
    }

    fn aliased(&mut self, alias: NodeId) -> R<Option<NodeId>> {
        if self.is_under_way(Lookup::Alias(alias)) {
            return Ok(None);
        }
        let container = self.ast[alias].parent.unwrap();
        let target = self.ast.text(alias, Prop::Target).unwrap_or("");
        self.within(Lookup::Alias(alias), |linker| linker.resolve(container, target, None, None))
    }

    /// What a namespace's imports bring in: `Pkg::Element` that element, under the
    /// name the import gives it, `Pkg::*` the members of Pkg, and `::**` everything
    /// nested below as well. An import of a package ortho does not have, such as the
    /// standard library's, brings in nothing. An `expose` is an import too, of all it
    /// names, private members included (§8.3.26.2).
    fn imported(
        &mut self,
        namespace: NodeId,
        name: &str,
        kind: Option<Kind>,
        exclude: Option<NodeId>,
        public_only: bool,
        seen: &mut HashSet<NodeId>,
    ) -> R<Option<NodeId>> {
        if self.is_under_way(Lookup::Imports(namespace)) {
            return Ok(None);
        }
        if seen.contains(&namespace) {
            return Ok(None);
        }
        seen.insert(namespace);
        let mut imports: Vec<NodeId> = self.ast.children(namespace, Prop::Imports).collect();
        if !public_only && !self.is_under_way(Lookup::Exposes(namespace)) {
            imports.extend(self.ast.children(namespace, Prop::Exposes));
        }
        for import in imports {
            if public_only && self.ast.text(import, Prop::Visibility) != Some("public") {
                continue;
            }
            let exposes = self.ast[import].ty == Type::Expose;
            let named = if exposes { Prop::Element } else { Prop::Target };
            let reference = self.ast.reference_of(import, named);
            let Some(target) = self.follow(reference)? else {
                continue;
            };
            // An alias imported by name brings in what it names, under its own name.
            let written = self.ast.text(import, named).unwrap_or("");
            let imported_name = written.rsplit("::").next().unwrap_or(written);
            let mut found = if self.ast.flag(import, Prop::Wildcard) {
                let all = exposes || self.ast.flag(import, Prop::All);
                self.visible_member(target, name, kind, exclude, seen, all)?
            } else if (self.answers_to(target, name) || imported_name == name) && self.fits(target, kind) {
                Some(target)
            } else {
                None
            };
            if found.is_none() && self.ast.flag(import, Prop::Recursive) {
                found = self.nested_member(target, name, kind, exclude, seen)?;
            }
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// A member of a namespace or of any namespace nested in it, for `::**`.
    fn nested_member(
        &mut self,
        namespace: NodeId,
        name: &str,
        kind: Option<Kind>,
        exclude: Option<NodeId>,
        seen: &mut HashSet<NodeId>,
    ) -> R<Option<NodeId>> {
        if let Some(found) = self.visible_member(namespace, name, kind, exclude, seen, false)? {
            return Ok(Some(found));
        }
        for member in self.ast.contents(namespace) {
            if let Some(found) = self.nested_member(member, name, kind, exclude, seen)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// A feature of a feature, or an alias declared among them.
    fn feature_named(&mut self, feature: Option<NodeId>, name: &str) -> R<Option<NodeId>> {
        let features = self.features_of(feature, true)?;
        let named = features.into_iter().filter(|found| self.answers_to(*found, name)).collect();
        if let Some(found) = self.not_redefined(named)? {
            return Ok(Some(found));
        }
        let Some(feature) = feature else {
            return Ok(None);
        };
        // A feature declares its aliases too, and a type passes its own on.
        let own = self.ast.children(feature, Prop::Aliases).find(|alias| self.answers_to(*alias, name));
        match own {
            Some(alias) => self.aliased(alias),
            None => self.inherited_member(feature, name, None, &mut HashSet::new()),
        }
    }

    /// A feature's features: its own, those of its type and the type's supertypes,
    /// and those of what it subsets, references or redefines: a perform
    /// `perform action takePhoto references takePicture` has takePicture's.
    fn features_of(&mut self, feature: Option<NodeId>, through_target: bool) -> R<Vec<NodeId>> {
        let Some(feature) = feature else {
            return Ok(Vec::new());
        };
        if let Some(features) = self.features.get(&(feature, through_target)) {
            return Ok(features.clone());
        }
        if self.is_under_way(Lookup::Features(feature)) {
            return Ok(Vec::new());
        }
        let (features, whole) = self.in_full(|linker| {
            linker.within(Lookup::Features(feature), |linker| linker.gather_features(feature, through_target))
        });
        let mut features = features?;
        let mut seen = HashSet::new();
        features.retain(|feature| seen.insert(*feature));
        if whole {
            self.features.insert((feature, through_target), features.clone());
        }
        Ok(features)
    }

    fn gather_features(&mut self, feature: NodeId, through_target: bool) -> R<Vec<NodeId>> {
        let ast = self.ast;
        let ty = self.type_of(feature)?;
        let mut features = own_features(ast, feature);
        if let Some(ty) = ty {
            features.extend(self.definition_features(ty, &mut HashSet::new())?);
        }
        for definition in self.written_types(feature)? {
            features.extend(self.definition_features(definition, &mut HashSet::new())?);
        }
        for prop in [Prop::Subsets, Prop::References, Prop::Redefines] {
            for chain in ast.texts(feature, prop) {
                let related = self.resolve_chain(feature, chain)?;
                features.extend(self.features_of(related, true)?);
            }
        }
        // `do heatWater;` stands for `do action references heatWater;` (§7.18.2), as
        // `exhibit modes;` does for `exhibit state references modes;`.
        if let Some(chain) = ast.text(feature, Prop::Reference) {
            let related = self.resolve_chain(feature, chain)?;
            features.extend(self.features_of(related, true)?);
        }
        if through_target && matches!(ast[feature].ty, Type::PerformUsage | Type::IncludeUsage) {
            let target = ast.child(feature, Prop::Target);
            let last = target.and_then(|target| ast.references_of(target, Prop::Segments).pop());
            let followed = self.follow(last)?;
            features.extend(self.features_of(followed, true)?);
        }
        // A `satisfy` or `verify` has the features of the requirement it names, which its
        // body redefines: `satisfy waterCapacity { attribute :>> capacity = tank.volume; }`.
        if let Some(requirement) = ast.child(feature, Prop::Requirement) {
            let last = ast.references_of(requirement, Prop::Segments).pop();
            let followed = self.follow(last)?;
            features.extend(self.features_of(followed, true)?);
        }
        // `attribute mass = tank.mass;` is typed by its value, if by nothing else
        // (`checkFeatureValuationSpecialization`, KerML §8.3.4.10.2).
        if is_typed_by_value(ast, feature)
            && let Some(value) = ast.child(feature, Prop::Value)
            && let Some(chain) = chain_of(ast, value)
        {
            let names: Vec<(bool, &str)> = chain.iter().map(|(dotted, name)| (*dotted, name.as_str())).collect();
            let found = self.names_in_chain(Written::In(owner_of(ast, value)), &names, Some(feature), false);
            features.extend(self.features_of(found.last().copied().flatten(), true)?);
        }
        for redefined in self.implicitly_redefined(feature)? {
            features.extend(self.features_of(Some(redefined), true)?);
        }
        // A connector's named end has the features of what it references.
        if ast[feature].ty == Type::ConnectorEnd {
            let last = ast.references_of(feature, Prop::Segments).pop();
            let followed = self.follow(last)?;
            features.extend(self.features_of(followed, true)?);
        }
        Ok(features)
    }

    /// What a parameter redefines without saying so: the one in the same place of each
    /// action, calculation or case its owner specializes, so `in item image;` has what
    /// `Focus::image` has (`checkFeatureParameterRedefinition`, KerML §8.3.3.3.4). A
    /// subject is the first parameter, and an objective redefines the objective.
    pub(super) fn implicitly_redefined(&mut self, feature: NodeId) -> R<Vec<NodeId>> {
        let ast = self.ast;
        let Some(owner) = ast[feature].parent.filter(|_| ast.texts(feature, Prop::Redefines).next().is_none()) else {
            return Ok(Vec::new());
        };
        let objective = is_objective(ast, feature);
        let alike = |other: NodeId| if objective { is_objective(ast, other) } else { is_parameter(ast, other) };
        if !alike(feature) {
            return Ok(Vec::new());
        }
        let place = own_features(ast, owner).into_iter().filter(|other| alike(*other)).position(|at| at == feature);
        let mut redefined = Vec::new();
        for general in self.generals(owner)? {
            let features = if ast[general].ty.is_definition() {
                self.definition_features(general, &mut HashSet::new())?
            } else {
                self.features_of(Some(general), true)?
            };
            redefined.extend(features.into_iter().filter(|other| alike(*other)).nth(place.unwrap_or(0)));
        }
        Ok(redefined.into_iter().filter(|other| *other != feature).collect())
    }

    /// What an element specializes, as written: its type and supertypes, and what it
    /// subsets, redefines or refers to.
    fn generals(&mut self, element: NodeId) -> R<Vec<NodeId>> {
        if let Some(generals) = self.generals.get(&element) {
            return Ok(generals.clone());
        }
        let (generals, whole) = self.in_full(|linker| linker.find_generals(element));
        let generals = generals?;
        if whole {
            self.generals.insert(element, generals.clone());
        }
        Ok(generals)
    }

    fn find_generals(&mut self, element: NodeId) -> R<Vec<NodeId>> {
        let ast = self.ast;
        if ast[element].ty.is_definition() {
            let mut generals = self.written_supertypes(element)?;
            for supertype in ast.references_of(element, Prop::Supertypes) {
                generals.extend(self.follow(Some(supertype))?);
            }
            return Ok(generals);
        }
        let mut generals: Vec<NodeId> = self.type_of(element)?.into_iter().collect();
        generals.extend(self.written_types(element)?);
        for prop in [Prop::Subsets, Prop::References, Prop::Redefines, Prop::Reference] {
            for chain in ast.texts(element, prop) {
                generals.extend(self.resolve_chain(element, chain)?);
            }
        }
        for prop in [Prop::Target, Prop::Requirement] {
            let end = ast.child(element, prop).filter(|end| ast[*end].ty == Type::ConnectorEnd);
            let last = end.and_then(|end| ast.references_of(end, Prop::Segments).pop());
            generals.extend(self.follow(last)?);
        }
        Ok(generals)
    }

    /// A chain written as text, `a.b.c`, resolved from where its feature stands. It
    /// never names the feature itself: `part :>> engine` redefines another engine.
    fn resolve_chain(&mut self, feature: NodeId, chain: &'a str) -> R<Option<NodeId>> {
        if let Some(found) = self.chains.get(&(feature, chain)) {
            return Ok(*found);
        }
        let (found, whole) = self.in_full(|linker| linker.follow_chain(feature, chain));
        let found = found?;
        if whole {
            self.chains.insert((feature, chain), found);
        }
        Ok(found)
    }

    fn follow_chain(&mut self, feature: NodeId, chain: &str) -> R<Option<NodeId>> {
        let mut names = chain.split('.');
        let first = names.next().unwrap_or("");
        let mut found = self.resolve(feature, first, None, Some(feature))?;
        for name in names {
            found = match found {
                Some(current) if current != feature => self.feature_named(Some(current), name)?,
                _ => None,
            };
        }
        Ok(found.filter(|found| *found != feature))
    }

    /// What a usage is typed by, where that is a reference ortho resolves.
    fn type_of(&mut self, feature: NodeId) -> R<Option<NodeId>> {
        let reference = self.ast.reference_of(feature, Prop::Type);
        self.follow(reference)
    }

    /// What a usage is typed by where ortho keeps that as written: `in c : Counter`, a
    /// view's type, and every type after the first.
    fn written_types(&mut self, feature: NodeId) -> R<Vec<NodeId>> {
        let ast = self.ast;
        let first = if ast.reference_of(feature, Prop::Type).is_none() { ast.text(feature, Prop::Type) } else { None };
        let written =
            first.into_iter().chain(ast.texts(feature, Prop::Definition)).chain(ast.texts(feature, Prop::Types));
        let mut found = Vec::new();
        for name in written {
            let name = name.strip_prefix('~').unwrap_or(name);
            found.extend(self.resolve(feature, name, Some(Kind::Definition), Some(feature))?);
        }
        Ok(found)
    }

    /// A definition's features, and those of the definitions it specializes.
    fn definition_features(&mut self, definition: NodeId, seen: &mut HashSet<NodeId>) -> R<Vec<NodeId>> {
        if !seen.insert(definition) {
            return Ok(Vec::new());
        }
        let mut features = own_features(self.ast, definition);
        for supertype in self.ast.references_of(definition, Prop::Supertypes) {
            if let Some(resolved) = self.follow(Some(supertype))? {
                features.extend(self.definition_features(resolved, seen)?);
            }
        }
        for supertype in self.written_supertypes(definition)? {
            features.extend(self.definition_features(supertype, seen)?);
        }
        Ok(features)
    }

    /// What a definition specializes where ortho keeps that as written, `requirement def
    /// Strict :> Limit`, and not as references.
    fn written_supertypes(&mut self, definition: NodeId) -> R<Vec<NodeId>> {
        if !self.ast.references_of(definition, Prop::Supertypes).is_empty() {
            return Ok(Vec::new());
        }
        let from = self.ast[definition].parent.unwrap_or(definition);
        let mut found = Vec::new();
        for name in self.ast.texts(definition, Prop::Supertypes) {
            found.extend(self.resolve(from, name, None, Some(definition))?);
        }
        Ok(found)
    }

    /// Features a definition inherits through `:>` but does not declare itself.
    /// Locally declared members shadow inherited ones, so only genuinely inherited
    /// names are added.
    fn inherited_features(&mut self, definition: NodeId) -> R<Vec<NodeId>> {
        let ast = self.ast;
        let mut taken: HashSet<Option<&str>> =
            own_features(ast, definition).iter().map(|f| effective_name(ast, *f)).collect();
        let mut inherited = Vec::new();
        let mut supertypes = self.written_supertypes(definition)?;
        for supertype in ast.references_of(definition, Prop::Supertypes) {
            supertypes.extend(self.follow(Some(supertype))?);
        }
        for resolved in supertypes {
            for feature in self.definition_features(resolved, &mut HashSet::new())? {
                let name = effective_name(ast, feature);
                if name.is_some_and(|name| !name.is_empty()) && taken.insert(name) {
                    inherited.push(feature);
                }
            }
        }
        Ok(inherited)
    }

    fn fits(&self, node: NodeId, kind: Option<Kind>) -> bool {
        kind.is_none_or(|kind| kind.fits(self.ast[node].ty))
    }

    fn answers_to(&self, node: NodeId, name: &str) -> bool {
        effective_name(self.ast, node) == Some(name) || self.ast.text(node, Prop::ShortName) == Some(name)
    }

    // ------------------------------------------------------------ For an editor

    /// What each name of a chain names, as SysML v2 reads it where it is written:
    /// `Pkg::Engine.speed` names a package, a member of it and a feature of that. A
    /// name after `::` is a member of the one before, after `.` a feature of it. The
    /// first is never `exclude`, as `part :>> engine` names another engine, and the
    /// last is a definition when one is asked for.
    pub fn names_in_chain(
        &mut self,
        written: Written,
        names: &[(bool, &str)],
        exclude: Option<NodeId>,
        definition: bool,
    ) -> Vec<Option<NodeId>> {
        let (from, in_body) = match written {
            Written::On(element) => (element, false),
            Written::In(element) => (element, true),
        };
        let mut found = Vec::with_capacity(names.len());
        let mut current: Option<NodeId> = None;
        for (i, (dotted, name)) in names.iter().enumerate() {
            let kind = (definition && i == names.len() - 1).then_some(Kind::Definition);
            let next = match current {
                _ if i == 0 => self.look_up_in(from, name, kind, exclude, in_body).ok().flatten(),
                Some(at) if *dotted => self.feature_named(Some(at), name).ok().flatten(),
                Some(at) => self.visible_member(at, name, kind, exclude, &mut HashSet::new(), false).ok().flatten(),
                None => None,
            };
            found.push(next);
            current = next;
        }
        found
    }

    /// What a name written in the body of `namespace` names: a definition only, when
    /// one is asked for.
    pub fn named_in(&mut self, namespace: NodeId, name: &str, definition: bool) -> Option<NodeId> {
        self.names_in_chain(Written::In(namespace), &[(false, name)], None, definition)[0]
    }

    /// What `name` names among what a namespace shows outside: `Pkg::name`.
    pub fn member_of(&mut self, namespace: NodeId, name: &str) -> Option<NodeId> {
        self.visible_member(namespace, name, None, None, &mut HashSet::new(), false).ok().flatten()
    }

    /// The parameter `name` of what an invocation invokes: `v` in `Double(v = 2)`.
    pub fn parameter_named(&mut self, invoked: NodeId, name: &str) -> Option<NodeId> {
        let features = if self.ast[invoked].ty.is_definition() {
            self.definition_features(invoked, &mut HashSet::new())
        } else {
            self.features_of(Some(invoked), true)
        };
        features.unwrap_or_default().into_iter().find(|feature| self.answers_to(*feature, name))
    }

    /// The features a chain may go on with after `feature`: its own, its type's and
    /// those of what it subsets, references or redefines.
    pub fn features_after(&mut self, feature: NodeId) -> Vec<NodeId> {
        self.features_of(Some(feature), true).unwrap_or_default()
    }

    fn top_level_elements(&mut self) -> &HashMap<&'a str, NodeId> {
        let (ast, roots) = (self.ast, self.roots);
        self.top_level.get_or_insert_with(|| {
            let mut elements = HashMap::new();
            for root in roots {
                // Only what has a name of its own is indexed, whatever else it answers to.
                for node in ast.contents(*root).into_iter().filter(|node| ast.text(*node, Prop::Name).is_some()) {
                    for name in [effective_name(ast, node), ast.text(node, Prop::ShortName)].into_iter().flatten() {
                        if !name.is_empty() {
                            elements.entry(name).or_insert(node);
                        }
                    }
                }
            }
            elements
        })
    }
}

/// Where a name an editor asks about is written: on an element, as its type or what
/// it subsets, where what the element inherits is not visible; or in an element's
/// body, where it is.
#[derive(Clone, Copy)]
pub enum Written {
    On(NodeId),
    In(NodeId),
}

/// The path that names a requirement from anywhere: its package's qualified name,
/// then the requirements it is nested in, with dots: `Requirements::brewTime.heatUp`.
fn requirement_path(ast: &Ast, requirement: NodeId) -> String {
    let mut top = requirement;
    let mut chain = vec![effective_name(ast, requirement).unwrap_or("")];
    while let Some(parent) = ast[top].parent.filter(|parent| is_requirement(ast, *parent)) {
        chain.push(effective_name(ast, parent).unwrap_or(""));
        top = parent;
    }
    chain.reverse();
    let dotted = chain.join(".");
    match ast[top].parent.map(|owner| qualified_name(ast, owner)).filter(|owner| !owner.is_empty()) {
        Some(owner) => format!("{owner}::{dotted}"),
        None => dotted,
    }
}

/// ` Did you mean 'grindBeans' or 'grindBeams'?`, or nothing where no name is close.
pub(super) fn did_you_mean(names: &[impl std::fmt::Display]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("'{name}'")).collect();
    if quoted.is_empty() { String::new() } else { format!(" Did you mean {}?", quoted.join(" or ")) }
}

/// The names closest to `written`, at most three: those the fewest letters away,
/// ignoring case, and no further than about a third of the name, so a short name
/// does not pull in unrelated ones.
pub(super) fn closest_names<'n>(written: &str, names: &[&'n str]) -> Vec<&'n str> {
    let written_lower = written.to_lowercase();
    let limit = (written.chars().count() / 3).max(1);
    let distances: Vec<(usize, &str)> = names
        .iter()
        .map(|name| (edit_distance(&written_lower, &name.to_lowercase()), *name))
        .filter(|(distance, _)| *distance <= limit)
        .collect();
    let Some(best) = distances.iter().map(|(distance, _)| *distance).min() else {
        return Vec::new();
    };
    distances.into_iter().filter(|(distance, _)| *distance == best).map(|(_, name)| name).take(3).collect()
}

/// How many letters have to be inserted, deleted or replaced to turn `a` into `b`.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut current = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let replace = previous[j] + usize::from(ca != *cb);
            current.push(replace.min(previous[j + 1] + 1).min(current[j] + 1));
        }
        previous = current;
    }
    previous[b.len()]
}

/// Whether a feature is typed by its value alone: it says nothing else of what it is,
/// and has no direction.
pub(super) fn is_typed_by_value(ast: &Ast, feature: NodeId) -> bool {
    use Prop::*;
    let declares = [Type, Types, Definition, Subsets, Redefines, References, Reference, Direction];
    ast.child(feature, Value).is_some() && !declares.iter().any(|prop| ast.flag(feature, *prop))
}

fn is_parameter(ast: &Ast, feature: NodeId) -> bool {
    ast[feature].ty == Type::SubjectUsage || ast.text(feature, Prop::Direction).is_some()
}

fn is_objective(ast: &Ast, feature: NodeId) -> bool {
    ast[feature].ty == Type::OtherUsage && ast.text(feature, Prop::Kind) == Some("objective")
}

/// What a member declares: itself, or the action of a state's `do action heat`, which is
/// the state's own, as one declared without `do` is (§7.18.2).
fn declared_in(ast: &Ast, member: NodeId) -> NodeId {
    let action = if ast[member].ty == Type::StateAction { ast.child(member, Prop::Action) } else { None };
    action.unwrap_or(member)
}

/// Whether a member is `then heating;`, which names where a succession goes and
/// declares nothing (§7.17.4, §7.18.2), though ortho's parser keeps it as a usage.
pub(super) fn is_succession_target(ast: &Ast, member: NodeId) -> bool {
    ast[member].ty == Type::DefaultUsage
        && ast.flag(member, Prop::Then)
        && ast[member].fields.iter().all(|field| matches!(field.prop, Prop::Then | Prop::Name))
}

/// A usage's own features: its members, what a flow carries or an `accept` accepts, and a
/// connection's named ends.
fn own_features(ast: &Ast, node: NodeId) -> Vec<NodeId> {
    let members = ast.children(node, Prop::Members).map(|member| declared_in(ast, member));
    let carried = ast.child(node, Prop::Payload).or_else(|| ast.child(node, Prop::Accepted));
    let payload = carried.filter(|payload| ast[*payload].ty == Type::PayloadFeature);
    let declared = members.filter(|member| ast[*member].ty.is_feature() && !is_succession_target(ast, *member));
    let mut features: Vec<NodeId> = declared.chain(payload).collect();
    // A connector's end may be named: `connect wheel ::> axle.wheel to ...`.
    let ends = [ast.child(node, Prop::Source), ast.child(node, Prop::Target)]
        .into_iter()
        .flatten()
        .chain(ast.children(node, Prop::Ends));
    features.extend(ends.filter(|end| {
        ast[*end].ty == Type::ConnectorEnd && ast.text(*end, Prop::Name).is_some_and(|name| !name.is_empty())
    }));
    features
}
