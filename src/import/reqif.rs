//! What a ReqIF file holds (OMG ReqIF 1.2), read into what the import maps: the items,
//! each with its attributes by name, the specifications that order them into a tree,
//! and the links between them. Elements are matched by their local names, so the
//! namespaces DOORS, Polarion and other tools write them in do not matter.
use roxmltree::{Document, Node};
use std::collections::HashMap;

/// A ReqIF file, or the ReqIF files of one archive.
#[derive(Default)]
pub struct ReqIf {
    /// The `TITLE` of its header, which may be empty.
    pub title: String,
    /// The tool that wrote the requirements, its `SOURCE-TOOL-ID`.
    pub tool: String,
    /// The items, `SPEC-OBJECT`s, in the order the file lists them.
    pub objects: Vec<Object>,
    pub specifications: Vec<Specification>,
    /// The links, `SPEC-RELATION`s.
    pub relations: Vec<Relation>,
    /// How many pictures and other embedded objects the text held.
    pub pictures: usize,
}

/// An item: a requirement, a heading, a test case or anything else a tool exports.
pub struct Object {
    /// Its `IDENTIFIER`, which is the tool's and unique in the file, but rarely what
    /// people call the item.
    pub identifier: String,
    pub long_name: Option<String>,
    /// The name of its type, such as `Heading` or `Software Requirement`.
    pub type_name: Option<String>,
    /// Its attributes, by the names their definitions give them.
    pub attributes: Vec<(String, Value)>,
}

/// An attribute's value.
#[derive(Clone)]
pub enum Value {
    /// Text, plain or XHTML, as paragraphs.
    Text(Vec<String>),
    /// The labels of the enumeration values chosen.
    Labels(Vec<String>),
    /// An integer, real, Boolean or date, as written.
    Plain(String),
}

impl Value {
    /// The value as one line of text.
    pub fn line(&self) -> String {
        match self {
            Value::Text(paragraphs) | Value::Labels(paragraphs) => paragraphs.join(" "),
            Value::Plain(text) => text.clone(),
        }
    }
}

impl Object {
    /// The value of the attribute of this name, ignoring case.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.attributes.iter().find(|(own, _)| own.eq_ignore_ascii_case(name)).map(|(_, value)| value)
    }

    /// The value of the attribute of this name as one line, if it has text.
    pub fn line(&self, name: &str) -> Option<String> {
        self.get(name).map(Value::line).filter(|line| !line.is_empty())
    }

    /// The value of the attribute of this name as paragraphs.
    pub fn paragraphs(&self, name: &str) -> Vec<String> {
        match self.get(name) {
            Some(Value::Text(paragraphs)) => paragraphs.clone(),
            Some(value) => Some(value.line()).filter(|line| !line.is_empty()).into_iter().collect(),
            None => Vec::new(),
        }
    }
}

/// A specification: a document, module or Live Document, its items in a tree.
pub struct Specification {
    pub long_name: Option<String>,
    pub attributes: Vec<(String, Value)>,
    pub children: Vec<Hierarchy>,
}

impl Specification {
    /// The value of the attribute of this name as one line, if it has text.
    pub fn line(&self, name: &str) -> Option<String> {
        let value = self.attributes.iter().find(|(own, _)| own.eq_ignore_ascii_case(name)).map(|(_, value)| value);
        value.map(Value::line).filter(|line| !line.is_empty())
    }
}

/// An item's place in a specification's tree.
pub struct Hierarchy {
    /// The item's `IDENTIFIER`.
    pub object: String,
    /// Whether it is a cell of a table, which DOORS exports as items below the table.
    pub table_internal: bool,
    pub children: Vec<Hierarchy>,
}

/// A link from one item to another, as its type names it, such as `verifies`.
pub struct Relation {
    pub type_name: Option<String>,
    pub source: String,
    pub target: String,
}

/// Reads one ReqIF file into `into`, so the files of an archive read as one.
pub fn read(text: &str, into: &mut ReqIf) -> Result<(), String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let document = Document::parse(text).map_err(|error| format!("it is not well-formed XML: {error}"))?;
    let root = document.root_element();
    if root.tag_name().name() != "REQ-IF" {
        return Err(format!("it is not ReqIF: its root element is <{}>, not <REQ-IF>", root.tag_name().name()));
    }
    if let Some(header) = first(root, "REQ-IF-HEADER") {
        if into.title.is_empty() {
            into.title = child_text(header, "TITLE");
        }
        if into.tool.is_empty() {
            into.tool = child_text(header, "SOURCE-TOOL-ID");
        }
    }
    let Some(content) = first(root, "REQ-IF-CONTENT") else {
        return Ok(());
    };

    let labels: HashMap<&str, String> = descendants(content, "ENUM-VALUE")
        .filter_map(|value| Some((value.attribute("IDENTIFIER")?, enum_label(value))))
        .collect();
    let mut reader = Reader { labels, definitions: HashMap::new(), pictures: 0 };
    // The definitions first, by identifier, each with its default, then each type's.
    let mut types: HashMap<&str, (Option<String>, Vec<&str>)> = HashMap::new();
    for spec_type in children(first_child(content, "SPEC-TYPES"), None) {
        let mut own = Vec::new();
        for definition in spec_type.descendants().filter(|node| is_named_like(*node, "ATTRIBUTE-DEFINITION-")) {
            // A definition is named by its LONG-NAME, which ReqIF leaves optional, or else
            // by its identifier.
            let Some(identifier) = definition.attribute("IDENTIFIER") else {
                continue;
            };
            let name = definition.attribute("LONG-NAME").unwrap_or(identifier);
            let default = first_child(definition, "DEFAULT-VALUE")
                .and_then(|default| default.children().find(|node| is_named_like(*node, "ATTRIBUTE-VALUE-")))
                .and_then(|value| reader.value(value));
            reader.definitions.insert(identifier, (name.to_string(), default));
            own.push(identifier);
        }
        if let Some(identifier) = spec_type.attribute("IDENTIFIER") {
            types.insert(identifier, (spec_type.attribute("LONG-NAME").map(String::from), own));
        }
    }

    for object in children(first_child(content, "SPEC-OBJECTS"), Some("SPEC-OBJECT")) {
        let type_ref = reference(object, "TYPE");
        let spec_type = type_ref.and_then(|identifier| types.get(identifier));
        let attributes = reader.attributes(object, spec_type.map(|(_, own)| own.as_slice()).unwrap_or_default());
        into.objects.push(Object {
            identifier: object.attribute("IDENTIFIER").unwrap_or_default().to_string(),
            long_name: object.attribute("LONG-NAME").map(String::from),
            type_name: spec_type.and_then(|(name, _)| name.clone()),
            attributes,
        });
    }
    for relation in children(first_child(content, "SPEC-RELATIONS"), Some("SPEC-RELATION")) {
        let (Some(source), Some(target)) = (reference(relation, "SOURCE"), reference(relation, "TARGET")) else {
            continue;
        };
        let type_name = reference(relation, "TYPE").and_then(|identifier| types.get(identifier)?.0.clone());
        into.relations.push(Relation { type_name, source: source.to_string(), target: target.to_string() });
    }
    for specification in children(first_child(content, "SPECIFICATIONS"), Some("SPECIFICATION")) {
        let own = reference(specification, "TYPE").and_then(|identifier| types.get(identifier));
        let attributes = reader.attributes(specification, own.map(|(_, own)| own.as_slice()).unwrap_or_default());
        into.specifications.push(Specification {
            long_name: specification.attribute("LONG-NAME").map(String::from),
            attributes,
            children: hierarchy(specification),
        });
    }
    into.pictures += reader.pictures;
    Ok(())
}

/// What reading the values needs: each enumeration value's label, and each attribute
/// definition's name and default.
struct Reader<'a> {
    labels: HashMap<&'a str, String>,
    definitions: HashMap<&'a str, (String, Option<Value>)>,
    pictures: usize,
}

impl Reader<'_> {
    /// An item's or a specification's attributes, by name: the values it gives, then
    /// the defaults of those its type defines and it leaves out.
    fn attributes(&mut self, element: Node, own: &[&str]) -> Vec<(String, Value)> {
        let mut attributes = Vec::new();
        let mut given = Vec::new();
        for value in children(first_child(element, "VALUES"), None) {
            let Some(definition) = reference(value, "DEFINITION") else {
                continue;
            };
            given.push(definition.to_string());
            let Some(parsed) = self.value(value) else {
                continue;
            };
            if let Some((name, _)) = self.definitions.get(definition) {
                attributes.push((name.clone(), parsed));
            }
        }
        for identifier in own {
            if given.iter().any(|given| given == identifier) {
                continue;
            }
            if let Some((name, Some(default))) = self.definitions.get(identifier) {
                attributes.push((name.clone(), default.clone()));
            }
        }
        attributes
    }

    /// An `ATTRIBUTE-VALUE-…` element's value.
    fn value(&mut self, value: Node) -> Option<Value> {
        let kind = value.tag_name().name().strip_prefix("ATTRIBUTE-VALUE-")?;
        Some(match kind {
            "XHTML" => {
                let the_value = first_child(value, "THE-VALUE")?;
                Value::Text(xhtml_paragraphs(the_value, &mut self.pictures))
            }
            "ENUMERATION" => Value::Labels(
                descendants(value, "ENUM-VALUE-REF")
                    .filter_map(|reference| reference.text())
                    .map(|identifier| self.labels.get(identifier.trim()).cloned().unwrap_or_default())
                    .filter(|label| !label.is_empty())
                    .collect(),
            ),
            "STRING" => Value::Text(plain_paragraphs(value.attribute("THE-VALUE")?)),
            _ => Value::Plain(value.attribute("THE-VALUE")?.trim().to_string()),
        })
    }
}

/// An enumeration value's label: its `LONG-NAME`, else what it stands for.
fn enum_label(value: Node) -> String {
    if let Some(name) = value.attribute("LONG-NAME") {
        return one_line(name);
    }
    let embedded = first(value, "EMBEDDED-VALUE");
    let other = embedded.and_then(|embedded| embedded.attribute("OTHER-CONTENT")).filter(|text| !text.is_empty());
    one_line(other.or(embedded.and_then(|embedded| embedded.attribute("KEY"))).unwrap_or_default())
}

/// The tree below a specification or an item's place in it.
fn hierarchy(parent: Node) -> Vec<Hierarchy> {
    children(first_child(parent, "CHILDREN"), Some("SPEC-HIERARCHY"))
        .filter_map(|node| {
            Some(Hierarchy {
                object: reference(node, "OBJECT")?.to_string(),
                table_internal: node.attribute("IS-TABLE-INTERNAL") == Some("true"),
                children: hierarchy(node),
            })
        })
        .collect()
}

/// The identifier a reference holds: the text of the `…-REF` inside `parent`'s child
/// of this name.
fn reference<'a>(parent: Node<'a, '_>, name: &str) -> Option<&'a str> {
    let wrapper = first_child(parent, name)?;
    let reference = wrapper.children().find(Node::is_element)?;
    reference.text().map(str::trim).filter(|text| !text.is_empty())
}

fn first<'a, 'input>(parent: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    parent.descendants().find(|node| node.is_element() && node.tag_name().name() == name)
}

fn first_child<'a, 'input>(parent: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    parent.children().find(|node| node.is_element() && node.tag_name().name() == name)
}

/// The element children of `parent`, of one name or all.
fn children<'a, 'input>(
    parent: Option<Node<'a, 'input>>,
    name: Option<&'static str>,
) -> impl Iterator<Item = Node<'a, 'input>> {
    let all = parent.into_iter().flat_map(|parent| parent.children());
    all.filter(move |node| node.is_element() && name.is_none_or(|name| node.tag_name().name() == name))
}

fn descendants<'a, 'input>(parent: Node<'a, 'input>, name: &'static str) -> impl Iterator<Item = Node<'a, 'input>> {
    parent.descendants().filter(move |node| node.is_element() && node.tag_name().name() == name)
}

fn is_named_like(node: Node, prefix: &str) -> bool {
    node.is_element() && node.tag_name().name().starts_with(prefix) && !node.tag_name().name().ends_with("-REF")
}

fn child_text(parent: Node, name: &str) -> String {
    first_child(parent, name).map(|node| one_line(node.text().unwrap_or_default())).unwrap_or_default()
}

/// Text on one line: each run of white space one space, control characters dropped.
pub fn one_line(text: &str) -> String {
    let mut line = Paragraphs::default();
    line.push_text(text);
    line.finish().join(" ")
}

/// A plain string as paragraphs, one for each line with text.
pub fn plain_paragraphs(text: &str) -> Vec<String> {
    text.lines().map(one_line).filter(|line| !line.is_empty()).collect()
}

/// XHTML as paragraphs: one for each block, list item, table row and line break, its
/// white space collapsed, a list item marked as in Markdown. Pictures are counted and
/// left out, with the text an `<object>` holds in their place, which is the same
/// picture again.
fn xhtml_paragraphs(node: Node, pictures: &mut usize) -> Vec<String> {
    let mut paragraphs = Paragraphs::default();
    xhtml(node, &mut paragraphs, pictures);
    paragraphs.finish()
}

const BLOCKS: &[&str] = &[
    "p",
    "div",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "pre",
    "blockquote",
    "dl",
    "dt",
    "dd",
    "address",
    "caption",
];

fn xhtml(node: Node, paragraphs: &mut Paragraphs, pictures: &mut usize) {
    for child in node.children() {
        if child.is_text() {
            paragraphs.push_text(child.text().unwrap_or_default());
            continue;
        }
        if !child.is_element() {
            continue;
        }
        match child.tag_name().name() {
            "object" | "img" => *pictures += 1,
            "br" => paragraphs.end(),
            "li" => {
                paragraphs.end();
                let ordered = child.parent_element().is_some_and(|list| list.tag_name().name() == "ol");
                if ordered {
                    // This item and those before it.
                    let place = child.prev_siblings().filter(|sibling| sibling.is_element()).count();
                    paragraphs.push_mark(&format!("{place}. "));
                } else {
                    paragraphs.push_mark("- ");
                }
                xhtml(child, paragraphs, pictures);
                paragraphs.end();
            }
            "td" | "th" => {
                if !paragraphs.current.is_empty() {
                    paragraphs.push_mark(" | ");
                }
                xhtml(child, paragraphs, pictures);
            }
            name if BLOCKS.contains(&name) => {
                paragraphs.end();
                xhtml(child, paragraphs, pictures);
                paragraphs.end();
            }
            _ => xhtml(child, paragraphs, pictures),
        }
    }
}

/// Paragraphs being gathered from text, each run of white space one space.
#[derive(Default)]
struct Paragraphs {
    done: Vec<String>,
    current: String,
    space: bool,
    /// Whether the paragraph has text, not only a list item's mark or bars.
    text: bool,
}

impl Paragraphs {
    fn push_text(&mut self, text: &str) {
        for c in text.chars() {
            if c.is_whitespace() {
                self.space = !self.current.is_empty();
            } else if !c.is_control() {
                if self.space {
                    self.current.push(' ');
                    self.space = false;
                }
                self.current.push(c);
                self.text = true;
            }
        }
    }

    /// A list item's mark, or the bar between table cells, which is not text.
    fn push_mark(&mut self, mark: &str) {
        self.current.push_str(mark);
        self.space = false;
    }

    fn end(&mut self) {
        let paragraph = std::mem::take(&mut self.current);
        if std::mem::take(&mut self.text) {
            self.done.push(paragraph.trim_end_matches([' ', '|']).to_string());
        }
        self.space = false;
    }

    fn finish(mut self) -> Vec<String> {
        self.end();
        self.done
    }
}
