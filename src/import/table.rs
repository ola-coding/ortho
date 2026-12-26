//! Requirements kept in a sheet, of an Excel workbook or a CSV file, read into what a
//! ReqIF file holds, so that both are mapped alike. No standard says how such a list
//! is laid out: its header row is found by the column that holds the requirement text,
//! and each column by its header. A row with text is a requirement, and a row with one
//! cell filled and no text a heading.
use super::reqif::{Hierarchy, Object, ReqIf, Specification, Value, one_line, plain_paragraphs};

/// A sheet, its rows each with the number Excel shows beside it.
pub struct Sheet {
    pub name: String,
    pub rows: Vec<(usize, Vec<String>)>,
}

/// What reading the sheets left out or wrote differently, beside what the mapping does.
#[derive(Default)]
pub struct Notes {
    pub left_out: Vec<String>,
    pub changed: Vec<String>,
}

/// What a column holds.
#[derive(Clone, Copy, PartialEq)]
enum Role {
    Id,
    Text,
    Title,
    Status,
    Method,
    Section,
    Parent,
}

/// The headers each column is found by, compared as `compared` makes them, the first
/// named winning when a sheet has two.
const ROLES: &[(Role, &[&str])] = &[
    (Role::Text, &["requirement", "requirementtext", "text", "statement", "description"]),
    (Role::Id, &["id", "reqid", "requirementid", "identifier", "key", "no", "number"]),
    (Role::Title, &["title", "name", "summary"]),
    (Role::Status, &["status", "state"]),
    (Role::Method, &["verificationmethod", "verification", "method"]),
    (Role::Section, &["section", "chapter", "category", "group", "area"]),
    (Role::Parent, &["parent", "parentid"]),
];

/// The headers the text is looked for under, as people write them.
const TEXT_HEADERS: &str = "Requirement, Requirement text, Text, Statement or Description";

/// How many rows with anything in them, from the top, the header row is looked for in.
const HEADER_WITHIN: usize = 20;

/// The requirements of these sheets: a package for each sheet with a header row, named
/// after the sheet, or after the file, `stem`, when it is the only one.
pub fn read(sheets: &[Sheet], stem: &str) -> Result<(ReqIf, Notes), String> {
    let headed: Vec<(&Sheet, usize, Columns)> =
        sheets.iter().filter_map(|sheet| header(sheet).map(|(at, columns)| (sheet, at, columns))).collect();
    if headed.is_empty() {
        let first = sheets.iter().find_map(|sheet| {
            let (_, cells) = sheet.rows.iter().find(|(_, cells)| cells.iter().any(|cell| !cell.trim().is_empty()))?;
            let cells: Vec<String> = cells.iter().map(|cell| one_line(cell)).collect();
            Some(format!("; its first row is {}", cells.join(" | ").trim_end_matches([' ', '|'])))
        });
        return Err(format!(
            "it has no header row naming the requirement text: ortho looks in the first {HEADER_WITHIN} rows for a \
             column named {TEXT_HEADERS}{}",
            first.unwrap_or_default()
        ));
    }
    let several = headed.len() > 1;
    let mut reqif = ReqIf::default();
    let mut found = Found::default();
    for (index, (sheet, at, columns)) in headed.iter().enumerate() {
        let name = if several { sheet.name.clone() } else { stem.to_string() };
        let label = if several { format!("{} ", sheet.name) } else { String::new() };
        let children = read_sheet(index, sheet, *at, columns, &label, &mut reqif, &mut found);
        reqif.specifications.push(Specification { long_name: Some(name), attributes: Vec::new(), children });
    }
    let unheaded: Vec<&str> =
        sheets.iter().filter(|sheet| header(sheet).is_none()).map(|sheet| sheet.name.as_str()).collect();
    Ok((reqif, found.notes(&unheaded)))
}

/// How many columns a sheet's header row is found to have, none when it has no header
/// row: which separator splits a CSV file right.
pub fn columns_found(sheet: &Sheet) -> usize {
    header(sheet).map_or(0, |(_, columns)| columns.roles.len())
}

/// The columns of a header row: the role of each that has one, and each header.
struct Columns {
    roles: Vec<(Role, usize)>,
    headers: Vec<String>,
}

impl Columns {
    fn of(&self, role: Role) -> Option<usize> {
        self.roles.iter().find(|(own, _)| *own == role).map(|(_, column)| *column)
    }
}

/// A sheet's header row, as an index into its rows, and its columns: the first of its
/// first rows with a column for the text.
fn header(sheet: &Sheet) -> Option<(usize, Columns)> {
    let filled =
        sheet.rows.iter().enumerate().filter(|(_, (_, cells))| cells.iter().any(|cell| !cell.trim().is_empty()));
    for (at, (_, cells)) in filled.take(HEADER_WITHIN) {
        let compared: Vec<String> = cells.iter().map(|cell| compared(cell)).collect();
        let mut roles = Vec::new();
        for (role, names) in ROLES {
            let column = names.iter().find_map(|name| compared.iter().position(|header| header == name));
            if let Some(column) = column.filter(|column| roles.iter().all(|(_, taken)| taken != column)) {
                roles.push((*role, column));
            }
        }
        if roles.iter().any(|(role, _)| *role == Role::Text) {
            return Some((at, Columns { roles, headers: cells.iter().map(|cell| one_line(cell)).collect() }));
        }
    }
    None
}

/// A header as compared: in lower case, its letters and digits only.
fn compared(header: &str) -> String {
    header.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// What reading the rows found to say, each with the rows it is about.
#[derive(Default)]
struct Found {
    /// The headers of the columns with a value nothing is written from.
    columns: Vec<String>,
    above_header: usize,
    no_text: Vec<String>,
    no_id: Vec<String>,
    /// Rows whose parent the sheet does not hold, or holds below them, with the parent.
    unnested: Vec<String>,
}

impl Found {
    fn notes(self, unheaded: &[&str]) -> Notes {
        let mut notes = Notes::default();
        if !self.columns.is_empty() {
            let n = self.columns.len();
            let columns = if n == 1 { "1 column".to_string() } else { format!("{n} columns") };
            notes.left_out.push(format!("{columns} SysML v2 has no place for: {}", self.columns.join(", ")));
        }
        if !self.no_text.is_empty() {
            notes.left_out.push(format!("Rows with no requirement text: {}", self.no_text.join(", ")));
        }
        if self.above_header > 0 {
            let rows = if self.above_header == 1 { "1 row".to_string() } else { format!("{} rows", self.above_header) };
            notes.left_out.push(format!("{rows} above the header row"));
        }
        if !unheaded.is_empty() {
            notes.left_out.push(format!("Sheets with no header row: {}", unheaded.join(", ")));
        }
        if !self.no_id.is_empty() {
            notes
                .changed
                .push(format!("Rows with no ID, given 'Row' and their number as ID: {}", self.no_id.join(", ")));
        }
        if !self.unnested.is_empty() {
            notes.changed.push(format!(
                "Rows not nested in their parent, which the sheet does not hold or holds below them: {}",
                self.unnested.join(", ")
            ));
        }
        notes
    }
}

/// The places of a sheet's items, as a tree.
#[derive(Default)]
struct Tree {
    /// Each place: the item's identifier and the places below it.
    places: Vec<(String, Vec<usize>)>,
    top: Vec<usize>,
}

impl Tree {
    fn add(&mut self, object: String, under: Option<usize>) -> usize {
        let place = self.places.len();
        self.places.push((object, Vec::new()));
        self.below_mut(under).push(place);
        place
    }

    fn below_mut(&mut self, place: Option<usize>) -> &mut Vec<usize> {
        match place {
            Some(place) => &mut self.places[place].1,
            None => &mut self.top,
        }
    }

    /// Whether `other` is `place` or below it.
    fn holds(&self, place: usize, other: usize) -> bool {
        place == other || self.places[place].1.iter().any(|&child| self.holds(child, other))
    }

    fn hierarchy(&self, places: &[usize]) -> Vec<Hierarchy> {
        let node = |&place: &usize| Hierarchy {
            object: self.places[place].0.clone(),
            table_internal: false,
            children: self.hierarchy(&self.places[place].1),
        };
        places.iter().map(node).collect()
    }
}

/// The items of a sheet's rows below its header row, added to `reqif`, and their
/// places; `label` names the sheet before a row's number where there are several.
fn read_sheet(
    index: usize,
    sheet: &Sheet,
    at: usize,
    columns: &Columns,
    label: &str,
    reqif: &mut ReqIf,
    found: &mut Found,
) -> Vec<Hierarchy> {
    let mut tree = Tree::default();
    // The headings open, each with its depth and place.
    let mut headings: Vec<(usize, usize)> = Vec::new();
    // The package a section column names, by the heading it is in.
    let mut sections: Vec<(Option<usize>, String, usize)> = Vec::new();
    // The first place of each ID, and each row naming a parent, for nesting once all are read.
    let mut ids: Vec<(String, usize)> = Vec::new();
    let mut parents: Vec<(usize, Option<usize>, String, String)> = Vec::new();
    found.above_header +=
        sheet.rows[..at].iter().filter(|(_, cells)| cells.iter().any(|c| !c.trim().is_empty())).count();
    let cell = |cells: &[String], role: Role| -> String {
        columns.of(role).and_then(|column| cells.get(column)).map(|text| text.trim().to_string()).unwrap_or_default()
    };
    for (number, cells) in &sheet.rows[at + 1..] {
        let filled: Vec<&String> = cells.iter().filter(|text| !text.trim().is_empty()).collect();
        if filled.is_empty() {
            continue;
        }
        let row = format!("{label}{number}");
        let identifier = format!("{index}:{number}");
        let text = cell(cells, Role::Text);
        if text.is_empty() {
            if let [only] = filled.as_slice() {
                let (depth, title) = numbered(&one_line(only));
                while headings.last().is_some_and(|(open, _)| *open >= depth) {
                    headings.pop();
                }
                let place = tree.add(identifier.clone(), headings.last().map(|(_, place)| *place));
                headings.push((depth, place));
                reqif.objects.push(heading(identifier, title));
            } else {
                found.no_text.push(row);
            }
            continue;
        }
        let mut under = headings.last().map(|(_, place)| *place);
        let section = one_line(&cell(cells, Role::Section));
        if !section.is_empty() {
            let open = sections.iter().find(|(within, name, _)| *within == under && *name == section);
            let place = match open {
                Some((_, _, place)) => *place,
                None => {
                    let identifier = format!("{index}:section:{}", sections.len());
                    let place = tree.add(identifier.clone(), under);
                    sections.push((under, section.clone(), place));
                    reqif.objects.push(heading(identifier, section));
                    place
                }
            };
            under = Some(place);
        }
        let mut id = one_line(&cell(cells, Role::Id));
        if id.is_empty() {
            id = format!("Row {number}");
            found.no_id.push(row.clone());
        }
        let place = tree.add(identifier.clone(), under);
        if !ids.iter().any(|(own, _)| *own == id) {
            ids.push((id.clone(), place));
        }
        let parent = one_line(&cell(cells, Role::Parent));
        if !parent.is_empty() {
            parents.push((place, under, parent, row.clone()));
        }
        let mut attributes = vec![
            ("ReqIF.ForeignID".to_string(), Value::Plain(id)),
            ("ReqIF.Text".to_string(), Value::Text(paragraphs(&text))),
        ];
        let title = one_line(&cell(cells, Role::Title));
        if !title.is_empty() {
            attributes.push(("ReqIF.Name".to_string(), Value::Plain(title)));
        }
        let status = one_line(&cell(cells, Role::Status));
        if !status.is_empty() {
            attributes.push(("Status".to_string(), Value::Plain(status)));
        }
        let methods: Vec<String> = cell(cells, Role::Method)
            .split([',', ';', '/', '\n'])
            .map(one_line)
            .filter(|method| !method.is_empty())
            .collect();
        if !methods.is_empty() {
            attributes.push(("Verification Method".to_string(), Value::Labels(methods)));
        }
        for (column, value) in cells.iter().enumerate() {
            if !value.trim().is_empty() && columns.roles.iter().all(|(_, own)| *own != column) {
                let header = columns.headers.get(column).filter(|header| !header.is_empty());
                let header = header.cloned().unwrap_or_else(|| format!("Column {}", letters(column)));
                if !found.columns.contains(&header) {
                    found.columns.push(header);
                }
            }
        }
        reqif.objects.push(Object { identifier, long_name: None, type_name: None, attributes });
    }
    // Each row naming a parent goes below it, unless the parent is not in the sheet or
    // is below the row, which would make a loop.
    for (place, under, parent, row) in parents {
        match ids.iter().find(|(id, _)| *id == parent) {
            Some(&(_, parent)) if !tree.holds(place, parent) => {
                tree.below_mut(under).retain(|&own| own != place);
                tree.places[parent].1.push(place);
            }
            _ => found.unnested.push(format!("{row} ({parent})")),
        }
    }
    tree.hierarchy(&tree.top)
}

/// A heading with this title.
fn heading(identifier: String, title: String) -> Object {
    Object {
        identifier,
        long_name: None,
        type_name: Some("Heading".to_string()),
        attributes: vec![("ReqIF.ChapterName".to_string(), Value::Plain(title))],
    }
}

/// A heading's depth and title: a number before it, such as 3.1, gives the depth and is
/// no part of the title; with none, it is at the top.
fn numbered(heading: &str) -> (usize, String) {
    let (first, rest) = heading.split_once(' ').unwrap_or((heading, ""));
    let number = first.trim_end_matches(['.', ')']);
    let parts: Vec<&str> = number.split('.').collect();
    let is_number = parts.iter().all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
    if is_number && !rest.trim().is_empty() { (parts.len(), rest.trim().to_string()) } else { (1, heading.to_string()) }
}

/// A cell's text as paragraphs, one for each line, a line marked with a bullet a list
/// item, as in Markdown.
fn paragraphs(text: &str) -> Vec<String> {
    plain_paragraphs(text)
        .into_iter()
        .map(|line| match line.strip_prefix(['•', '◦', '▪']) {
            Some(rest) => format!("- {}", rest.trim_start()),
            None => line,
        })
        .collect()
}

/// A column's letters, as Excel names it: A for the first, AA for the 27th.
pub fn letters(column: usize) -> String {
    let mut letters = Vec::new();
    let mut n = column + 1;
    while n > 0 {
        n -= 1;
        letters.push(char::from(b'A' + (n % 26) as u8));
        n /= 26;
    }
    letters.iter().rev().collect()
}
