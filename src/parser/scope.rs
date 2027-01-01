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

/// A reference resolved, in the order its file's references were.
#[derive(Debug)]
pub struct Logged {
    pub reference: RefId,
    /// Its place in its list, when it was resolved in its turn rather than on demand.
    pub index: Option<usize>,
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
    /// Namespaces whose import is being resolved. A lookup does not consult their
    /// imports, which would be resolving the import by itself.
    resolving_imports: HashSet<NodeId>,
    /// Aliases being followed, so one naming itself ends rather than loops.
    following_aliases: HashSet<NodeId>,
    /// Features whose features are being gathered, so one subsetting itself ends: one
    /// set for each reference being resolved, since resolving one can set off
    /// resolving another, which needs the same features afresh.
    gatherings: Vec<HashSet<NodeId>>,
    /// References being resolved. A lookup does not follow one, which would be
    /// resolving it by itself: a usage's type is not looked for among the features
    /// that type gives it.
    linking: HashSet<RefId>,
    /// References that named nothing and were reported for it.
    reported: HashSet<RefId>,
}

impl<'a> Linker<'a> {
    pub fn new(ast: &'a Ast, roots: &'a [NodeId]) -> Linker<'a> {
        Linker {
            ast,
            roots,
            links: HashMap::new(),
            logs: roots.iter().map(|_| Vec::new()).collect(),
            top_level: None,
            resolving_imports: HashSet::new(),
            following_aliases: HashSet::new(),
            gatherings: vec![HashSet::new()],
            linking: HashSet::new(),
            reported: HashSet::new(),
        }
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
        self.logs[file].push(Logged { reference, index, error });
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
            let quoted: Vec<String> = closest.iter().map(|name| format!("'{name}'")).collect();
            return format!(" Did you mean {}?", quoted.join(" or "));
        }
        const SHOWN: usize = 8;
        let owner = self.ast.reference_text(segments[index - 1]);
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
        let quoted: Vec<String> = closest
            .iter()
            .flat_map(|name| &paths[name])
            .filter(|path| path.as_str() != text)
            .map(|path| format!("'{path}'"))
            .collect();
        if quoted.is_empty() { String::new() } else { format!(" Did you mean {}?", quoted.join(" or ")) }
    }

    fn prop_of(&self, reference: RefId) -> Prop {
        self.ast[reference.node].fields[reference.field as usize].prop
    }

    /// What a reference names, resolving it if nothing has yet.
    fn target_of(&mut self, reference: RefId) -> R<Option<NodeId>> {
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
            Some(reference) if !self.linking.contains(&reference) => self.target_of(reference),
            _ => Ok(None),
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
                self.while_linking(reference, |linker| linker.feature_named(previous, text))?
            } else {
                self.while_linking(reference, |linker| linker.resolve(container, text, Some(Kind::Feature), None))?
            }
        } else {
            let kind = Kind::of(ty, self.prop_of(reference));
            let importer = if ty == Type::ImportDecl { self.ast[container].parent } else { None };
            self.while_linking(reference, |linker| {
                linker.without_imports_of(importer, |linker| linker.resolve(container, text, Some(kind), None))
            })?
        };
        if let Some(found) = found
            && text.is_empty()
        {
            return Err(format!("Node at path {} has no name.", self.ast.node_path(found)));
        }
        Ok(found)
    }

    fn while_linking(
        &mut self,
        reference: RefId,
        look_up: impl FnOnce(&mut Self) -> R<Option<NodeId>>,
    ) -> R<Option<NodeId>> {
        self.linking.insert(reference);
        self.gatherings.push(HashSet::new());
        let found = look_up(self);
        self.gatherings.pop();
        self.linking.remove(&reference);
        found
    }

    fn without_imports_of(
        &mut self,
        namespace: Option<NodeId>,
        look_up: impl FnOnce(&mut Self) -> R<Option<NodeId>>,
    ) -> R<Option<NodeId>> {
        let Some(namespace) = namespace.filter(|namespace| !self.resolving_imports.contains(namespace)) else {
            return look_up(self);
        };
        self.resolving_imports.insert(namespace);
        let found = look_up(self);
        self.resolving_imports.remove(&namespace);
        found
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
            found = self.visible_member(current, segment, fits(i), &mut HashSet::new(), false)?;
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
            if let Some(found) = self.owned_member(current, name, kind, inherited, Some(from), exclude)? {
                return Ok(Some(found));
            }
            if let Some(found) = self.imported(current, name, kind, false, &mut HashSet::new())? {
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
        seen: &mut HashSet<NodeId>,
        all: bool,
    ) -> R<Option<NodeId>> {
        if let Some(found) = self.owned_member(namespace, name, kind, true, None, None)? {
            return Ok(Some(found));
        }
        self.imported(namespace, name, kind, !all, seen)
    }

    /// An unnamed element takes its name from what it refers to, so it does not
    /// answer that reference itself: `perform fly` names fly.
    fn eligible(&self, member: NodeId, from: Option<NodeId>, exclude: Option<NodeId>) -> bool {
        // A name used in an expression, `x` in `= x + 1` or `f(x = 1)`, declares nothing.
        if Some(member) == exclude
            || matches!(self.ast[member].ty, Type::FeatureReferenceExpression | Type::Argument)
            || is_succession_target(self.ast, member)
        {
            return false;
        }
        let Some(from) = from else {
            return true;
        };
        if self.ast.text(member, Prop::Name).is_some() {
            return true;
        }
        let mut container = Some(from);
        while let Some(current) = container {
            if current == member {
                return false;
            }
            container = self.ast[current].parent;
        }
        true
    }

    fn owned_member(
        &mut self,
        namespace: NodeId,
        name: &str,
        kind: Option<Kind>,
        inherited: bool,
        from: Option<NodeId>,
        exclude: Option<NodeId>,
    ) -> R<Option<NodeId>> {
        for member in self.ast.contents(namespace) {
            let member = declared_in(self.ast, member);
            if !self.eligible(member, from, exclude) {
                continue;
            }
            if self.ast[member].ty == Type::AliasMember {
                if self.answers_to(member, name)
                    && let Some(target) = self.aliased(member)?
                    && self.fits(target, kind)
                {
                    return Ok(Some(target));
                }
            } else if self.answers_to(member, name) && self.fits(member, kind) {
                return Ok(Some(member));
            }
        }
        // A definition's body sees what it inherits, a usage's what its type has. A
        // perform's target is not followed: the name may be part of it.
        let ty = self.ast[namespace].ty;
        let reachable = if !inherited {
            Vec::new()
        } else if ty.is_definition() && exclude.is_some_and(|own| self.ast[own].parent == Some(namespace)) {
            // What `attribute :>> limit` names is what it hides from everything else.
            self.definition_features(namespace, &mut HashSet::new())?
        } else if ty.is_definition() {
            self.inherited_features(namespace)?
        } else if ty.is_feature() {
            self.features_of(Some(namespace), false)?
        } else {
            Vec::new()
        };
        let eligible = |linker: &Self, feature: NodeId| {
            linker.eligible(feature, from, exclude) && linker.answers_to(feature, name) && linker.fits(feature, kind)
        };
        Ok(reachable.into_iter().find(|feature| eligible(self, *feature)))
    }

    fn aliased(&mut self, alias: NodeId) -> R<Option<NodeId>> {
        if !self.following_aliases.insert(alias) {
            return Ok(None);
        }
        let container = self.ast[alias].parent.unwrap();
        let target = self.ast.text(alias, Prop::Target).unwrap_or("");
        let found = self.resolve(container, target, None, None);
        self.following_aliases.remove(&alias);
        found
    }

    /// What a namespace's imports bring in: `Pkg::Element` that element, under the
    /// name the import gives it, `Pkg::*` the members of Pkg, and `::**` everything
    /// nested below as well. An import of a package ortho does not have, such as the
    /// standard library's, brings in nothing.
    fn imported(
        &mut self,
        namespace: NodeId,
        name: &str,
        kind: Option<Kind>,
        public_only: bool,
        seen: &mut HashSet<NodeId>,
    ) -> R<Option<NodeId>> {
        if seen.contains(&namespace) || self.resolving_imports.contains(&namespace) {
            return Ok(None);
        }
        seen.insert(namespace);
        let imports: Vec<NodeId> = self.ast.children(namespace, Prop::Imports).collect();
        for import in imports {
            if public_only && self.ast.text(import, Prop::Visibility) != Some("public") {
                continue;
            }
            let reference = self.ast.reference_of(import, Prop::Target);
            let Some(target) = self.follow(reference)? else {
                continue;
            };
            // An alias imported by name brings in what it names, under its own name.
            let written = self.ast.text(import, Prop::Target).unwrap_or("");
            let imported_name = written.rsplit("::").next().unwrap_or(written);
            let mut found = if self.ast.flag(import, Prop::Wildcard) {
                let all = self.ast.flag(import, Prop::All);
                self.visible_member(target, name, kind, seen, all)?
            } else if (self.answers_to(target, name) || imported_name == name) && self.fits(target, kind) {
                Some(target)
            } else {
                None
            };
            if found.is_none() && self.ast.flag(import, Prop::Recursive) {
                found = self.nested_member(target, name, kind, seen)?;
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
        seen: &mut HashSet<NodeId>,
    ) -> R<Option<NodeId>> {
        if let Some(found) = self.visible_member(namespace, name, kind, seen, false)? {
            return Ok(Some(found));
        }
        for member in self.ast.contents(namespace) {
            if let Some(found) = self.nested_member(member, name, kind, seen)? {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }

    /// A feature of a feature, or an alias declared among them.
    fn feature_named(&mut self, feature: Option<NodeId>, name: &str) -> R<Option<NodeId>> {
        let features = self.features_of(feature, true)?;
        if let Some(found) = features.into_iter().find(|found| self.answers_to(*found, name)) {
            return Ok(Some(found));
        }
        let Some(feature) = feature else {
            return Ok(None);
        };
        let ty = self.type_of(feature)?;
        let own = self.ast.children(feature, Prop::Aliases);
        let aliases: Vec<NodeId> =
            own.chain(ty.into_iter().flat_map(|ty| self.ast.children(ty, Prop::Aliases))).collect();
        match aliases.into_iter().find(|alias| self.answers_to(*alias, name)) {
            Some(alias) => self.aliased(alias),
            None => Ok(None),
        }
    }

    /// A feature's features: its own, those of its type and the type's supertypes,
    /// and those of what it subsets, references or redefines: a perform
    /// `perform action takePhoto references takePicture` has takePicture's.
    fn features_of(&mut self, feature: Option<NodeId>, through_target: bool) -> R<Vec<NodeId>> {
        let Some(feature) = feature else {
            return Ok(Vec::new());
        };
        if !self.gatherings.last_mut().unwrap().insert(feature) {
            return Ok(Vec::new());
        }
        let features = self.gather_features(feature, through_target);
        self.gatherings.last_mut().unwrap().remove(&feature);
        features
    }

    fn gather_features(&mut self, feature: NodeId, through_target: bool) -> R<Vec<NodeId>> {
        let ast = self.ast;
        let ty = self.type_of(feature)?;
        let mut features = own_features(ast, feature);
        if let Some(ty) = ty {
            features.extend(self.definition_features(ty, &mut HashSet::new())?);
        }
        // What a usage is typed by where ortho keeps the type as written, `in c : Counter`.
        let written_type =
            if ast.reference_of(feature, Prop::Type).is_none() { ast.text(feature, Prop::Type) } else { None };
        for name in written_type.into_iter().chain(ast.texts(feature, Prop::Types)) {
            let name = name.strip_prefix('~').unwrap_or(name);
            let from = ast[feature].parent.unwrap_or(feature);
            if let Some(definition) = self.resolve(from, name, None, None)? {
                features.extend(self.definition_features(definition, &mut HashSet::new())?);
            }
        }
        for prop in [Prop::Subsets, Prop::References, Prop::Redefines] {
            for chain in ast.texts(feature, prop) {
                let related = self.resolve_chain(feature, chain)?;
                features.extend(self.features_of(related, true)?);
            }
        }
        // `do heatWater;` stands for `do action references heatWater;` (§7.18.2).
        if ast[feature].ty == Type::StateAction
            && let Some(chain) = ast.text(feature, Prop::Reference)
        {
            let related = self.resolve_chain(feature, chain)?;
            features.extend(self.features_of(related, true)?);
        }
        if through_target && ast[feature].ty == Type::PerformUsage {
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
        // A connector's named end has the features of what it references.
        if ast[feature].ty == Type::ConnectorEnd {
            let last = ast.references_of(feature, Prop::Segments).pop();
            let followed = self.follow(last)?;
            features.extend(self.features_of(followed, true)?);
        }
        Ok(features)
    }

    /// A chain written as text, `a.b.c`, resolved from where its feature stands. It
    /// never names the feature itself: `part :>> engine` redefines another engine.
    fn resolve_chain(&mut self, feature: NodeId, chain: &str) -> R<Option<NodeId>> {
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
                Some(at) => self.visible_member(at, name, kind, &mut HashSet::new(), false).ok().flatten(),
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
        self.visible_member(namespace, name, None, &mut HashSet::new(), false).ok().flatten()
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

/// The names closest to `written`, at most three: those the fewest letters away,
/// ignoring case, and no further than about a third of the name, so a short name
/// does not pull in unrelated ones.
fn closest_names<'n>(written: &str, names: &[&'n str]) -> Vec<&'n str> {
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

/// What a member declares: itself, or the action of a state's `do action heat`, which is
/// the state's own, as one declared without `do` is (§7.18.2).
fn declared_in(ast: &Ast, member: NodeId) -> NodeId {
    let action = if ast[member].ty == Type::StateAction { ast.child(member, Prop::Action) } else { None };
    action.unwrap_or(member)
}

/// Whether a member is `then heating;`, which names where a succession goes and
/// declares nothing (§7.17.4, §7.18.2), though ortho's parser keeps it as a usage.
fn is_succession_target(ast: &Ast, member: NodeId) -> bool {
    ast[member].ty == Type::DefaultUsage
        && ast.flag(member, Prop::Then)
        && ast[member].fields.iter().all(|field| matches!(field.prop, Prop::Then | Prop::Name))
}

/// A usage's own features: its members, what a flow carries, and a connection's named ends.
fn own_features(ast: &Ast, node: NodeId) -> Vec<NodeId> {
    let members = ast.children(node, Prop::Members).map(|member| declared_in(ast, member));
    let payload = ast.child(node, Prop::Payload).filter(|payload| ast[*payload].ty == Type::PayloadFeature);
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
