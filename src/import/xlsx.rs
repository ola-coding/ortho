//! The sheets of an Excel workbook, `.xlsx`: a zip archive of XML parts, as Office
//! Open XML (ECMA-376) has them. Only what each cell holds is read, as text, not how
//! it is formatted. Elements are matched by their local names, so the namespaces of
//! the transitional and the strict form do not matter.
use super::table::Sheet;
use super::zip;
use roxmltree::{Document, Node};
use std::collections::HashMap;

/// Each worksheet, in the order the workbook lists them.
pub fn sheets(archive: &[u8]) -> Result<Vec<Sheet>, String> {
    if archive.starts_with(b"\xd0\xcf\x11\xe0") {
        return Err("it is saved with a password, or in Excel's older .xls format: save it as .xlsx with none".into());
    }
    let parts: HashMap<String, Vec<u8>> =
        zip::files(archive, |name| name.ends_with(".xml") || name.ends_with(".rels"))?.into_iter().collect();
    let part = |name: &str| -> Result<Option<String>, String> {
        parts
            .get(name)
            .map(|bytes| String::from_utf8(bytes.clone()).map_err(|_| format!("{name} is not UTF-8")))
            .transpose()
    };
    let workbook = part("xl/workbook.xml")?.ok_or("it is not an Excel workbook: it has no xl/workbook.xml")?;
    let workbook = parse(&workbook, "xl/workbook.xml")?;
    let relationships = part("xl/_rels/workbook.xml.rels")?.unwrap_or_default();
    let relationships = if relationships.is_empty() { None } else { Some(parse(&relationships, "its relationships")?) };
    // Each relationship's target, by its identifier, and the shared strings'.
    let mut targets = HashMap::new();
    let mut shared = "xl/sharedStrings.xml".to_string();
    for relationship in relationships.iter().flat_map(|document| named(document.root_element(), "Relationship")) {
        let (Some(id), Some(target)) = (relationship.attribute("Id"), relationship.attribute("Target")) else {
            continue;
        };
        let target = match target.strip_prefix('/') {
            Some(absolute) => absolute.to_string(),
            None => format!("xl/{target}"),
        };
        if relationship.attribute("Type").is_some_and(|kind| kind.ends_with("/sharedStrings")) {
            shared = target.clone();
        }
        targets.insert(id.to_string(), target);
    }
    let strings = match part(&shared)? {
        Some(text) => {
            let document = parse(&text, &shared)?;
            named(document.root_element(), "si").map(|item| string(item)).collect()
        }
        None => Vec::new(),
    };
    let mut sheets = Vec::new();
    for sheet in named(workbook.root_element(), "sheet") {
        let name = sheet.attribute("name").unwrap_or_default().to_string();
        // The relationship naming its part is in a namespace of its own, which the two
        // forms name differently.
        let id = sheet.attributes().find(|attribute| attribute.name() == "id" && attribute.namespace().is_some());
        let Some(target) = id.and_then(|id| targets.get(id.value())) else {
            continue;
        };
        let Some(text) = part(target)? else {
            continue;
        };
        let document = parse(&text, target)?;
        if document.root_element().tag_name().name() != "worksheet" {
            continue;
        }
        sheets.push(Sheet { name, rows: rows(&document, &strings) });
    }
    Ok(sheets)
}

fn parse<'t>(text: &'t str, name: &str) -> Result<Document<'t>, String> {
    Document::parse(text).map_err(|error| format!("{name} is not well-formed XML: {error}"))
}

/// The elements below `node` of this local name.
fn named<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.descendants().filter(move |child| child.is_element() && child.tag_name().name() == name)
}

/// A string's text: of its `t` elements, those of the phonetic guide `rPh` left out.
fn string(item: Node) -> String {
    let text: String = named(item, "t")
        .filter(|t| !t.ancestors().any(|ancestor| ancestor.tag_name().name() == "rPh"))
        .filter_map(|t| t.text())
        .collect();
    unescape(&text)
}

/// A string with the characters Excel writes as `_x000D_` written out.
fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("_x") {
        out.push_str(&rest[..at]);
        let code = rest.get(at + 2..at + 6).filter(|_| rest.get(at + 6..at + 7) == Some("_"));
        match code.and_then(|hex| u32::from_str_radix(hex, 16).ok()).and_then(char::from_u32) {
            Some(c) => {
                out.push(c);
                rest = &rest[at + 7..];
            }
            None => {
                out.push_str("_x");
                rest = &rest[at + 2..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// A worksheet's rows, each with its number and its cells' text, a cell missing from
/// the part empty.
fn rows(document: &Document, strings: &[String]) -> Vec<(usize, Vec<String>)> {
    let mut rows = Vec::new();
    for row in named(document.root_element(), "row") {
        let number = row.attribute("r").and_then(|r| r.parse().ok()).unwrap_or(rows.last().map_or(1, |(n, _)| n + 1));
        let mut cells: Vec<String> = Vec::new();
        for cell in row.children().filter(|child| child.tag_name().name() == "c") {
            let column = cell.attribute("r").and_then(column).unwrap_or(cells.len());
            if cells.len() <= column {
                cells.resize(column + 1, String::new());
            }
            cells[column] = value(cell, strings);
        }
        rows.push((number, cells));
    }
    rows
}

/// A cell reference's column, counted from 0: 2 for `C5`.
fn column(reference: &str) -> Option<usize> {
    let letters: String = reference.chars().take_while(char::is_ascii_alphabetic).collect();
    if letters.is_empty() {
        return None;
    }
    letters
        .chars()
        .try_fold(0usize, |n, c| Some(n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)))
        .map(|n| n - 1)
}

/// A cell's text: a shared or inline string, a Boolean, or a number as written, an
/// integer without the `.0` some tools add.
fn value(cell: Node, strings: &[String]) -> String {
    let v = cell.children().find(|child| child.tag_name().name() == "v").and_then(|v| v.text()).unwrap_or_default();
    match cell.attribute("t").unwrap_or("n") {
        "s" => v.trim().parse::<usize>().ok().and_then(|index| strings.get(index)).cloned().unwrap_or_default(),
        "inlineStr" => cell.children().find(|child| child.tag_name().name() == "is").map(string).unwrap_or_default(),
        "b" => if v.trim() == "1" { "TRUE" } else { "FALSE" }.to_string(),
        "n" => match v.trim().parse::<f64>() {
            Ok(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{}", n as i64),
            _ => v.to_string(),
        },
        _ => unescape(v),
    }
}
