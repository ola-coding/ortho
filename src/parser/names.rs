//! Names that name nothing, which the standard makes an error wherever they are written
//! (KerML §8.2.3.5.1): a type, what a usage subsets, redefines or refers to, an end, a
//! name in an expression. ortho resolves the names its views follow as references
//! (`scope.rs`) and keeps the others as written; those are read here as SysML v2 reads
//! them, for an editor too, which goes to what they name.
//!
//! ortho does not load the standard library, only its names, so what may come from it
//! is not reported: refusing a valid model is worse than missing a typo.
use super::ast::{Ast, NodeId, Prop, RefId, Type, Value};
use super::scope::{Linker, Logged, Written, closest_names, did_you_mean, is_succession_target, is_typed_by_value};
use crate::model::evaluate::{measures_a_number, unknown_unit};
use crate::model::expression::{chain_of, owner_of};
use crate::model::graph::effective_name;
use crate::model::library::{BASES, LIBRARY, LibraryPackage};
use crate::model::units::{QUANTITIES, QUANTITY_VALUE_TYPES};
use std::collections::HashSet;

// ------------------------------------------------------------ Names as written

pub fn is_name_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The end of the name at `start`, plain or quoted, or of the one character there if
/// it is not a name.
pub fn name_end(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let mut i = start;
    if bytes.get(i) == Some(&b'\'') {
        i += 1;
        while i < bytes.len() && bytes[i] != b'\'' && bytes[i] != b'\n' {
            i += if bytes[i] == b'\\' { 2 } else { 1 };
        }
        return (i + 1).min(bytes.len());
    }
    while i < bytes.len() && is_name_char(bytes[i]) {
        i += 1;
    }
    if i == start && i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
    i
}

/// A name without its quotes: `'Brew time'` is `Brew time`.
pub fn unquoted(written: &str) -> String {
    match written.strip_prefix('\'').and_then(|inner| inner.strip_suffix('\'')) {
        Some(inner) => inner.replace("\\'", "'").replace("\\\\", "\\"),
        None => written.to_string(),
    }
}

/// One name of a chain as written: where it is, and whether a `.` comes before it.
#[derive(Clone)]
pub struct NameWritten {
    pub dotted: bool,
    pub start: usize,
    pub end: usize,
    pub name: String,
}

/// The names of the chain written at `start`, `Pkg::Engine.speed`, after a `~` if it
/// is conjugated or a `#` if it is a metadata keyword; with `dots`, the names after
/// each `.` too.
pub fn names_at(text: &str, start: usize, dots: bool) -> Vec<NameWritten> {
    let bytes = text.as_bytes();
    let starts_name =
        |at: usize| bytes.get(at).is_some_and(|&b| (is_name_char(b) && !b.is_ascii_digit()) || b == b'\'');
    let past_space = |at: usize| at + text[at..].len() - text[at..].trim_start().len();
    let mut at = start;
    if matches!(bytes.get(at), Some(b'~' | b'#')) {
        at = past_space(at + 1);
    }
    let mut names = Vec::new();
    let mut dotted = false;
    while starts_name(at) {
        let end = name_end(text, at);
        names.push(NameWritten { dotted, start: at, end, name: unquoted(&text[at..end]) });
        let sign = past_space(end);
        let next = if text[sign..].starts_with("::") {
            dotted = false;
            past_space(sign + 2)
        } else if dots && bytes.get(sign) == Some(&b'.') {
            dotted = true;
            past_space(sign + 1)
        } else {
            break;
        };
        at = next;
    }
    names
}

/// A name ortho keeps as written, or a chain of them, and where its first is looked up.
pub struct Naming {
    node: NodeId,
    pub names: Vec<NameWritten>,
    /// The first of `names` written here: in `a.b.c` of an expression each name after a
    /// dot is a node of its own.
    pub own: usize,
    from: Written,
    exclude: Option<NodeId>,
    wanted: Wanted,
    prop: Prop,
}

#[derive(Clone, Copy, PartialEq)]
enum Wanted {
    Definition,
    Feature,
    Member,
    /// The last name is a parameter of what the others invoke: `v` in `Double(v = 2)`.
    Parameter,
}

impl Naming {
    /// What each name names.
    pub fn targets(&self, linker: &mut Linker) -> Vec<Option<NodeId>> {
        let chain: Vec<(bool, &str)> = self.names.iter().map(|name| (name.dotted, name.name.as_str())).collect();
        if self.wanted != Wanted::Parameter {
            return linker.names_in_chain(self.from, &chain, self.exclude, self.wanted == Wanted::Definition);
        }
        let (parameter, invoked) = chain.split_last().unwrap();
        let mut found = linker.names_in_chain(self.from, invoked, self.exclude, false);
        let named = found.last().copied().flatten().and_then(|invoked| linker.parameter_named(invoked, parameter.1));
        found.push(named);
        found
    }
}

/// The names `node` has that ortho keeps as written.
pub fn namings(ast: &Ast, node: NodeId, text: &str) -> Vec<Naming> {
    let mut found = Vec::new();
    let mut add = |prop: Prop, names: Vec<NameWritten>, own: usize, from: Written, wanted: Wanted| {
        if names.len() > own {
            // What is written on an element never names the element itself.
            let exclude = if let Written::On(written_on) = from { Some(written_on) } else { None };
            found.push(Naming { node, names, own, from, exclude, wanted, prop });
        }
    };
    let ty = ast[node].ty;
    let written = |prop: Prop, dots: bool| {
        let field = ast[node].fields.iter().rev().find(|field| field.prop == prop);
        field.map_or(Vec::new(), |field| names_at(text, field.offset as usize, dots))
    };
    match ty {
        // A name in an expression is looked up where the expression is written.
        Type::FeatureReferenceExpression | Type::FeatureChainExpression => {
            let names = chain_written(ast, node, text).unwrap_or_default();
            let own = if ty == Type::FeatureChainExpression { names.len().saturating_sub(1) } else { 0 };
            add(Prop::Name, names, own, Written::In(owner_of(ast, node)), Wanted::Member);
        }
        // Any type, and a feature is one: `istype Project::owner` (KerML §8.2.5.8.1).
        Type::ClassificationExpression | Type::ExtentExpression | Type::ConstructorExpression => {
            add(Prop::Type, written(Prop::Type, false), 0, Written::In(owner_of(ast, node)), Wanted::Member);
        }
        Type::InvocationOperation => {
            for prop in [Prop::Function, Prop::Reference] {
                add(prop, written(prop, false), 0, Written::In(owner_of(ast, node)), Wanted::Member);
            }
        }
        Type::Argument => {
            let invoked = ast[node].parent.and_then(|call| invoked_by(ast, call, text));
            if let (Some(mut names), [argument]) = (invoked, &written(Prop::Name, false)[..]) {
                let own = names.len();
                names.push(argument.clone());
                add(Prop::Name, names, own, Written::In(owner_of(ast, node)), Wanted::Parameter);
            }
        }
        Type::Multiplicity => {
            for prop in [Prop::Lower, Prop::Upper] {
                add(prop, written(prop, false), 0, Written::In(ast[node].parent.unwrap_or(node)), Wanted::Member);
            }
        }
        _ => {
            for field in ast[node].fields.iter().filter(|field| matches!(field.value, Value::Text(_))) {
                let wanted = match field.prop {
                    Prop::Type | Prop::Types | Prop::Definition | Prop::Supertypes => Wanted::Definition,
                    Prop::Subsets | Prop::Redefines | Prop::References | Prop::Crosses | Prop::Reference => {
                        Wanted::Feature
                    }
                    Prop::Chain | Prop::Left | Prop::Right | Prop::Performed => Wanted::Feature,
                    Prop::About | Prop::Target => Wanted::Member,
                    // `#Safety part brake;`, from inside what it annotates.
                    Prop::PrefixMetadata => {
                        add(
                            field.prop,
                            names_at(text, field.offset as usize, false),
                            0,
                            Written::In(node),
                            Wanted::Member,
                        );
                        continue;
                    }
                    // `then heating;` names what comes next, and `@Safety { level = 2; }` a
                    // feature of `Safety` (§8.2.2.27).
                    Prop::Name if is_succession_target(ast, node) || is_metadata_feature(ast, node) => Wanted::Feature,
                    _ => continue,
                };
                add(field.prop, names_at(text, field.offset as usize, true), 0, Written::On(node), wanted);
            }
        }
    }
    found
}

/// The names of `tank.volume` in an expression. None after anything but a name, whose
/// features ortho does not know: `f(x).volume`.
fn chain_written(ast: &Ast, node: NodeId, text: &str) -> Option<Vec<NameWritten>> {
    let offset = |prop: Prop| ast[node].fields.iter().find(|field| field.prop == prop).map(|f| f.offset as usize);
    match ast[node].ty {
        Type::FeatureReferenceExpression => Some(names_at(text, offset(Prop::Name)?, false)),
        Type::FeatureChainExpression => {
            let source = ast.child(node, Prop::Source)?;
            if ast.flag(source, Prop::Invocation) {
                return None;
            }
            let mut names = chain_written(ast, source, text)?;
            let member = names_at(text, offset(Prop::Member)?, false).into_iter().next()?;
            names.push(NameWritten { dotted: true, ..member });
            Some(names)
        }
        _ => None,
    }
}

/// The names of what a call invokes: `Double` in `Double(v = 2)`, `Brew` in `new Brew(cups = 2)`.
fn invoked_by(ast: &Ast, call: NodeId, text: &str) -> Option<Vec<NameWritten>> {
    let prop = match ast[call].ty {
        Type::FeatureReferenceExpression | Type::FeatureChainExpression => return chain_written(ast, call, text),
        Type::ConstructorExpression => Prop::Type,
        Type::InvocationOperation => Prop::Function,
        _ => return None,
    };
    let field = ast[call].fields.iter().find(|field| field.prop == prop)?;
    Some(names_at(text, field.offset as usize, false))
}

/// Whether `node` is `level = 2;` in an annotation's body, which redefines a feature of
/// the metadata it is, with or without a `:>>` (`MetadataBodyUsage`).
fn is_metadata_feature(ast: &Ast, node: NodeId) -> bool {
    ast[node].ty == Type::DefaultUsage && ast[node].parent.is_some_and(|owner| ast[owner].ty == Type::MetadataUsage)
}

// ------------------------------------------------------------ Names that name nothing

/// A name that names nothing: where it is, and what to say.
pub struct Unknown {
    pub offset: usize,
    pub message: String,
}

/// What one file names that is nowhere: in the model, in the standard library, or
/// possibly in something else that names nothing and is reported itself.
pub fn unknown_names<'a>(
    ast: &'a Ast,
    root: NodeId,
    text: &str,
    log: &[Logged],
    linker: &mut Linker<'a>,
) -> Vec<Unknown> {
    let mut checker = Checker { ast, linker, looking_up: LookingUp::Other };
    let mut unknown: Vec<Unknown> = Vec::new();
    for logged in log {
        if let Some(message) = &logged.error
            && !checker.reference_may_name_nothing(logged)
        {
            let offset = ast[logged.reference.node].fields[logged.reference.field as usize].offset as usize;
            let name = ast.reference_text(logged.reference);
            let plain = segment_at(ast, logged.reference) == 0 && message.ends_with(&format!("'{name}'."));
            let hint = if plain { import_hint(name) } else { String::new() };
            unknown.push(Unknown { offset, message: format!("{message}{hint}") });
        }
    }
    let reported: HashSet<usize> = unknown.iter().map(|unknown| unknown.offset).collect();
    for node in ast.with_all_contents(root) {
        for naming in namings(ast, node, text) {
            let found = checker.unknown_in(&naming);
            unknown.extend(found.filter(|found| !reported.contains(&found.offset)));
        }
    }
    unknown.sort_by_key(|unknown| unknown.offset);
    unknown
}

struct Checker<'l, 'a> {
    ast: &'a Ast,
    linker: &'l mut Linker<'a>,
    looking_up: LookingUp,
}

/// What a name is looked up for, which cannot be what brings that name in: while a name
/// is looked up, what depends on it is not known yet (KerML §8.2.3.5.1).
#[derive(Clone, Copy, PartialEq)]
enum LookingUp {
    /// A name in an expression: a feature may be typed by the value it is given, and
    /// this node may be in that value.
    Expression(NodeId),
    Annotation,
    Expose,
    Other,
}

impl Checker<'_, '_> {
    fn unknown_in(&mut self, naming: &Naming) -> Option<Unknown> {
        let names = &naming.names;
        let found = naming.targets(self.linker);
        let mut at = found.iter().position(Option::is_none)?;
        // The names before these are written on a node of their own, and reported there.
        if at < naming.own {
            return None;
        }
        let container = match naming.from {
            Written::On(node) | Written::In(node) => node,
        };
        self.looking_up = match naming.from {
            _ if naming.prop == Prop::PrefixMetadata || self.ast[container].ty == Type::MetadataUsage => {
                LookingUp::Annotation
            }
            Written::In(_) => LookingUp::Expression(naming.node),
            _ => LookingUp::Other,
        };
        let qualified = names.iter().position(|name| name.dotted).unwrap_or(names.len());
        let previous = at.checked_sub(1).and_then(|before| found[before]);
        let path: Vec<&str> = names[..qualified].iter().map(|name| name.name.as_str()).collect();
        // In `SysML::PartUsge` it is the package's member that is nowhere.
        let mut package = None;
        while previous.is_none() && at + 1 < qualified && library_package(&path[..=at].join("::")).is_some() {
            package = Some(path[..=at].join("::"));
            at += 1;
        }
        let name = names[at].name.as_str();
        if at < qualified && self.is_the_librarys(container, previous, name, &path.join("::")) {
            return None;
        }
        let inside = matches!(naming.from, Written::In(_));
        let namespace = if inside { Some(container) } else { self.ast[container].parent };
        // `part engine :> engine;` names itself, where nothing else has the name.
        let declared = [Prop::Name, Prop::ShortName].iter().any(|prop| self.ast.text(container, *prop) == Some(name));
        let itself = at == 0 && !inside && declared && !matches!(naming.prop, Prop::Redefines | Prop::Name);
        if itself || (package.is_none() && self.may_be_unseen(previous, namespace, name)) {
            return None;
        }
        let wanted = match naming.wanted {
            Wanted::Definition => "Definition",
            Wanted::Member if !names[at].dotted => "Member",
            _ => "Feature",
        };
        let hint = match previous {
            Some(previous) if names[at].dotted => self.linker.feature_hint(previous, &names[at - 1].name, name),
            None => package.map_or_else(|| import_hint(name), |package| library_hint(&package, name)),
            _ => String::new(),
        };
        let message = match naming.from {
            Written::In(_) if measures_a_number(self.ast, naming.node) => {
                unknown_unit(&names.iter().map(|name| name.name.as_str()).collect::<Vec<_>>().join("::"))
            }
            _ => format!("Could not resolve reference to {wanted} named '{name}'.{hint}"),
        };
        Some(Unknown { offset: names[at].start, message })
    }

    /// Whether the name looked up is in the expression that gives `feature` its value.
    fn is_looked_up_in_value(&self, feature: NodeId) -> bool {
        let LookingUp::Expression(node) = self.looking_up else {
            return false;
        };
        let value = self.ast.child(feature, Prop::Value);
        value.is_some() && std::iter::successors(Some(node), |node| self.ast[*node].parent).any(|n| Some(n) == value)
    }

    /// As `unknown_in`, for a reference the linker resolved to nothing.
    fn reference_may_name_nothing(&mut self, logged: &Logged) -> bool {
        let ast = self.ast;
        let container = logged.reference.node;
        let text = ast.reference_text(logged.reference);
        if ast[container].ty == Type::ImportDecl {
            return is_library_path(ast, container, text);
        }
        if names_library_element(ast, container, text) {
            return true;
        }
        self.looking_up = match ast[container].ty {
            Type::Expose => LookingUp::Expose,
            Type::MetadataUsage => LookingUp::Annotation,
            _ => LookingUp::Other,
        };
        let at = segment_at(ast, logged.reference);
        if at > 0 {
            let feature = ast.reference_target(ast.references_of(container, Prop::Segments)[at - 1]);
            // After a segment that names nothing, which is reported, the next is not.
            return feature.is_none_or(|feature| self.may_have(feature, text, &mut HashSet::new()));
        }
        let names: Vec<(bool, &str)> = text.split("::").map(|name| (false, name)).collect();
        let found = self.linker.names_in_chain(Written::On(container), &names, Some(container), false);
        let Some(at) = found.iter().position(Option::is_none) else {
            return false;
        };
        let previous = at.checked_sub(1).and_then(|before| found[before]);
        // What a `perform x;` names is written on it, so it is looked up around it.
        let owner = ast[container].parent;
        let names_owner = owner.is_some_and(|owner| named_by(ast, owner).any(|end| end == container));
        let namespace = if names_owner { owner.and_then(|owner| ast[owner].parent) } else { owner };
        self.is_the_librarys(container, previous, names[at].1, text)
            || self.may_be_unseen(previous, namespace, names[at].1)
    }

    /// Whether `path` names an element of the library, or `name` one that `previous`, the
    /// package of the model named before it, passes on.
    fn is_the_librarys(&self, container: NodeId, previous: Option<NodeId>, name: &str, path: &str) -> bool {
        is_library_path(self.ast, container, path)
            || previous
                .is_some_and(|package| passes_on_from_library(self.ast, package, name, true, &mut HashSet::new()))
    }

    /// Whether `name`, of `previous` or else looked up from `namespace` outwards, may be
    /// one ortho does not see.
    fn may_be_unseen(&mut self, previous: Option<NodeId>, namespace: Option<NodeId>, name: &str) -> bool {
        match previous {
            Some(previous) => {
                self.may_have(previous, name, &mut HashSet::new())
                    || imports_nothing(self.ast, previous, Prop::Imports, true, &mut HashSet::new())
            }
            None => self.may_be_around(namespace, name),
        }
    }

    /// Whether a state has an action of its own name in place of the library's `doAction`:
    /// `do action heat;` redefines that (`checkActionUsageStateActionRedefinition`), and a
    /// redefined feature is not inherited.
    fn is_named_otherwise(&mut self, state: NodeId, name: &str) -> bool {
        let Some(kind @ ("entry" | "do" | "exit")) = name.strip_suffix("Action") else {
            return false;
        };
        let ast = self.ast;
        let features = self.linker.features_after(state);
        features.into_iter().any(|feature| {
            let declared = if ast[feature].ty == Type::StateAction { Some(feature) } else { ast[feature].parent };
            let is_named = effective_name(ast, feature).is_some_and(|own| !own.is_empty() && own != name);
            is_named
                && declared.is_some_and(|action| {
                    ast[action].ty == Type::StateAction && ast.text(action, Prop::Kind) == Some(kind)
                })
        })
    }

    /// Whether an annotation may give `node` a feature `name`: `#failure part def Leak;`
    /// specializes more than it says with a `metadata def failure :> SemanticMetadata`
    /// (§7.27.3).
    fn annotation_may_give(&mut self, node: NodeId, name: &str) -> bool {
        let ast = self.ast;
        let keywords = ast.texts(node, Prop::PrefixMetadata).map(|keyword| keyword.trim_start_matches('#'));
        let annotations = ast.children(node, Prop::Members).filter(|member| ast[*member].ty == Type::MetadataUsage);
        let types = annotations.filter_map(|annotation| ast.text(annotation, Prop::Type));
        let named: Vec<&str> = keywords.chain(types).collect();
        named.into_iter().any(|path| {
            let chain: Vec<(bool, &str)> = path.split("::").map(|name| (false, name)).collect();
            let found = self.linker.names_in_chain(Written::In(node), &chain, None, false).last().copied().flatten();
            match (found, semantic_base(path)) {
                (Some(metadata), _) => self.is_semantic(metadata, &mut HashSet::new()),
                (None, _) if !names_library_element(ast, node, path) => true,
                (None, base) => base.is_some_and(|base| base_has(base, name)),
            }
        })
    }

    /// Whether a `metadata def` of the model is a `SemanticMetadata`, itself or through others.
    fn is_semantic(&mut self, metadata: NodeId, seen: &mut HashSet<NodeId>) -> bool {
        if !seen.insert(metadata) {
            return false;
        }
        let ast = self.ast;
        let supertypes: Vec<&str> = ast.texts(metadata, Prop::Supertypes).collect();
        supertypes.into_iter().any(|path| {
            let chain: Vec<(bool, &str)> = path.split("::").map(|name| (false, name)).collect();
            let found = self.linker.names_in_chain(Written::On(metadata), &chain, Some(metadata), true);
            match found.last().copied().flatten() {
                Some(supertype) => self.is_semantic(supertype, seen),
                None => {
                    path.rsplit("::").next() == Some("SemanticMetadata")
                        || semantic_base(path).is_some()
                        || !names_library_element(ast, metadata, path)
                }
            }
        })
    }

    /// Whether `name`, looked up from `namespace` outwards, may be one ortho does not see.
    fn may_be_around(&mut self, namespace: Option<NodeId>, name: &str) -> bool {
        let ast = self.ast;
        std::iter::successors(namespace, |namespace| ast[*namespace].parent).any(|namespace| {
            self.may_have(namespace, name, &mut HashSet::new())
                || imports_nothing(ast, namespace, Prop::Imports, false, &mut HashSet::new())
                || (self.looking_up != LookingUp::Expose
                    && imports_nothing(ast, namespace, Prop::Exposes, false, &mut HashSet::new()))
        })
    }

    /// Whether `node` may have a feature `name` that ortho does not see: one the library
    /// gives every element of its kind, or one of something it specializes that is the
    /// library's, or that names nothing and is reported where it is written.
    fn may_have(&mut self, node: NodeId, name: &str, seen: &mut HashSet<NodeId>) -> bool {
        let ast = self.ast;
        let ty = ast[node].ty;
        if !(ty.is_definition() || ty.is_feature()) || !seen.insert(node) {
            return false;
        }
        // Every feature has a `that`, from `Base::things` (KerML §9.2.2).
        if (bases_have(ast, node, name) && !self.is_named_otherwise(node, name))
            || (name == "that" && ty.is_feature())
            || (self.looking_up != LookingUp::Annotation && self.annotation_may_give(node, name))
        {
            return true;
        }
        if is_typed_by_value(ast, node)
            && !self.is_looked_up_in_value(node)
            && let Some(value) = ast.child(node, Prop::Value)
        {
            let computed = matches!(
                ast[value].ty,
                Type::LiteralExpression | Type::OperatorExpression | Type::PrefixExpression | Type::BracketExpression
            );
            let may = match chain_of(ast, value) {
                Some(chain) => {
                    let owner = owner_of(ast, value);
                    let names: Vec<(bool, &str)> = chain.iter().map(|(dot, name)| (*dot, name.as_str())).collect();
                    let found = self.linker.names_in_chain(Written::In(owner), &names, Some(node), false);
                    match found.last().copied().flatten() {
                        Some(target) => self.may_have(target, name, seen),
                        None if names.iter().any(|(dotted, _)| *dotted) => true,
                        None => {
                            let path: Vec<&str> = names.iter().map(|(_, name)| *name).collect();
                            library_type_has(ast, owner, &path.join("::"), name)
                        }
                    }
                }
                // What is computed is a value: a number, or a quantity with more features.
                None => !computed || base_has("Quantities::ScalarQuantityValue", name),
            };
            if may {
                return true;
            }
        }
        let related = |prop: Prop| {
            use Prop::*;
            matches!(
                prop,
                Type | Types | Definition | Supertypes | Subsets | Redefines | References | Reference | Segments
            )
        };
        for field in ast[node].fields.iter().filter(|field| related(field.prop)) {
            let may = match &field.value {
                Value::Reference { target: Some(target), .. } => self.may_have(*target, name, seen),
                Value::Reference { text, .. } => library_type_has(ast, node, text, name),
                Value::Text(written) => {
                    let definition =
                        matches!(field.prop, Prop::Type | Prop::Types | Prop::Definition | Prop::Supertypes);
                    let mut chain = Vec::new();
                    for (i, feature) in written.trim_start_matches('~').split('.').enumerate() {
                        chain.extend(feature.split("::").enumerate().map(|(j, name)| (i > 0 && j == 0, name)));
                    }
                    let found = self.linker.names_in_chain(Written::On(node), &chain, Some(node), definition);
                    match found.last().copied().flatten() {
                        Some(target) => self.may_have(target, name, seen),
                        None => library_type_has(ast, node, written, name),
                    }
                }
                _ => continue,
            };
            if may {
                return true;
            }
        }
        for redefined in self.linker.implicitly_redefined(node).unwrap_or_default() {
            if self.may_have(redefined, name, seen) {
                return true;
            }
        }
        named_by(ast, node).any(|end| self.may_have(end, name, seen))
    }
}

/// The place of `reference` among the names of a chain, `1` for `volume` in `tank.volume`.
fn segment_at(ast: &Ast, reference: RefId) -> usize {
    ast.references_of(reference.node, Prop::Segments).iter().position(|segment| *segment == reference).unwrap_or(0)
}

/// What a usage or an end that refers to another names, `tank.fill` in `perform
/// tank.fill;` or `end ::> tank.fill;`, which ortho keeps as an end of its own.
fn named_by(ast: &Ast, usage: NodeId) -> impl Iterator<Item = NodeId> {
    let ends =
        [Prop::Target, Prop::Requirement, Prop::Referenced].into_iter().filter_map(move |prop| ast.child(usage, prop));
    ends.filter(move |end| ast[*end].ty == Type::ConnectorEnd)
}

/// Whether an import or an expose of `namespace` names nothing, and may so be what would
/// have brought a name in; one that names nothing is reported itself.
fn imports_nothing(ast: &Ast, namespace: NodeId, prop: Prop, public_only: bool, seen: &mut HashSet<NodeId>) -> bool {
    if !seen.insert(namespace) {
        return false;
    }
    let named = if prop == Prop::Exposes { Prop::Element } else { Prop::Target };
    ast.children(namespace, prop).any(|import| {
        if public_only && ast.text(import, Prop::Visibility) != Some("public") {
            return false;
        }
        match ast.target(import, named) {
            Some(target) => ast.flag(import, Prop::Wildcard) && imports_nothing(ast, target, Prop::Imports, true, seen),
            None => !is_library_path(ast, import, ast.text(import, named).unwrap_or("")),
        }
    })
}

// ------------------------------------------------------------ The standard library's names

/// What SysML v2 makes an element of this kind specialize, said or not: a part def and a
/// part are a `Parts::Part` (§8.4.1, Tables 31 and 32). None where that depends on more
/// than the kind, as for `ref x : Pump;`.
fn base_of(ast: &Ast, element: NodeId) -> Option<&'static str> {
    use Type::*;
    Some(match ast[element].ty {
        PartDef | PartUsage | ActorUsage => "Parts::Part",
        PortDef | PortUsage => "Ports::Port",
        AttributeDef | AttributeUsage => "Base::DataValue",
        InterfaceDef => "Interfaces::BinaryInterface",
        ActionDef | ActionUsage | PerformUsage | StateAction => "Actions::Action",
        AcceptAction => "Actions::AcceptAction",
        SendAction => "Actions::SendAction",
        AssignAction => "Actions::AssignmentAction",
        TerminateAction => "Actions::TerminateAction",
        IfAction => "Actions::IfThenElseAction",
        ForAction => "Actions::ForLoopAction",
        LoopAction => "Actions::WhileLoopAction",
        TransitionUsage => "States::StateTransitionAction",
        UseCaseDef | UseCaseUsage | IncludeUsage => "UseCases::UseCase",
        AllocationUsage => "Allocations::Allocation",
        MessageUsage => "Flows::Message",
        FlowUsage => "Flows::SuccessionFlow",
        SatisfyUsage => "Requirements::RequirementCheck",
        ViewUsage => "Views::View",
        MetadataUsage => "Metadata::MetadataItem",
        ConnectionUsage if ast.text(element, Prop::Kind) != Some("interface") => "Connections::BinaryConnection",
        ConnectionUsage => "Interfaces::BinaryInterface",
        OtherDefinition | OtherUsage => match ast.text(element, Prop::Kind)? {
            "item" => "Items::Item",
            "stakeholder" => "Parts::Part",
            "occurrence" | "event" => "Occurrences::Occurrence",
            "enum" => "Base::DataValue",
            "connection" => "Connections::BinaryConnection",
            "flow" => "Flows::Message",
            "allocation" => "Allocations::Allocation",
            "merge" => "Actions::MergeAction",
            "decide" => "Actions::DecisionAction",
            "join" => "Actions::JoinAction",
            "fork" => "Actions::ForkAction",
            "state" | "exhibit" => "States::StateAction",
            "calc" => "Calculations::Calculation",
            "constraint" | "assert" | "require" | "assume" => "Constraints::ConstraintCheck",
            "requirement" | "objective" | "verify" => "Requirements::RequirementCheck",
            "concern" | "frame" => "Requirements::ConcernCheck",
            "case" => "Cases::Case",
            "analysis" => "AnalysisCases::AnalysisCase",
            "verification" => "VerificationCases::VerificationCase",
            "view" => "Views::View",
            "viewpoint" => "Views::ViewpointCheck",
            "rendering" | "render" => "Views::Rendering",
            "metadata" => "Metadata::MetadataItem",
            _ => return None,
        },
        _ => return None,
    })
}

/// What the library's own semantic metadata makes an element specialize: a `#derivation
/// connection` is a `Derivation` (§9.6).
fn semantic_base(path: &str) -> Option<&'static str> {
    Some(match path.rsplit("::").next()? {
        "derivation" | "DerivationMetadata" => "DerivationConnections::Derivation",
        "original" | "OriginalRequirementMetadata" | "derive" | "DerivedRequirementMetadata" => {
            "Requirements::RequirementCheck"
        }
        "causation" | "CausationSemanticMetadadata" => "CausationConnections::Causation",
        "multicausation" | "MulticausationSemanticMetadata" => "CausationConnections::Multicausation",
        "cause" | "CauseMetadata" | "effect" | "EffectMetadata" => "Occurrences::Occurrence",
        "moe" | "MeasureOfEffectiveness" | "mop" | "MeasureOfPerformance" => "Base::DataValue",
        _ => return None,
    })
}

/// Whether the library gives every element of `element`'s kind a feature `name`, as each
/// part has `ownedPorts`. Where the kind is not known, whether it gives any kind one.
fn bases_have(ast: &Ast, element: NodeId, name: &str) -> bool {
    match base_of(ast, element) {
        Some(base) => base_has(base, name),
        None => BASES.iter().any(|entry| entry.features.contains(&name)),
    }
}

/// Whether the library's definition `base`, or one it specializes, has a feature `name`.
fn base_has(base: &str, name: &str) -> bool {
    BASES.iter().find(|entry| entry.name == base).is_some_and(|entry| {
        entry.features.contains(&name) || entry.supertypes.iter().any(|supertype| base_has(supertype, name))
    })
}

/// Whether what `path` names, written in `container`, may have a feature `name`, where
/// nothing of the model is named so. Only the library's most used types are known to have
/// none: a number, a quantity, a standard view.
fn library_type_has(ast: &Ast, container: NodeId, path: &str, name: &str) -> bool {
    let last = path.rsplit("::").next().unwrap_or(path);
    let is_quantity = QUANTITY_VALUE_TYPES.iter().any(|value_type| value_type.name == last)
        || QUANTITIES.iter().any(|quantity| quantity.name == last);
    let base = if is_quantity { Some("Quantities::ScalarQuantityValue") } else { None };
    let named = || BASES.iter().map(|base| base.name).find(|base| base.rsplit("::").next() == Some(last));
    match base.or_else(named) {
        Some(base) if names_library_element(ast, container, path) => base_has(base, name),
        _ => true,
    }
}

/// Whether `text`, written in `container`, names an element of the standard library:
/// qualified, `ISQ::MassValue`, or brought in by an import around it.
pub(crate) fn names_library_element(ast: &Ast, container: NodeId, text: &str) -> bool {
    if let Some((package, name)) = text.rsplit_once("::") {
        return library_names(package, false).contains(name);
    }
    std::iter::successors(Some(container), |namespace| ast[*namespace].parent)
        .any(|namespace| passes_on_from_library(ast, namespace, text, false, &mut HashSet::new()))
}

/// Whether an import of `path` names something of the library's: a package, an element of
/// one, or anything in an element, whose own names ortho does not list.
fn is_library_path(ast: &Ast, container: NodeId, path: &str) -> bool {
    if library_package(path).is_some() || names_library_element(ast, container, path) {
        return true;
    }
    path.rmatch_indices("::")
        .any(|(at, _)| library_package(&path[..at]).is_none() && names_library_element(ast, container, &path[..at]))
}

/// Whether `namespace` has the library's `name`: from an import of the library, or of a
/// package of the model that passes the library on, as `public import SI::*;` in it
/// does, or as its own alias, `alias Torque for ISQ::TorqueValue;`.
fn passes_on_from_library(
    ast: &Ast,
    namespace: NodeId,
    name: &str,
    public_only: bool,
    seen: &mut HashSet<NodeId>,
) -> bool {
    if !seen.insert(namespace) {
        return false;
    }
    let aliases = ast.children(namespace, Prop::Aliases).any(|alias| {
        [Prop::Name, Prop::ShortName].iter().any(|prop| ast.text(alias, *prop) == Some(name))
            && ast
                .text(alias, Prop::Target)
                .is_some_and(|target| target != name && names_library_element(ast, namespace, target))
    });
    aliases
        || ast.children(namespace, Prop::Imports).any(|import| {
            if public_only && ast.text(import, Prop::Visibility) != Some("public") {
                return false;
            }
            let recursive = ast.flag(import, Prop::Recursive);
            let wildcard = ast.flag(import, Prop::Wildcard) || recursive;
            if let Some(target) = ast.target(import, Prop::Target) {
                let nested = if recursive { ast.with_all_contents(target) } else { vec![target] };
                return wildcard
                    && nested.into_iter().any(|inner| passes_on_from_library(ast, inner, name, true, seen));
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

pub(super) fn library_package(name: &str) -> Option<&'static LibraryPackage> {
    LIBRARY.iter().find(|package| package.name == name)
}

/// What to import for `name`, which nothing names where it is written but the library
/// declares: the package models import for it, or else the only one that has it.
fn import_hint(name: &str) -> String {
    const USUAL: [&str; 5] = ["ScalarValues", "ISQ", "SI", "USCustomaryUnits", "StandardViewDefinitions"];
    let usual = USUAL.into_iter().find(|package| library_names(package, false).contains(name));
    let package = usual.or_else(|| {
        let mut declaring = LIBRARY.iter().filter(|package| package.names.contains(&name));
        declaring.next().filter(|_| declaring.next().is_none()).map(|package| package.name)
    });
    package.map_or(String::new(), |package| format!(" The standard library has it: private import {package}::*;"))
}

/// The names closest to `name` in a package of the library that has none of that name.
fn library_hint(package: &str, name: &str) -> String {
    let mut names: Vec<&str> = library_names(package, false).into_iter().collect();
    names.sort_unstable();
    did_you_mean(&closest_names(name, &names))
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
            // `SysML` imports `Systems`, a package of its own, and `KerML::Kernel` imports
            // `Core`, one beside it.
            let around = std::iter::successors(Some(name), |path| path.rsplit_once("::").map(|(owner, _)| owner));
            let near = around.map(|owner| format!("{owner}::{import}")).find(|path| library_package(path).is_some());
            visit(near.as_deref().unwrap_or(import), seen, found);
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
