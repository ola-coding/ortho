//! Completing what is typed: the keywords SysML v2's grammar takes where the cursor
//! is, and the names a name written there may be, as ortho resolves them: the
//! definitions after `:`, the features after `.`, the members after `::`, and the
//! elements in scope elsewhere.
use super::names::{Shown, declaration_extent, written_qualified_name};
use super::protocol::position_of;
use crate::parser::ast::{Ast, NodeId, Prop, Type};
use crate::parser::names::is_name_char;
use crate::parser::scope::{Linker, Written};
use crate::parser::workspace::Workspace;
use crate::parser::written_name;
use crate::parser::{Continuation, KEYWORDS, continuation, declaration_starts};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The keywords after which SysML v2 writes a name that refers to an element, where
/// one written at the start of a declaration declares a new one: `perform`,
/// `satisfy`, the ends of a connection, the steps of a succession, what is imported
/// or exposed, the operators of an expression.
#[rustfmt::skip]
const REFERRING: &[&str] = &[
    "perform", "satisfy", "exhibit", "include", "expose", "import", "all", "connect", "allocate", "bind", "to",
    "from", "via", "first", "then", "else", "entry", "do", "exit", "verify", "frame", "render", "assert", "not",
    "require", "assume", "about", "for", "by", "if", "while", "until", "at", "after", "when", "and", "or", "xor",
    "implies", "istype", "hastype", "as", "meta", "new",
];

/// What the name being typed may be.
#[derive(Debug, PartialEq)]
enum Wanted {
    /// A definition, after `:`, `defined by` or a definition's `:>`.
    Definition,
    /// A feature of what the chain before the `.` names.
    FeatureOf(String),
    /// A member of the namespace the chain before the `::` names.
    MemberOf(String),
    /// Any element in scope.
    Element,
}

/// The chain written just before `end`, `beverage.prepareCoffee` or `Pkg::'Sub pkg'`.
fn chain_before(text: &str, end: usize) -> &str {
    let bytes = text.as_bytes();
    let mut start = end;
    loop {
        if start > 0 && bytes[start - 1] == b'\'' {
            // A quoted name: back to its opening quote.
            match text[..start - 1].rfind('\'') {
                Some(open) => start = open,
                None => break,
            }
        } else {
            while start > 0 && is_name_char(bytes[start - 1]) {
                start -= 1;
            }
        }
        if start >= 1 && bytes[start - 1] == b'.' {
            start -= 1;
        } else if start >= 2 && &text[start - 2..start] == "::" {
            start -= 2;
        } else {
            break;
        }
    }
    &text[start..end]
}

/// The names of a chain as written, each with whether a `.` comes before it.
fn chain_names(chain: &str) -> Vec<(bool, String)> {
    let mut names = Vec::new();
    let mut dotted = false;
    let mut rest = chain;
    while !rest.is_empty() {
        let quoted = rest.starts_with('\'');
        let next = if quoted {
            rest[1..].find('\'').map_or(rest.len(), |close| close + 2)
        } else {
            rest.find(['.', ':']).unwrap_or(rest.len())
        };
        names.push((dotted, rest[..next].trim_matches('\'').to_string()));
        rest = &rest[next..];
        dotted = rest.starts_with('.');
        rest = rest.trim_start_matches(['.', ':']);
    }
    names
}

/// What the name being typed at `start` may be, from what is written before it, and
/// where what asks for it starts: the `:`, `.` or `::`, or the keyword.
fn wanted(text: &str, start: usize) -> Option<(Wanted, usize)> {
    let before = text[..start].trim_end();
    let end = before.len();
    if before.ends_with("::") {
        return Some((Wanted::MemberOf(chain_before(before, end - 2).to_string()), end - 2));
    }
    if before.ends_with('.') && !before.ends_with("..") {
        let chain = chain_before(before, end - 1);
        return (!chain.is_empty()).then(|| (Wanted::FeatureOf(chain.to_string()), end - 1));
    }
    // A definition's supertypes are definitions; a usage's are any element.
    let statement = &before[before.rfind([';', '{', '}']).map_or(0, |i| i + 1)..];
    let specialized =
        if statement.split_whitespace().any(|word| word == "def") { Wanted::Definition } else { Wanted::Element };
    for symbol in [":>>", "::>", ":>", ":", "~"] {
        if before.ends_with(symbol) {
            let at = end - symbol.len();
            return Some(match symbol {
                ":>" => (specialized, at),
                ":>>" | "::>" => (Wanted::Element, at),
                // `port p : ~Fuel`: what asks for the definition is the `:`.
                "~" => (Wanted::Definition, before[..at].trim_end().strip_suffix(':').map_or(at, str::len)),
                _ => (Wanted::Definition, at),
            });
        }
    }
    let word_at =
        |end: usize| before[..end].rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(0, |i| i + 1);
    let word_start = word_at(end);
    let prior_end = before[..word_start].trim_end().len();
    let prior_start = word_at(prior_end);
    match &before[word_start..] {
        "by" if matches!(&before[prior_start..prior_end], "defined" | "typed") => {
            Some((Wanted::Definition, prior_start))
        }
        "of" => Some((Wanted::Definition, word_start)),
        "specializes" => Some((specialized, word_start)),
        "subsets" | "redefines" | "references" => Some((Wanted::Element, word_start)),
        word if REFERRING.contains(&word) => Some((Wanted::Element, word_start)),
        "" if before.ends_with(['#', '@']) => Some((Wanted::Definition, end - 1)),
        "" if before.ends_with(['=', '(', ',', '+', '-', '*', '/', '%', '^', '|', '&', '!', '?']) => {
            Some((Wanted::Element, end - 1))
        }
        _ => None,
    }
}

/// The deepest element whose declaration holds `offset`, to look names up from.
fn scope_at(ast: &Ast, text: &str, root: NodeId, offset: usize) -> NodeId {
    let mut scope = root;
    for node in ast.with_all_contents(root) {
        let ty = ast[node].ty;
        if node == root
            || !(ty == Type::PackageDecl || ty.is_definition() || (ty.is_feature() && ty != Type::ConnectorEnd))
        {
            continue;
        }
        let start = ast[node].offset as usize;
        if start > offset || (scope != root && start <= ast[scope].offset as usize) {
            continue;
        }
        let (head, end) = declaration_extent(text, start);
        if head < offset && offset < end {
            scope = node;
        }
    }
    scope
}

/// The model files with the one being typed in repaired, so the rest of it loads
/// while a line is half written: without what asks for the name and the name, as
/// `part heater : Ther` becomes `part heater `, which keeps the lines after it as
/// they are; else with the line left blank. Each repair keeps the offsets of what
/// comes before the line.
fn repaired(
    sources: &[(PathBuf, String)],
    file: &Path,
    text: &str,
    cut: Option<(usize, usize)>,
    offset: usize,
) -> Option<Workspace> {
    let line_start = text[..offset].rfind(['\n', '\r']).map_or(0, |i| i + 1);
    let line_end = text[offset..].find(['\n', '\r']).map_or(text.len(), |i| offset + i);
    let mut repairs = Vec::new();
    if let Some((from, to)) = cut {
        let mut cut = text.to_string();
        cut.replace_range(from..to, &" ".repeat(to - from));
        repairs.push(cut);
    }
    let mut blank = text.to_string();
    blank.replace_range(line_start..line_end, &" ".repeat(line_end - line_start));
    repairs.push(blank);
    repairs.into_iter().find_map(|repair| {
        let model: Vec<(String, String)> = sources
            .iter()
            .map(|(path, source)| {
                let source = if path == file { repair.clone() } else { source.clone() };
                (path.to_string_lossy().into_owned(), source)
            })
            .collect();
        Workspace::load(model).ok()
    })
}

fn keyword(word: &str) -> Value {
    json!({ "label": word, "kind": 14, "sortText": format!("1{word}") })
}

/// Where the name being typed is: from its first character, or its opening quote
/// if it is quoted, to its end, and its closing quote if the editor has written one.
fn typed_name(text: &str, offset: usize) -> (usize, usize, bool) {
    let bytes = text.as_bytes();
    let line_start = text[..offset].rfind(['\n', '\r']).map_or(0, |i| i + 1);
    let mut quote = None;
    let mut at = line_start;
    while at < offset {
        match bytes[at] {
            b'\\' if quote.is_some() => at += 1,
            b'\'' => quote = if quote.is_some() { None } else { Some(at) },
            _ => {}
        }
        at += 1;
    }
    let mut end = offset;
    while end < bytes.len() && is_name_char(bytes[end]) {
        end += 1;
    }
    if let Some(open) = quote {
        if bytes.get(end) == Some(&b'\'') {
            end += 1;
        }
        return (open, end, true);
    }
    let mut start = offset;
    while start > 0 && is_name_char(bytes[start - 1]) {
        start -= 1;
    }
    (start, end, false)
}

/// The completions at `offset` of `file`, one of the model's `sources` as the
/// editor holds them.
pub fn complete(sources: &[(PathBuf, String)], file: &Path, offset: usize) -> Value {
    let Some(text) = sources.iter().find(|(path, _)| path == file).map(|(_, text)| text.as_str()) else {
        return json!([]);
    };
    let offset = offset.min(text.len());
    let (start, end, quoted) = typed_name(text, offset);
    let grammar = continuation(&text[..start]);
    if grammar == Continuation::Inside {
        return json!([]);
    }
    let mut items: Vec<Value> = Vec::new();
    let mut offered: HashSet<String> = HashSet::new();
    let mut offer = |items: &mut Vec<Value>, label: String, item: Value| {
        if offered.insert(label) {
            items.push(item);
        }
    };

    let wanted = wanted(text, start);
    let line_start = text[..start].rfind(['\n', '\r']).map_or(0, |i| i + 1);
    let blank_line = text[line_start..start].trim().is_empty();
    // Where a declaration may start, its keywords; where a name refers to an element,
    // the names it may be; and the keywords the grammar takes there.
    let declaration = match &grammar {
        Continuation::Expected(expected) => {
            for word in expected.iter().filter(|word| KEYWORDS.contains(word)) {
                offer(&mut items, word.to_string(), keyword(word));
            }
            expected.contains(&"a declaration")
        }
        Continuation::Complete => true,
        Continuation::Broken | Continuation::Inside => blank_line && wanted.is_none(),
    };
    if declaration {
        // An import states its visibility, so `import` follows one, and nothing
        // takes two.
        let visibilities = ["private", "protected", "public"];
        let visible = visibilities.iter().any(|visibility| text[..start].trim_end().ends_with(visibility));
        if visible {
            offer(&mut items, "import".into(), keyword("import"));
        }
        let starts = declaration_starts();
        let allowed = starts.iter().filter(|start| !(visible && visibilities.iter().any(|v| start.starts_with(v))));
        for start in allowed {
            offer(&mut items, start.clone(), keyword(start));
        }
    }
    if wanted.is_none() {
        return Value::Array(items);
    }

    let cut = wanted.as_ref().map(|(_, from)| (*from, end));
    let Some(workspace) = repaired(sources, file, text, cut, offset) else {
        return Value::Array(items);
    };
    let ast = &workspace.ast;
    let Some(document) = workspace.documents.iter().find(|document| Path::new(&document.path) == file) else {
        return Value::Array(items);
    };
    let scope = scope_at(ast, &document.text, document.root, start);
    let roots: Vec<NodeId> = workspace.documents.iter().map(|document| document.root).collect();
    let mut linker = Linker::after_linking(ast, &roots);
    let named: Vec<(NodeId, &str)> = roots
        .iter()
        .flat_map(|root| ast.with_all_contents(*root))
        .filter_map(|node| Some((node, ast.text(node, Prop::Name).filter(|name| !name.is_empty())?)))
        .collect();
    // Each name replaces what is typed of it, quotes and all.
    let typed = json!({ "start": position_of(text, start), "end": position_of(text, end) });
    let item = |node: NodeId, name: &str, written: String, in_scope: bool| {
        json!({
            "label": name,
            "kind": Shown::of(ast, node).completion_kind(),
            "detail": written_qualified_name(ast, node),
            "filterText": if quoted { format!("'{name}") } else { name.to_string() },
            "textEdit": { "range": typed, "newText": written },
            "sortText": format!("{}{name}", if in_scope { 0 } else { 2 }),
        })
    };
    let mut offer_named = |items: &mut Vec<Value>, node: NodeId, name: &str| {
        offer(items, name.to_string(), item(node, name, written_name(name), true));
    };

    match wanted.map_or(Wanted::Element, |(wanted, _)| wanted) {
        Wanted::FeatureOf(chain) => {
            let names = chain_names(&chain);
            let chain: Vec<(bool, &str)> = names.iter().map(|(dotted, name)| (*dotted, name.as_str())).collect();
            if let Some(Some(feature)) = linker.names_in_chain(Written::In(scope), &chain, None, false).last() {
                for candidate in linker.features_after(*feature) {
                    if let Some(name) = ast.text(candidate, Prop::Name).filter(|name| !name.is_empty()) {
                        offer_named(&mut items, candidate, name);
                    }
                }
            }
        }
        Wanted::MemberOf(chain) => {
            let names = chain_names(&chain);
            let chain: Vec<(bool, &str)> = names.iter().map(|(dotted, name)| (*dotted, name.as_str())).collect();
            if let Some(Some(namespace)) = linker.names_in_chain(Written::In(scope), &chain, None, false).last() {
                for member in ast.contents(*namespace) {
                    let Some(name) = ast.text(member, Prop::Name).filter(|name| !name.is_empty()) else { continue };
                    if linker.member_of(*namespace, name) == Some(member) {
                        offer_named(&mut items, member, name);
                    }
                }
            }
        }
        Wanted::Definition => {
            let mut elsewhere = Vec::new();
            for &(node, name) in named.iter().filter(|(node, _)| ast[*node].ty.is_definition()) {
                if linker.named_in(scope, name, true) == Some(node) {
                    offer_named(&mut items, node, name);
                } else {
                    elsewhere.push((node, name));
                }
            }
            // A definition not in scope by its name alone is written with its
            // qualified name.
            for (node, name) in elsewhere {
                let qualified = written_qualified_name(ast, node);
                offer(&mut items, qualified.clone(), item(node, name, qualified, false));
            }
        }
        Wanted::Element => {
            for &(node, name) in &named {
                if ast[node].ty.is_member() && linker.named_in(scope, name, false) == Some(node) {
                    offer_named(&mut items, node, name);
                }
            }
        }
    }
    Value::Array(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chains_before_the_cursor() {
        assert_eq!(chain_before("connect beverage.prepareCoffee", 30), "beverage.prepareCoffee");
        assert_eq!(chain_before("x : Pkg::'Sub pkg'", 18), "Pkg::'Sub pkg'");
        let names = chain_names("Pkg::'Sub.pkg'.feature");
        assert_eq!(names, [(false, "Pkg".into()), (false, "Sub.pkg".into()), (true, "feature".into())]);
    }

    #[test]
    fn the_name_typed() {
        assert_eq!(typed_name("part heater : Ther;", 18), (14, 18, false));
        assert_eq!(typed_name("part heater : Ther;", 16), (14, 18, false));
        assert_eq!(typed_name("satisfy 'Fresh ti';", 17), (8, 18, true));
        assert_eq!(typed_name("satisfy 'a' and 'b", 18), (16, 18, true));
        assert_eq!(typed_name("satisfy 'it\\'s", 14), (8, 14, true));
    }

    #[test]
    fn what_a_name_typed_may_be() {
        assert_eq!(wanted("    part heater : ", 18), Some((Wanted::Definition, 16)));
        assert_eq!(wanted("    part heater:Th", 16), Some((Wanted::Definition, 15)));
        assert_eq!(wanted("    port p : ~", 14), Some((Wanted::Definition, 11)));
        assert_eq!(wanted("    part def A :> ", 18), Some((Wanted::Definition, 15)));
        assert_eq!(wanted("    part a :> ", 14), Some((Wanted::Element, 11)));
        assert_eq!(wanted("    view v defined by ", 22), Some((Wanted::Definition, 11)));
        assert_eq!(wanted("    connect pump.", 17), Some((Wanted::FeatureOf("pump".into()), 16)));
        assert_eq!(wanted("    import Hardware::", 21), Some((Wanted::MemberOf("Hardware".into()), 19)));
        assert_eq!(wanted("    satisfy r by ", 17), Some((Wanted::Element, 14)));
        assert_eq!(wanted("    perform ", 12), Some((Wanted::Element, 4)));
        assert_eq!(wanted("    flow of ", 12), Some((Wanted::Definition, 9)));
        assert_eq!(wanted("    attribute m = ", 18), Some((Wanted::Element, 16)));
        assert_eq!(wanted("    part heater ", 16), None);
        assert_eq!(wanted("    part ", 9), None);
        assert_eq!(wanted("    x = 1..", 11), None);
    }
}
