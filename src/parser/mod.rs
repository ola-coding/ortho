//! Reads SysML v2 text into a tree.
pub mod ast;
mod grammar;
mod lexer;
pub use lexer::KEYWORDS;
pub(crate) mod names;
pub mod scope;
pub(crate) mod validator;
pub mod workspace;

use ast::{Ast, NodeId};

/// Why a file does not parse. A file stops at its first syntax error.
#[derive(Debug)]
pub struct SyntaxError {
    /// Where, in bytes.
    pub offset: usize,
    pub message: String,
}

/// Adds a file's tree to `ast` and returns its root. A file that does not parse adds nothing.
pub fn parse(ast: &mut Ast, text: &str) -> Result<NodeId, SyntaxError> {
    grammar::parse(ast, text)
}

pub use grammar::{Continuation, declaration_starts};

/// A name as SysML v2 writes it: as it is if it is a basic name and no keyword,
/// else in quotes.
pub fn written_name(name: &str) -> String {
    let basic = name.chars().next().is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
        && name.chars().all(|c| c == '_' || c.is_ascii_alphanumeric());
    if basic && !KEYWORDS.contains(&name) { name.to_string() } else { quoted_name(name) }
}

/// A name in single quotes, as SysML v2 writes one that is not a basic name.
pub fn quoted_name(name: &str) -> String {
    format!("'{}'", name.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// What may come where `text` breaks off: what the grammar would take next, for an
/// editor to complete.
pub fn continuation(text: &str) -> Continuation {
    grammar::continuation(text)
}

/// The line and character of `offset`, from 1, as an editor counts them: a character
/// outside the basic plane counts as two.
pub fn position(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset];
    let line_start = before.rfind(['\n', '\r']).map_or(0, |i| i + 1);
    let line = before.match_indices(['\n', '\r']).filter(|(i, _)| !before[*i..].starts_with("\r\n")).count();
    (line + 1, before[line_start..].encode_utf16().count() + 1)
}
