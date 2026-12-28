//! A table of requirements as Markdown, laid out as a requirements specification
//! is: a section for each requirement, nested ones under the one they are in, with
//! its ID, statement, rationale and status in a box of its own, and its formal part
//! under them, then a table for each section of what each is derived from, allocated
//! to, satisfied by and verified by: its traceability. GitHub renders it, and lists its
//! headings as an outline.
use crate::diagrams::requirements::{Checked, Row};
use crate::model::verdict::{Outcome, Verdict};
use crate::parser::ast::NodeId;
use std::collections::HashMap;

/// What a Markdown file of requirements says besides its rows.
pub struct Specification<'a> {
    /// The view's name.
    pub heading: &'a str,
    /// The file that declares the view, by name and as the Markdown file links to it.
    pub source: (&'a str, String),
    /// The view's own `doc`, a paragraph each.
    pub introduction: Vec<String>,
    /// Whether the model has a verification case, so that the table says what
    /// verifies each requirement.
    pub verification: bool,
}

/// The Markdown of a table of requirements. `link` gives where an element is
/// declared, as the Markdown file links to it: `../physical.sysml#L159`.
pub fn render_requirements_markdown(
    specification: &Specification,
    rows: &[Row],
    link: &dyn Fn(NodeId) -> Option<String>,
) -> String {
    let mut anchors = Anchors::default();
    anchors.add(specification.heading);
    // A section for each package the requirements are declared in, once there is
    // more than one: a package nested in the one the view exposes is a level below.
    let sectioned = rows.iter().any(|row| row.section != rows[0].section);
    let headings: Vec<String> = rows.iter().map(plain_heading).collect();
    let mut anchor_of: HashMap<NodeId, String> = HashMap::new();
    for (index, (row, heading)) in rows.iter().zip(&headings).enumerate() {
        if sectioned && (index == 0 || rows[index - 1].section != row.section) {
            anchors.add(&row.section.name);
        }
        anchor_of.insert(row.element, anchors.add(heading));
    }
    let label = |row: &Row| row.id.as_deref().or(row.name.as_deref()).unwrap_or("requirement").to_string();
    let cross_reference = |element: NodeId| -> String {
        let row = rows.iter().find(|row| row.element == element);
        match (row, anchor_of.get(&element)) {
            (Some(row), Some(anchor)) => format!("[{}](#{anchor})", escape(&label(row))),
            _ => String::new(),
        }
    };

    let (name, source) = &specification.source;
    let mut out = format!("# {}\n\n", escape(specification.heading));
    out.push_str(&format!(
        "<sub>Rendered by ortho from [{}]({source}). Edit the model, not this file.</sub>\n\n",
        escape(name)
    ));
    for paragraph in &specification.introduction {
        out.push_str(&format!("{}\n\n", paragraph_text(paragraph)));
    }
    let unsatisfied: Vec<String> =
        rows.iter().filter(|row| !row.is_satisfied()).map(|row| cross_reference(row.element)).collect();
    let unverified: Vec<String> =
        rows.iter().filter(|row| row.verified_by.is_empty()).map(|row| cross_reference(row.element)).collect();
    let mut summary = summary_sentence(rows.len(), &unsatisfied, specification.verification.then_some(&unverified));
    let not_met: Vec<String> =
        rows.iter().filter(|row| row.is_not_met()).map(|row| cross_reference(row.element)).collect();
    if !not_met.is_empty() {
        summary.push_str(&format!(" Not met: {}.", not_met.join(", ")));
    }
    for (status, words) in OPEN_STATUSES {
        let open: Vec<String> = rows
            .iter()
            .filter(|row| row.status.as_deref() == Some(status))
            .map(|row| cross_reference(row.element))
            .collect();
        if !open.is_empty() {
            summary.push_str(&format!(" {words}: {}.", open.join(", ")));
        }
    }
    out.push_str(&format!("{summary}\n\n"));

    for (index, (row, heading)) in rows.iter().zip(&headings).enumerate() {
        if sectioned && (index == 0 || rows[index - 1].section != row.section) {
            out.push_str(&format!("## {}\n\n", escape(&row.section.name)));
            for paragraph in &row.section.introduction {
                out.push_str(&format!("{}\n\n", paragraph_text(paragraph)));
            }
        }
        let level = "#".repeat((row.depth + 2 + usize::from(sectioned)).min(6));
        out.push_str(&format!("{level} {}\n\n", escape(heading)));
        out.push_str(&requirement_box(row));
        out.push_str(&formal_box(row, link));
    }

    if !rows.is_empty() {
        out.push_str("## Traceability\n\n");
    }
    // A table for each section, as the requirements of one level are traced alike: the
    // system's are allocated to parts, and a part's derived from the system's.
    for section in rows.chunk_by(|row, next| row.section == next.section) {
        if sectioned {
            out.push_str(&format!("### {}\n\n", escape(&section[0].section.name)));
        }
        out.push_str(&traceability_table(section, specification.verification, &anchor_of, &cross_reference, link));
        out.push('\n');
    }
    out.truncate(out.trim_end().len());
    out.push('\n');
    out
}

/// What each requirement of a section is derived from and allocated to, once one of
/// them is, what satisfies it, and what verifies it once the model has verification
/// cases. A dash under the last two is a gap, so those columns stay when empty.
fn traceability_table(
    rows: &[Row],
    verification: bool,
    anchor_of: &HashMap<NodeId, String>,
    cross_reference: &dyn Fn(NodeId) -> String,
    link: &dyn Fn(NodeId) -> Option<String>,
) -> String {
    let derivation = rows.iter().any(|row| !row.derived_from.is_empty());
    let allocation = rows.iter().any(|row| !row.allocated_to.is_empty());
    let mut columns = vec!["ID", "Requirement"];
    for (shown, column) in [
        (derivation, "Derived from"),
        (allocation, "Allocated to"),
        (true, "Satisfied by"),
        (verification, "Verified by"),
    ] {
        if shown {
            columns.push(column);
        }
    }
    let mut table = format!("| {} |\n|{}\n", columns.join(" | "), ":---|".repeat(columns.len()));
    for row in rows {
        let anchor = &anchor_of[&row.element];
        let id = row.id.as_deref().map(|id| format!("[{}](#{anchor})", escape(id))).unwrap_or_default();
        let indent = "&emsp;".repeat(row.depth);
        let name = row.name.as_deref().map(escape).unwrap_or_default();
        let name = if row.id.is_none() { format!("[{name}](#{anchor})") } else { name };
        let mut cells = vec![id, format!("{indent}{name}")];
        if derivation {
            let originals = row.derived_from.iter().map(|(original, label)| {
                let linked = cross_reference(*original);
                if linked.is_empty() { escape(label) } else { linked }
            });
            let originals = originals.collect::<Vec<_>>().join(", ");
            cells.push(if originals.is_empty() { "—".to_string() } else { originals });
        }
        if allocation {
            cells.push(linked_names(&row.allocated_to, link));
        }
        cells.push(match &row.covered_by {
            Some((above, checked)) => {
                let through = format!("through {}", cross_reference(*above));
                let checked: Vec<String> = checked.iter().map(checked_words).collect();
                if checked.is_empty() { through } else { format!("{through}: {}", checked.join("<br>")) }
            }
            None => satisfied_by(row, link),
        });
        if verification {
            cells.push(verified_by(row, link));
        }
        table.push_str(&format!("| {} |\n", cells.join(" | ")));
    }
    table
}

/// What satisfies a requirement, each linked, with what the model's numbers say of it,
/// on a line of its own once they say something: `CoffeeMachine: met, 1.9 L ≥ 1.5 L`.
fn satisfied_by(row: &Row, link: &dyn Fn(NodeId) -> Option<String>) -> String {
    let each = row.satisfied_by.iter().map(|satisfaction| {
        let name = linked_names(&[(satisfaction.by, satisfaction.name.clone())], link);
        match &satisfaction.checked {
            Some(checked) => format!("{name}: {}", checked_words(checked)),
            None => name,
        }
    });
    let each: Vec<String> = each.collect();
    let checked = row.satisfied_by.iter().any(|satisfaction| satisfaction.checked.is_some());
    if each.is_empty() { "—".to_string() } else { each.join(if checked { "<br>" } else { ", " }) }
}

/// What the numbers say in words: `met, 1.9 L ≥ 1.5 L`, or `no value for capacity`.
fn checked_words(checked: &Checked) -> String {
    escape(&match checked {
        Checked::Is(Verdict { outcome: Outcome::Met, figures }) => format!("met, {figures}"),
        Checked::Is(Verdict { outcome: Outcome::NotMet, figures }) => format!("not met, {figures}"),
        Checked::Is(Verdict { outcome: Outcome::Unknown, figures }) => figures.clone(),
        Checked::MetItself(figures) => format!("met itself, {figures}"),
        Checked::NotMetBelow(below) => format!("not met, as {} is not", below.join(" and ")),
    })
}

/// Elements by the names given, each linked to its line: `[Grinder](../physical.sysml#L92)`.
fn linked_names(elements: &[(NodeId, String)], link: &dyn Fn(NodeId) -> Option<String>) -> String {
    let names = elements.iter().map(|(element, name)| match link(*element) {
        Some(target) => format!("[{}]({target})", escape(name)),
        None => escape(name),
    });
    let names = names.collect::<Vec<_>>().join(", ");
    if names.is_empty() { "—".to_string() } else { names }
}

/// A requirement's box: a table with its ID and statement, its `text`, and its
/// rationale when it has one, under their headings. A cell holds no paragraphs, so
/// they are broken by lines.
fn requirement_box(row: &Row) -> String {
    let cell = |paragraphs: &[String]| {
        let text = paragraphs.iter().map(|paragraph| escape(paragraph)).collect::<Vec<_>>().join("<br><br>");
        if text.is_empty() { "—".to_string() } else { text }
    };
    let id = row.id.as_deref().map_or("—".to_string(), escape);
    let mut columns = vec![("ID", id), ("Statement", cell(&row.text))];
    if !row.rationale.is_empty() {
        columns.push(("Rationale", cell(&row.rationale)));
    }
    columns.push(("Status", row.status.as_deref().map_or("—".to_string(), status_words)));
    one_row_table(&columns)
}

/// A table of one row, each column under its heading.
fn one_row_table(columns: &[(&str, String)]) -> String {
    let line = |cells: Vec<&str>| format!("| {} |\n", cells.join(" | "));
    let mut table = line(columns.iter().map(|(heading, _)| *heading).collect());
    table.push_str(&format!("|{}\n", ":---|".repeat(columns.len())));
    table.push_str(&line(columns.iter().map(|(_, value)| value.as_str()).collect()));
    table.push('\n');
    table
}

/// The lower half of a requirement's box, when it has a formal part: a table with a
/// column for each of SysML's requirement compartments it fills, under the
/// compartment's name, its lines each a code span.
fn formal_box(row: &Row, link: &dyn Fn(NodeId) -> Option<String>) -> String {
    let formal = &row.formal;
    if formal.is_empty() {
        return String::new();
    }
    let lines = |lines: &[String]| lines.iter().map(|line| code(line)).collect::<Vec<_>>().join("<br>");
    let mut columns: Vec<(&str, String)> = Vec::new();
    if !formal.defined_by.is_empty() {
        let definitions = formal.defined_by.iter().map(|(name, definition)| match definition.and_then(link) {
            Some(target) => format!("[{}]({target})", escape(name)),
            None => escape(name),
        });
        columns.push(("Defined by", definitions.collect::<Vec<_>>().join(", ")));
    }
    if let Some(subject) = &formal.subject {
        columns.push(("Subject", code(subject)));
    }
    for (heading, filled) in [
        ("Attributes", &formal.attributes),
        ("Assume constraints", &formal.assumed),
        ("Require constraints", &formal.required),
    ] {
        if !filled.is_empty() {
            columns.push((heading, lines(filled)));
        }
    }
    one_row_table(&columns)
}

/// Text as a code span in a table's cell: between as many backticks as it never
/// holds in a row, and its `|` escaped, which a table would read as the cell's end.
fn code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    let padding = if text.starts_with('`') || text.ends_with('`') { " " } else { "" };
    format!("{fence}{padding}{}{padding}{fence}", text.replace('|', "\\|"))
}

/// What the console says of a table of requirements: `8 requirement(s), 7 satisfied`,
/// and `, 6 verified` once the model has a verification case.
pub fn requirements_summary(rows: &[Row], verification: bool) -> String {
    let satisfied = rows.iter().filter(|row| row.is_satisfied()).count();
    let mut summary = format!("{} requirement(s), {satisfied} satisfied", rows.len());
    if verification {
        let verified = rows.iter().filter(|row| !row.verified_by.is_empty()).count();
        summary.push_str(&format!(", {verified} verified"));
    }
    let not_met = rows.iter().filter(|row| row.is_not_met()).count();
    if not_met > 0 {
        summary.push_str(&format!(", {not_met} not met"));
    }
    summary
}

/// The statuses of ModelingMetadata's StatusKind that leave work open on a
/// requirement, as the summary lists them.
const OPEN_STATUSES: [(&str, &str); 3] =
    [("tbd", "To be determined"), ("tbr", "To be resolved"), ("tbc", "To be confirmed")];

/// A status as engineers write it: `TBD`, `TBR` and `TBC` in capitals, `Open`,
/// `Done` and `Closed` as words. Any other is shown as written.
fn status_words(status: &str) -> String {
    match status {
        "tbd" | "tbr" | "tbc" => status.to_uppercase(),
        "open" => "Open".to_string(),
        "done" => "Done".to_string(),
        "closed" => "Closed".to_string(),
        other => escape(other),
    }
}

/// A verification method as engineers name it: Inspection, Analysis, Demonstration, Test.
fn method_words(kind: &str) -> String {
    match kind {
        "inspect" => "Inspection".to_string(),
        "analyze" => "Analysis".to_string(),
        "demo" => "Demonstration".to_string(),
        "test" => "Test".to_string(),
        other => escape(other),
    }
}

/// The verification cases of a requirement, each linked, with its methods in brackets.
fn verified_by(row: &Row, link: &dyn Fn(NodeId) -> Option<String>) -> String {
    if row.verified_by.is_empty() {
        return "—".to_string();
    }
    let cases = row.verified_by.iter().map(|verification| {
        let name = escape(&verification.name);
        let mut case = match link(verification.case) {
            Some(target) => format!("[{name}]({target})"),
            None => name,
        };
        if !verification.methods.is_empty() {
            let methods: Vec<String> = verification.methods.iter().map(|kind| method_words(kind)).collect();
            case.push_str(&format!(" ({})", methods.join(", ")));
        }
        case
    });
    cases.collect::<Vec<_>>().join(", ")
}

/// How many requirements there are, how many are satisfied, and verified once the
/// model has verification cases, with those that are not, linked: `15 requirements,
/// all satisfied, 14 verified. Not verified: REQ-7.`
fn summary_sentence(count: usize, unsatisfied: &[String], unverified: Option<&Vec<String>>) -> String {
    if count == 0 {
        return "No requirements.".to_string();
    }
    let clause = |missing: usize, word: &str| {
        let done = count - missing;
        match (count, done) {
            (1, 1) => word.to_string(),
            (1, _) => format!("not {word}"),
            (_, 0) => format!("none {word}"),
            _ if done == count => format!("all {word}"),
            _ => format!("{done} {word}"),
        }
    };
    let noun = if count == 1 { "1 requirement".to_string() } else { format!("{count} requirements") };
    let mut sentence = format!("{noun}, {}", clause(unsatisfied.len(), "satisfied"));
    if let Some(unverified) = unverified {
        sentence.push_str(&format!(", {}", clause(unverified.len(), "verified")));
    }
    sentence.push('.');
    let partly = |missing: usize| missing > 0 && missing < count;
    if partly(unsatisfied.len()) {
        sentence.push_str(&format!(" Not satisfied: {}.", unsatisfied.join(", ")));
    }
    if let Some(unverified) = unverified.filter(|unverified| partly(unverified.len())) {
        sentence.push_str(&format!(" Not verified: {}.", unverified.join(", ")));
    }
    sentence
}

/// A requirement's heading, as GitHub also reads it to make its anchor: its name,
/// or its ID when it has none, since its box shows its ID.
fn plain_heading(row: &Row) -> String {
    row.name.as_deref().or(row.id.as_deref()).unwrap_or("requirement").to_string()
}

/// The anchors GitHub gives a file's headings, in order: each in lower case, with
/// spaces as hyphens and other punctuation but `-` and `_` left out, and a heading
/// like one before it numbered, `-1`, `-2`.
#[derive(Default)]
struct Anchors {
    taken: HashMap<String, usize>,
}

impl Anchors {
    fn add(&mut self, heading: &str) -> String {
        let slug: String = heading
            .to_lowercase()
            .chars()
            .filter_map(|c| match c {
                ' ' => Some('-'),
                '-' | '_' => Some(c),
                c if c.is_alphanumeric() => Some(c),
                _ => None,
            })
            .collect();
        let count = self.taken.entry(slug.clone()).or_insert(0);
        let anchor = if *count == 0 { slug.clone() } else { format!("{slug}-{count}") };
        *count += 1;
        anchor
    }
}

/// A paragraph of text as Markdown that shows it as written.
fn paragraph_text(text: &str) -> String {
    let escaped = escape(text);
    // A paragraph that starts as a heading or a list would read as one: `# of cups`, `- 5 °C`, `1. Fill`.
    if escaped.starts_with(['#', '-', '+']) {
        return format!("\\{escaped}");
    }
    let digits = escaped.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && escaped[digits..].starts_with(['.', ')']) {
        return format!("{}\\{}", &escaped[..digits], &escaped[digits..]);
    }
    escaped
}

/// Text as Markdown that shows it as written, its markup characters escaped.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '|') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}
