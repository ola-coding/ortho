//! An expression as SysML's textual notation writes it, from its tree:
//! `capacity >= 1.5 [L]`. The spacing is the notation's usual one, whatever the
//! file has, and the brackets the file has are kept, so the expression means what
//! it did.
use crate::parser::KEYWORDS;
use crate::parser::ast::{Ast, NodeId, Prop, Type};

/// The text of the expression `node`.
pub fn expression_text(ast: &Ast, node: NodeId) -> String {
    let part = |prop: Prop| ast.child(node, prop).map(|child| expression_text(ast, child)).unwrap_or_default();
    let name = |prop: Prop| ast.text(node, prop).map(name_as_written).unwrap_or_default();
    let listed = |prop: Prop| ast.children(node, prop).map(|child| expression_text(ast, child)).collect::<Vec<_>>();
    let operator = ast.text(node, Prop::Operator).unwrap_or("");
    let invocation = || {
        if ast.flag(node, Prop::Invocation) {
            format!("({})", listed(Prop::Arguments).join(", "))
        } else {
            String::new()
        }
    };
    match ast[node].ty {
        Type::IfExpression => format!("if {} ? {} else {}", part(Prop::Condition), part(Prop::Then), part(Prop::Else)),
        Type::OperatorExpression => format!("{} {operator} {}", part(Prop::Left), part(Prop::Right)),
        Type::PrefixExpression => format!("{}{}", spaced_after(operator), part(Prop::Operand)),
        Type::ClassificationExpression => format!("{}{}", spaced_after(operator), name(Prop::Type)),
        Type::ExtentExpression => format!("all {}", name(Prop::Type)),
        Type::FeatureChainExpression => {
            format!("{}.{}{}", part(Prop::Source), name(Prop::Member), invocation())
        }
        Type::MetadataAccessExpression => format!("{}.metadata", part(Prop::Source)),
        Type::CollectExpression => format!("{}.{}", part(Prop::Source), part(Prop::Body)),
        Type::SelectExpression => format!("{}.?{}", part(Prop::Source), part(Prop::Body)),
        Type::InvocationOperation => {
            let applied = if ast.child(node, Prop::Body).is_some() {
                format!(" {}", part(Prop::Body))
            } else if ast.text(node, Prop::Reference).is_some() {
                format!(" {}", name(Prop::Reference))
            } else {
                format!("({})", listed(Prop::Arguments).join(", "))
            };
            format!("{}->{}{applied}", part(Prop::Source), name(Prop::Function))
        }
        Type::BracketExpression => format!("{} [{}]", part(Prop::Source), listed(Prop::Index).join(", ")),
        Type::IndexExpression => format!("{}#({})", part(Prop::Source), listed(Prop::Index).join(", ")),
        Type::LiteralExpression => literal_as_written(ast.text(node, Prop::Value).unwrap_or("")),
        Type::ConstructorExpression => format!("new {}({})", name(Prop::Type), listed(Prop::Arguments).join(", ")),
        Type::FeatureReferenceExpression => format!("{}{}", name(Prop::Name), invocation()),
        Type::SequenceExpression => format!("({})", listed(Prop::Items).join(", ")),
        // A body that declares parameters, `{ in x; x > 0 }`, is shown by its result alone.
        Type::BodyExpression => format!("{{ {} }}", part(Prop::Result)),
        Type::Argument => match ast.text(node, Prop::Name) {
            Some(argument) => format!("{} = {}", name_as_written(argument), part(Prop::Value)),
            None => part(Prop::Value),
        },
        _ => String::new(),
    }
}

/// A prefix operator as written before its operand: `not x`, but `-x` and `@T`.
fn spaced_after(operator: &str) -> String {
    if operator.starts_with(|c: char| c.is_alphabetic()) { format!("{operator} ") } else { operator.to_string() }
}

/// A name as the notation writes it: quoted, `'°C'`, unless it is a basic name and
/// no keyword. Each part of a qualified name is quoted on its own: `SI::'°C'`.
pub fn name_as_written(name: &str) -> String {
    name.split("::").map(part_as_written).collect::<Vec<_>>().join("::")
}

fn part_as_written(name: &str) -> String {
    let mut chars = name.chars();
    let basic = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !KEYWORDS.contains(&name);
    if basic {
        return name.to_string();
    }
    format!("'{}'", name.replace('\\', "\\\\").replace('\'', "\\'"))
}

/// A literal's value as written. The tree keeps a string without its quotes, so
/// what is no number and no `true`, `false`, `null` or `*` is a string.
fn literal_as_written(value: &str) -> String {
    let number = value.starts_with(|c: char| c.is_ascii_digit())
        || (value.starts_with('.') && value[1..].starts_with(|c: char| c.is_ascii_digit()));
    if number || matches!(value, "true" | "false" | "null" | "*") {
        return value.to_string();
    }
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The names of `A::b.c`, each with whether a dot comes before it.
pub fn split_chain(chain: &str) -> Vec<(bool, String)> {
    let mut names = Vec::new();
    for (i, feature) in chain.split('.').enumerate() {
        for (j, name) in feature.split("::").enumerate() {
            names.push((i > 0 && j == 0, name.to_string()));
        }
    }
    names
}

/// The names a reference or a chain of them is written with: `tank.capacity`.
pub fn chain_of(ast: &Ast, node: NodeId) -> Option<Vec<(bool, String)>> {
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
pub fn owner_of(ast: &Ast, node: NodeId) -> NodeId {
    let mut owner = node;
    while is_expression(ast[owner].ty)
        && let Some(parent) = ast[owner].parent
    {
        owner = parent;
    }
    owner
}

pub fn is_expression(ty: Type) -> bool {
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
