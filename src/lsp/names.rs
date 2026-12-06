//! What an editor does with names beyond going to their declaration: the outline of
//! a file, what a name names on hover, every place it is used, and renaming it. Each
//! is answered from the model as ortho reads it, so a name means here what it means
//! for the views and the problems.
use super::protocol::{path_to_uri, position_of};
use super::{is_name_char, name_end};
use crate::diagrams::requirements::documentation;
use crate::model::graph::{effective_name, qualified_name};
use crate::parser::KEYWORDS;
use crate::parser::ast::{Ast, NodeId, Prop, Type, Value as Field};
use crate::parser::scope::{Linker, Written};
use crate::parser::workspace::{Severity, Workspace};
use serde_json::{Map, Value, json};
use std::path::Path;

/// A name written in the model, and what it names.
pub struct Mention {
    /// Which of the workspace's documents it is in.
    pub file: usize,
    pub start: usize,
    pub end: usize,
    pub target: NodeId,
}

/// The properties whose names ortho keeps as written rather than as references,
/// each read here as SysML v2 reads it: a usage's type, a definition's supertypes,
/// what a usage subsets, redefines or references, an alias's target, and the names
/// in bindings, successions and expressions.
const WRITTEN_NAMES: &[Prop] = &[
    Prop::Type,
    Prop::Types,
    Prop::Definition,
    Prop::Supertypes,
    Prop::Subsets,
    Prop::Redefines,
    Prop::References,
    Prop::Reference,
    Prop::About,
    Prop::Target,
    Prop::Performed,
    Prop::Left,
    Prop::Right,
    Prop::Chain,
    Prop::Function,
];

/// One name of a chain as written: where it is, and whether a `.` comes before it.
struct NameWritten {
    dotted: bool,
    start: usize,
    end: usize,
    name: String,
}

/// A name without its quotes: `'Brew time'` is `Brew time`.
fn unquoted(written: &str) -> String {
    match written.strip_prefix('\'').and_then(|inner| inner.strip_suffix('\'')) {
        Some(inner) => inner.replace("\\'", "'").replace("\\\\", "\\"),
        None => written.to_string(),
    }
}

/// A name as SysML v2 writes it: as it is if it is a basic name and no keyword,
/// else in quotes.
pub fn written_name(name: &str) -> String {
    let basic = name.chars().next().is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
        && name.chars().all(|c| c == '_' || c.is_ascii_alphanumeric());
    if basic && !KEYWORDS.contains(&name) {
        name.to_string()
    } else {
        format!("'{}'", name.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

/// An element's qualified name as SysML v2 writes it, each name quoted if it must be:
/// `Requirements::'Brew time'`.
pub fn written_qualified_name(ast: &Ast, element: NodeId) -> String {
    qualified_name(ast, element).split("::").map(written_name).collect::<Vec<_>>().join("::")
}

/// The names of the chain written at `start`, `Pkg::Engine.speed`, after a `~` if it
/// is conjugated; with `dots`, the names after each `.` too.
fn names_at(text: &str, start: usize, dots: bool) -> Vec<NameWritten> {
    let bytes = text.as_bytes();
    let starts_name =
        |at: usize| bytes.get(at).is_some_and(|&b| (is_name_char(b) && !b.is_ascii_digit()) || b == b'\'');
    let mut at = start;
    if bytes.get(at) == Some(&b'~') {
        at += 1;
    }
    let mut names = Vec::new();
    let mut dotted = false;
    while starts_name(at) {
        let end = name_end(text, at);
        names.push(NameWritten { dotted, start: at, end, name: unquoted(&text[at..end]) });
        if text[end..].starts_with("::") && starts_name(end + 2) {
            (dotted, at) = (false, end + 2);
        } else if dots && bytes.get(end) == Some(&b'.') && starts_name(end + 1) {
            (dotted, at) = (true, end + 1);
        } else {
            break;
        }
    }
    names
}

/// Every name written in the model that names one of its elements, with what it
/// names: each name of the references ortho resolves, and of the names it keeps as
/// written, resolved here as SysML v2 reads them.
pub fn mentions(workspace: &Workspace) -> Vec<Mention> {
    let ast = &workspace.ast;
    let roots: Vec<NodeId> = workspace.documents.iter().map(|document| document.root).collect();
    let mut linker = Linker::new(ast, &roots);
    let mut found = Vec::new();
    for (file, document) in workspace.documents.iter().enumerate() {
        let text = &document.text;
        for node in ast.with_all_contents(document.root) {
            for field in &ast[node].fields {
                let start = (field.offset as usize).min(text.len());
                let (names, resolved) = match &field.value {
                    Field::Reference { target, .. } => (names_at(text, start, false), Some(*target)),
                    Field::Text(_) if WRITTEN_NAMES.contains(&field.prop) => (names_at(text, start, true), None),
                    _ => continue,
                };
                if names.is_empty() {
                    continue;
                }
                // A usage's type is looked up where the usage stands, as ortho
                // looks it up; any other name from the element it is written on,
                // which it never names itself.
                let typing = matches!(field.prop, Prop::Type | Prop::Types | Prop::Definition);
                let (from, exclude) =
                    if typing { (ast[node].parent.unwrap_or(node), None) } else { (node, Some(node)) };
                let definition = typing || field.prop == Prop::Supertypes;
                let chain: Vec<(bool, &str)> = names.iter().map(|name| (name.dotted, name.name.as_str())).collect();
                let targets = match resolved {
                    Some(last) => {
                        let mut targets =
                            linker.names_in_chain(Written::On(from), &chain[..chain.len() - 1], exclude, false);
                        targets.push(last);
                        targets
                    }
                    None => linker.names_in_chain(Written::On(from), &chain, exclude, definition),
                };
                for (name, target) in names.iter().zip(targets) {
                    if let Some(target) = target {
                        found.push(Mention { file, start: name.start, end: name.end, target });
                    }
                }
            }
        }
    }
    found
}

/// The element named, or declared, at an offset of a document, and where that name
/// is written there.
fn element_at(
    workspace: &Workspace,
    mentions: &[Mention],
    file: usize,
    offset: usize,
) -> Option<(NodeId, usize, usize)> {
    if let Some(mention) = mentions.iter().find(|m| m.file == file && m.start <= offset && offset <= m.end) {
        return Some((mention.target, mention.start, mention.end));
    }
    let ast = &workspace.ast;
    let document = &workspace.documents[file];
    for node in ast.with_all_contents(document.root) {
        for field in &ast[node].fields {
            if matches!(field.prop, Prop::Name | Prop::ShortName) && matches!(field.value, Field::Text(_)) {
                let start = field.offset as usize;
                let end = name_end(&document.text, start);
                if (start..=end).contains(&offset) {
                    return Some((node, start, end));
                }
            }
        }
    }
    None
}

fn range(text: &str, start: usize, end: usize) -> Value {
    json!({ "start": position_of(text, start), "end": position_of(text, end) })
}

/// Where the declaration starting at `start` stops being its head, at its body's `{`
/// or its `;`, and where it ends, after that `;` or the `}` closing its body. Notes,
/// comments, strings and quoted names are skipped.
pub(super) fn declaration_extent(text: &str, start: usize) -> (usize, usize) {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut head = None;
    let mut at = start;
    while at < bytes.len() {
        match bytes[at] {
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                at = text[at..].find(['\n', '\r']).map_or(bytes.len(), |n| at + n);
                continue;
            }
            b'/' if bytes.get(at + 1) == Some(&b'*') => {
                at = text[at + 2..].find("*/").map_or(bytes.len(), |n| at + 2 + n + 2);
                continue;
            }
            quote @ (b'"' | b'\'') => {
                at += 1;
                while at < bytes.len() && bytes[at] != quote && bytes[at] != b'\n' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
            }
            b'{' => {
                head.get_or_insert(at);
                depth += 1;
            }
            b'}' if depth <= 1 => {
                let end = if depth == 1 { at + 1 } else { at };
                return (head.unwrap_or(end), end);
            }
            b'}' => depth -= 1,
            b';' if depth == 0 => return (head.unwrap_or(at), at + 1),
            _ => {}
        }
        at += 1;
    }
    (head.unwrap_or(bytes.len()), bytes.len())
}

/// Text with each run of space as one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where an element's name is written: its own, or the name it takes on from what
/// it redefines or performs.
fn name_range(ast: &Ast, text: &str, element: NodeId) -> Option<(usize, usize)> {
    let fields = &ast[element].fields;
    let field = fields.iter().rev().find(|field| field.prop == Prop::Name).or_else(|| {
        let redefined = fields.iter().find(|field| field.prop == Prop::Redefines);
        redefined.or_else(|| {
            let target = ast.child(element, Prop::Target)?;
            ast[target].fields.iter().rev().find(|field| field.prop == Prop::Segments)
        })
    })?;
    let start = field.offset as usize;
    let names = names_at(text, start, true);
    names.last().map(|last| (last.start, last.end))
}

// ------------------------------------------------------------ Outline

/// What an editor shows an element as, from what SysML v2 and KerML say it is: a
/// package; a definition, which is a type, and a usage, which is a feature of one;
/// each of structure, of data or of behaviour. A port and an interface definition
/// show as interfaces, as editors show them for programming languages.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Shown {
    Package,
    /// A definition of structure: a part, an item, a connection, a view.
    Class,
    /// An attribute definition, a data type.
    Struct,
    Enum,
    Interface,
    /// A definition of behaviour, or of a function: an action, a state, a
    /// calculation, a constraint, a requirement, a case.
    Function,
    /// A usage of structure: a part, a port, a connection.
    Field,
    /// An attribute usage.
    Property,
    /// A value of an enumeration.
    EnumMember,
    /// A usage of behaviour, a step: an action, a state, a requirement.
    Method,
}

/// The keywords of the definitions and usages of behaviour, and of functions, that
/// ortho keeps as their kind: SysML v2's states, calculations, constraints,
/// requirements, concerns and cases, and the control nodes of an action.
#[rustfmt::skip]
const BEHAVIOURS: &[&str] = &[
    "calc", "constraint", "state", "requirement", "concern", "case", "analysis", "verification", "viewpoint",
    "exhibit", "frame", "require", "assume", "objective", "verify", "merge", "decide", "join", "fork",
];

impl Shown {
    pub(super) fn of(ast: &Ast, element: NodeId) -> Shown {
        let kind = ast.text(element, Prop::Kind).unwrap_or("");
        let in_enumeration = ast[element].parent.is_some_and(|parent| {
            ast[parent].ty == Type::OtherDefinition && ast.text(parent, Prop::Kind) == Some("enum")
        });
        match ast[element].ty {
            Type::PackageDecl => Shown::Package,
            Type::AttributeDef => Shown::Struct,
            Type::PortDef | Type::InterfaceDef => Shown::Interface,
            Type::ActionDef | Type::UseCaseDef => Shown::Function,
            Type::OtherDefinition if kind == "enum" => Shown::Enum,
            Type::OtherDefinition if BEHAVIOURS.contains(&kind) => Shown::Function,
            ty if ty.is_definition() => Shown::Class,
            Type::OtherUsage | Type::DefaultUsage if in_enumeration => Shown::EnumMember,
            Type::AttributeUsage => Shown::Property,
            Type::OtherUsage if kind == "enum" => Shown::Property,
            Type::OtherUsage if BEHAVIOURS.contains(&kind) => Shown::Method,
            Type::ActionUsage
            | Type::UseCaseUsage
            | Type::PerformUsage
            | Type::IncludeUsage
            | Type::SatisfyUsage
            | Type::TransitionUsage
            | Type::StateAction
            | Type::AcceptAction
            | Type::SendAction
            | Type::AssignAction
            | Type::TerminateAction
            | Type::IfAction
            | Type::LoopAction
            | Type::ForAction => Shown::Method,
            _ => Shown::Field,
        }
    }

    /// By the numbers of the Language Server Protocol's `SymbolKind`.
    fn symbol_kind(self) -> u8 {
        match self {
            Shown::Package => 4,
            Shown::Class => 5,
            Shown::Method => 6,
            Shown::Property => 7,
            Shown::Field => 8,
            Shown::Enum => 10,
            Shown::Interface => 11,
            Shown::Function => 12,
            Shown::EnumMember => 22,
            Shown::Struct => 23,
        }
    }

    /// By the numbers of the Language Server Protocol's `CompletionItemKind`, which
    /// has no package: a module stands for one.
    pub(super) fn completion_kind(self) -> u8 {
        match self {
            Shown::Method => 2,
            Shown::Function => 3,
            Shown::Field => 5,
            Shown::Class => 7,
            Shown::Interface => 8,
            Shown::Package => 9,
            Shown::Property => 10,
            Shown::Enum => 13,
            Shown::EnumMember => 20,
            Shown::Struct => 22,
        }
    }
}

/// The outline of one file: its packages, definitions and usages, each named one
/// with what it holds, from the file alone, so it needs no other file to load. A
/// file that does not parse has none.
pub fn symbols(text: &str) -> Value {
    let mut ast = Ast::default();
    match crate::parser::parse(&mut ast, text) {
        Ok(root) => Value::Array(symbols_in(&ast, text, root)),
        Err(_) => Value::Null,
    }
}

fn symbols_in(ast: &Ast, text: &str, node: NodeId) -> Vec<Value> {
    let mut symbols = Vec::new();
    for child in ast.contents(node) {
        let ty = ast[child].ty;
        // A dependency is a relationship, as an import is, not a definition or a
        // usage.
        if ty == Type::Dependency {
            continue;
        }
        let children = symbols_in(ast, text, child);
        let named = effective_name(ast, child).filter(|name| ty.is_member() && !name.is_empty());
        let (Some(name), Some((name_start, name_end))) = (named, name_range(ast, text, child)) else {
            // What an unnamed element holds shows under its owner, but not the
            // features of an annotation, `@Rationale { text = "…"; }`: they are its
            // own, not its owner's.
            if ty != Type::MetadataUsage {
                symbols.extend(children);
            }
            continue;
        };
        let start = ast[child].offset as usize;
        let (head, end) = declaration_extent(text, start);
        let (name_start, name_end) = (name_start.clamp(start, end), name_end.clamp(start, end));
        let before = one_line(&text[start..name_start]);
        let after = one_line(&text[name_end..head.max(name_end)]);
        let detail = format!("{before} {after}").trim().to_string();
        symbols.push(json!({
            "name": name,
            "detail": detail,
            "kind": Shown::of(ast, child).symbol_kind(),
            "range": range(text, start, end),
            "selectionRange": range(text, name_start, name_end),
            "children": children,
        }));
    }
    symbols
}

// ------------------------------------------------------------ Hover

/// What the name at an offset names: its declaration as written, up to its body,
/// its qualified name, and its documentation.
pub fn hover(workspace: &Workspace, file: usize, offset: usize) -> Value {
    let mentions = mentions(workspace);
    let Some((element, start, end)) = element_at(workspace, &mentions, file, offset) else {
        return Value::Null;
    };
    let ast = &workspace.ast;
    let root = ast.root_of(element);
    let Some(declared) = workspace.documents.iter().find(|document| document.root == root) else {
        return Value::Null;
    };
    let from = ast[element].offset as usize;
    let (head, _) = declaration_extent(&declared.text, from);
    let mut parts = vec![format!("```sysml\n{}\n```", one_line(&declared.text[from..head]))];
    let qualified = written_qualified_name(ast, element);
    if qualified.contains("::") {
        parts.push(format!("`{qualified}`"));
    }
    parts.extend(documentation(ast, element));
    let text = &workspace.documents[file].text;
    json!({ "contents": { "kind": "markdown", "value": parts.join("\n\n") }, "range": range(text, start, end) })
}

// ------------------------------------------------------------ References

fn location(workspace: &Workspace, file: usize, start: usize, end: usize) -> Value {
    let document = &workspace.documents[file];
    json!({ "uri": path_to_uri(Path::new(&document.path)), "range": range(&document.text, start, end) })
}

/// Where an element's own name is declared, in which document.
fn declared_name(workspace: &Workspace, element: NodeId, prop: Prop) -> Option<(usize, usize, usize)> {
    let ast = &workspace.ast;
    let root = ast.root_of(element);
    let file = workspace.documents.iter().position(|document| document.root == root)?;
    let field = ast[element].fields.iter().rev().find(|field| field.prop == prop)?;
    let start = field.offset as usize;
    Some((file, start, name_end(&workspace.documents[file].text, start)))
}

/// Every place the name at an offset is used, across the model's files, and where
/// it is declared if that is asked for too.
pub fn references(workspace: &Workspace, file: usize, offset: usize, with_declaration: bool) -> Value {
    let mentions = mentions(workspace);
    let Some((element, _, _)) = element_at(workspace, &mentions, file, offset) else {
        return Value::Null;
    };
    let mut places: Vec<(usize, usize, usize)> =
        mentions.iter().filter(|m| m.target == element).map(|m| (m.file, m.start, m.end)).collect();
    if with_declaration {
        places.extend(declared_name(workspace, element, Prop::Name));
    }
    places.sort();
    places.dedup();
    Value::Array(places.into_iter().map(|(file, start, end)| location(workspace, file, start, end)).collect())
}

// ------------------------------------------------------------ Rename

/// Which of an element's names is written at a place: its name, or its short name.
fn name_written(workspace: &Workspace, element: NodeId, file: usize, start: usize, end: usize) -> Option<Prop> {
    let ast = &workspace.ast;
    let written = unquoted(&workspace.documents[file].text[start..end]);
    if ast.text(element, Prop::Name) == Some(written.as_str()) {
        Some(Prop::Name)
    } else if ast.text(element, Prop::ShortName) == Some(written.as_str()) {
        Some(Prop::ShortName)
    } else {
        None
    }
}

/// Whether the name at an offset can be renamed, and where it is: only a name an
/// element of the model declares for itself.
pub fn prepare_rename(workspace: &Workspace, file: usize, offset: usize) -> Value {
    let mentions = mentions(workspace);
    let Some((element, start, end)) = element_at(workspace, &mentions, file, offset) else {
        return Value::Null;
    };
    let Some(prop) = name_written(workspace, element, file, start, end) else {
        return Value::Null;
    };
    let text = &workspace.documents[file].text;
    json!({ "range": range(text, start, end), "placeholder": workspace.ast.text(element, prop) })
}

/// Renames the element whose name is at an offset: where it is declared and every
/// place that name is used, across the model's files. A name that is a keyword, or
/// is not a basic name, is written in quotes. Refused, with why, where the model
/// renamed would report more errors than it does.
pub fn rename(workspace: &Workspace, file: usize, offset: usize, new_name: &str) -> Result<Value, String> {
    let mentions = mentions(workspace);
    let new_name = unquoted(new_name.trim());
    if new_name.is_empty() {
        return Err("A name cannot be empty.".to_string());
    }
    let Some((element, start, end)) = element_at(workspace, &mentions, file, offset) else {
        return Err("There is no name here that ortho can rename.".to_string());
    };
    let Some(prop) = name_written(workspace, element, file, start, end) else {
        return Err("Only a name an element declares for itself can be renamed.".to_string());
    };
    let ast = &workspace.ast;
    let old = ast.text(element, prop).unwrap_or_default();
    let mut edits: Vec<(usize, usize, usize)> = declared_name(workspace, element, prop).into_iter().collect();
    for mention in mentions.iter().filter(|m| m.target == element) {
        let text = &workspace.documents[mention.file].text;
        if unquoted(&text[mention.start..mention.end]) == old {
            edits.push((mention.file, mention.start, mention.end));
        }
    }
    edits.sort();
    edits.dedup();
    let replacement = written_name(&new_name);

    // The model as it would be, which must not report more errors than it does.
    let mut renamed: Vec<(String, String)> =
        workspace.documents.iter().map(|document| (document.path.clone(), document.text.clone())).collect();
    for &(file, start, end) in edits.iter().rev() {
        renamed[file].1.replace_range(start..end, &replacement);
    }
    let errors = |workspace: &Workspace| -> Vec<String> {
        let mut found = Vec::new();
        for document in &workspace.documents {
            let file = Path::new(&document.path).file_name().unwrap_or_default().to_string_lossy();
            for error in document.diagnostics.iter().filter(|d| d.severity == Severity::Error) {
                let line = crate::parser::position(&document.text, error.offset.min(document.text.len())).0;
                found.push(format!("{file} line {line}: {}", error.message));
            }
        }
        found
    };
    match Workspace::load(renamed) {
        Ok(after) if errors(&after).len() <= errors(workspace).len() => {}
        Ok(after) => {
            let (before, after) = (errors(workspace), errors(&after));
            let new_errors = after.len() - before.len();
            let first = after.iter().find(|error| !before.contains(error)).cloned().unwrap_or_default();
            return Err(format!(
                "Renaming '{old}' to '{new_name}' would leave {new_errors} more error{} in the model, such as {first}",
                if new_errors == 1 { "" } else { "s" }
            ));
        }
        Err(failures) => {
            let message = failures.first().map(|(_, error)| error.message.clone()).unwrap_or_default();
            return Err(format!("Renaming '{old}' to '{new_name}' would break the model's syntax: {message}"));
        }
    }

    let mut changes = Map::new();
    for (file, start, end) in edits {
        let document = &workspace.documents[file];
        let edit = json!({ "range": range(&document.text, start, end), "newText": replacement });
        let uri = path_to_uri(Path::new(&document.path));
        changes.entry(uri).or_insert_with(|| json!([])).as_array_mut().unwrap().push(edit);
    }
    Ok(json!({ "changes": changes }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_as_written() {
        assert_eq!(written_name("heater"), "heater");
        assert_eq!(written_name("part"), "'part'");
        assert_eq!(written_name("Brew time"), "'Brew time'");
        assert_eq!(written_name("it's"), "'it\\'s'");
        assert_eq!(unquoted("'it\\'s'"), "it's");
        let text = "x : ~Pkg::'my port'.flow;";
        let names: Vec<String> = names_at(text, 4, true).into_iter().map(|name| name.name).collect();
        assert_eq!(names, ["Pkg", "my port", "flow"]);
        assert_eq!(names_at(text, 4, false).len(), 2);
    }

    #[test]
    fn shown_as_what_sysml_says_it_is() {
        let text = "package P {
            part def A { part b; port c : C; attribute d; action e; }
            port def C;
            interface def I;
            attribute def D;
            enum def K { red; enum green; }
            requirement def R { require constraint q; }
            state def S { entry; }
            connection def L;
            action def F { then merge m; }
            part x : A { :>> b; perform F; exhibit state s; }
            dependency dep from A to C;
        }";
        let mut ast = Ast::default();
        let root = crate::parser::parse(&mut ast, text).unwrap();
        let shown: Vec<(String, Shown)> = ast
            .with_all_contents(root)
            .into_iter()
            .filter_map(|node| Some((effective_name(&ast, node)?.to_string(), Shown::of(&ast, node))))
            .collect();
        let expected = [
            ("P", Shown::Package),
            ("A", Shown::Class),
            ("b", Shown::Field),
            ("c", Shown::Field),
            ("d", Shown::Property),
            ("e", Shown::Method),
            ("C", Shown::Interface),
            ("I", Shown::Interface),
            ("D", Shown::Struct),
            ("K", Shown::Enum),
            ("red", Shown::EnumMember),
            ("green", Shown::EnumMember),
            ("R", Shown::Function),
            ("q", Shown::Method),
            ("S", Shown::Function),
            ("L", Shown::Class),
            ("F", Shown::Function),
            ("m", Shown::Method),
            ("x", Shown::Field),
            ("b", Shown::Field),
            ("F", Shown::Method),
            ("s", Shown::Method),
            ("dep", Shown::Field),
        ];
        let expected: Vec<(String, Shown)> = expected.iter().map(|(name, shown)| (name.to_string(), *shown)).collect();
        assert_eq!(shown, expected);
        // The outline holds no dependency, a relationship.
        let outline = symbols(text).to_string();
        assert!(outline.contains("\"name\":\"C\"") && !outline.contains("\"name\":\"dep\""), "{outline}");
    }

    #[test]
    fn extent_of_a_declaration() {
        let text = "part a : A { /* } */ part b; } part c;";
        assert_eq!(declaration_extent(text, 0), (11, 30));
        assert_eq!(declaration_extent(text, 31), (37, 38));
        assert_eq!(declaration_extent("  part 'x;y' : Q; }", 2), (16, 17));
    }
}
