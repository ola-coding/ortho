//! `ortho check`: every problem of a model, each with where it is, so CI and agents
//! get a pass or a fail instead of reading what `ortho render` says on stderr.
//!
//! The problems are those `ortho render` and `ortho lsp` report: a file that does not
//! parse, a name that does not resolve, what the model's checks warn of, a view ortho
//! does not draw and a diagram too big for landscape A4. Nothing is written.
//!
//! Errors and warnings fail a check: an error is what SysML v2 forbids, and a warning
//! a model that is valid but not consistent or finished. What drawing notes, a view
//! too big for its page or of a kind ortho does not draw, is said but passes, since
//! the model is not wrong (decided with Ola on 2026-12-20).
use crate::model::views::view_heading;
use crate::parser::position;
use crate::parser::workspace::{Severity, Workspace};

/// How much a problem weighs: errors and warnings fail a check, notes do not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Note,
}

impl Level {
    fn of(severity: Severity) -> Level {
        match severity {
            Severity::Error => Level::Error,
            Severity::Warning => Level::Warning,
        }
    }

    /// As JSON and GitHub Actions name it.
    fn name(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Note => "note",
        }
    }
}
use crate::pipeline::render_views;
use crate::render::theme::Theme;
use serde_json::{Value, json};

/// One problem: where it is, when it is in a file, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub level: Level,
    /// The rule broken, a name that stays the same from release to release; see
    /// the table in LANGUAGE.md.
    pub code: &'static str,
    /// The standard's own name for the rule, when the rule is the standard's, such
    /// as `validatePartUsagePartDefinition`.
    pub rule: Option<&'static str>,
    /// The file as it was named, with forward slashes, and the line and column there,
    /// both counted from 1; none for a problem of the whole model.
    pub place: Option<(String, usize, usize)>,
    pub message: String,
}

impl Problem {
    fn at(level: Level, code: &'static str, path: &str, text: &str, offset: usize, message: String) -> Problem {
        let (line, column) = position(text, offset.min(text.len()));
        Problem { level, code, rule: None, place: Some((path.to_string(), line, column)), message }
    }

    /// `Warning: file line n: message [code]`, as `ortho render` warns with the code
    /// added, or `Error: …` or `Note: …`.
    pub fn line(&self) -> String {
        let severity = match self.level {
            Level::Error => "Error",
            Level::Warning => "Warning",
            Level::Note => "Note",
        };
        match &self.place {
            Some((file, line, _)) => format!("{severity}: {file} line {line}: {} [{}]", self.message, self.code),
            None => format!("{severity}: {} [{}]", self.message, self.code),
        }
    }

    /// A GitHub Actions workflow command, which shows the problem on the line of the
    /// pull request it is about: `::warning file=…,line=…,col=…,title=ortho code::message`,
    /// a note as `::notice`.
    pub fn github(&self) -> String {
        let severity = match self.level {
            Level::Note => "notice",
            level => level.name(),
        };
        let place = match &self.place {
            Some((file, line, column)) => format!(" file={},line={line},col={column},", property(file)),
            None => " ".to_string(),
        };
        format!("::{severity}{place}title=ortho {}::{}", property(self.code), data(&self.message))
    }

    pub fn json(&self) -> Value {
        let severity = self.level.name();
        let (file, line, column) = match &self.place {
            Some((file, line, column)) => (json!(file), json!(line), json!(column)),
            None => (Value::Null, Value::Null, Value::Null),
        };
        let mut json = json!({ "severity": severity, "code": self.code, "file": file, "line": line, "column": column, "message": self.message });
        // Only for a rule of the standard.
        if let Some(rule) = self.rule {
            json["rule"] = json!(rule);
        }
        json
    }
}

/// A workflow command's message, its line breaks and percent signs escaped.
fn data(text: &str) -> String {
    text.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A")
}

/// A workflow command's property, its colons and commas escaped too.
fn property(text: &str) -> String {
    data(text).replace(':', "%3A").replace(',', "%2C")
}

/// Every code a problem may have, with its level and, for a rule of the standard,
/// the standard's names for it, as LANGUAGE.md lists them. A code stays once
/// released: a rule that changes gets a new one.
pub const CODES: &[(&str, Level, &[&str])] = &[
    // What SysML v2 forbids. Where the standard names the rule, as a constraint of
    // the language that OMG's pilot implementation reports, or of its library,
    // that name is the problem's rule.
    ("syntax", Level::Error, &[]),
    ("unresolved-name", Level::Error, &[]),
    ("feature-through-owner", Level::Error, &[]),
    ("part-type", Level::Error, &["validatePartUsagePartDefinition"]),
    ("perform-target", Level::Error, &["validatePerformActionUsageReference"]),
    ("satisfy-target", Level::Error, &["validateSatisfyRequirementUsageReference"]),
    ("verify-target", Level::Error, &[]),
    (
        "subject-first",
        Level::Error,
        &["validateCaseDefinitionSubjectParameterPosition", "validateCaseUsageSubjectParameterPosition"],
    ),
    ("derivation-end-not-requirement", Level::Error, &[]),
    ("derivation-one-original", Level::Error, &[]),
    ("derivation-none-derived", Level::Error, &[]),
    ("derivation-original-derived", Level::Error, &["originalNotDerived"]),
    // What keeps ortho from writing the views.
    ("view-file-taken", Level::Error, &[]),
    // Valid SysML v2, but not portable, consistent or finished.
    ("library-package-name", Level::Warning, &[]),
    ("duplicate-requirement-id", Level::Warning, &[]),
    ("requirement-without-id", Level::Warning, &[]),
    ("unrefined-use-case", Level::Warning, &[]),
    ("unrefined-function-tree", Level::Warning, &[]),
    ("unperformed-function", Level::Warning, &[]),
    ("unhosted-software", Level::Warning, &[]),
    ("allocated-module-not-drawn", Level::Warning, &[]),
    ("allocated-part-not-drawn", Level::Warning, &[]),
    ("unsatisfied-requirement", Level::Warning, &[]),
    ("unverified-requirement", Level::Warning, &[]),
    ("satisfier-not-subject", Level::Warning, &[]),
    ("wrong-unit", Level::Warning, &[]),
    ("requirement-not-met", Level::Warning, &[]),
    // About the drawing only.
    ("view-too-big", Level::Note, &[]),
    ("view-kind-not-drawn", Level::Note, &[]),
];

/// The version of the shape of `--format json`.
pub const JSON_FORMAT: u32 = 1;

/// What checking a model found.
#[derive(Debug, Default)]
pub struct Checked {
    pub problems: Vec<Problem>,
    /// How many model files were read.
    pub files: usize,
}

impl Checked {
    pub fn count(&self, level: Level) -> usize {
        self.problems.iter().filter(|problem| problem.level == level).count()
    }

    /// No error and no warning; notes pass.
    pub fn passed(&self) -> bool {
        self.problems.iter().all(|problem| problem.level == Level::Note)
    }

    /// `2 warnings in 3 files.`, `1 error, 2 warnings and 1 note in 3 files.` or
    /// `No problems in 3 files.`
    pub fn summary(&self) -> String {
        let plural = |n: usize, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
        let files = plural(self.files, "file");
        let counts: Vec<String> = [(Level::Error, "error"), (Level::Warning, "warning"), (Level::Note, "note")]
            .into_iter()
            .filter(|(level, _)| self.count(*level) > 0)
            .map(|(level, name)| plural(self.count(level), name))
            .collect();
        match counts.as_slice() {
            [] => format!("No problems in {files}."),
            [one] => format!("{one} in {files}."),
            [first @ .., last] => format!("{} and {last} in {files}.", first.join(", ")),
        }
    }

    /// What `--format json` writes. `format` is the version of this shape: it goes up
    /// only when a field changes or goes, not when one is added.
    pub fn json(&self) -> Value {
        json!({
            "format": JSON_FORMAT,
            "ortho": env!("CARGO_PKG_VERSION"),
            "passed": self.passed(),
            "files": self.files,
            "errors": self.count(Level::Error),
            "warnings": self.count(Level::Warning),
            "notes": self.count(Level::Note),
            "problems": self.problems.iter().map(Problem::json).collect::<Vec<_>>(),
        })
    }
}

/// Checks a model given as its files' paths and texts, read as one. A model with
/// errors is not drawn, so what drawing it would warn of waits until they are fixed.
pub fn check(sources: Vec<(String, String)>) -> Checked {
    let checked = gather(sources);
    for problem in &checked.problems {
        let listed = CODES.iter().find(|(code, _, _)| *code == problem.code);
        debug_assert!(
            listed.is_some_and(|(_, level, rules)| *level == problem.level
                && problem.rule.is_none_or(|rule| rules.contains(&rule))
                && (problem.rule.is_some() || rules.is_empty())),
            "{} is not in CODES as a {:?} with the rule {:?}",
            problem.code,
            problem.level,
            problem.rule
        );
    }
    checked
}

fn gather(sources: Vec<(String, String)>) -> Checked {
    let files = sources.len();
    let texts = sources.clone();
    let workspace = match Workspace::load(sources) {
        Ok(workspace) => workspace,
        Err(failures) => {
            let problems = failures
                .into_iter()
                .map(|(index, error)| {
                    let (path, text) = &texts[index];
                    Problem::at(Level::Error, "syntax", path, text, error.offset, error.message)
                })
                .collect();
            return Checked { problems, files };
        }
    };
    let mut problems: Vec<Problem> = Vec::new();
    for document in &workspace.documents {
        for diagnostic in &document.diagnostics {
            let message = diagnostic.message.clone();
            let level = Level::of(diagnostic.severity);
            let (path, text, offset) = (&document.path, &document.text, diagnostic.offset);
            let problem = Problem::at(level, diagnostic.code, path, text, offset, message);
            problems.push(Problem { rule: diagnostic.rule, ..problem });
        }
    }
    if problems.iter().any(|problem| problem.level == Level::Error) {
        return Checked { problems, files };
    }
    let ast = &workspace.ast;
    // Drawn as `ortho render` draws, to learn what it warns of; nothing is written, and
    // the folder only says where a table of requirements would link to the model from.
    match render_views(&workspace, Theme::named("light").expect("the light theme"), ".") {
        Ok(rendering) => {
            let mut found = Vec::new();
            for skipped in rendering.skipped {
                let message = format!("ortho does not draw '{}': {}", view_heading(ast, skipped.view), skipped.reason);
                found.push((skipped.view, "view-kind-not-drawn", message));
            }
            for rendered in rendering.rendered {
                if let Some(warning) = rendered.warning {
                    found.push((rendered.view, "view-too-big", warning));
                }
            }
            for (view, code, message) in found {
                let root = ast.root_of(view);
                if let Some(document) = workspace.documents.iter().find(|document| document.root == root) {
                    let offset = ast[view].offset as usize;
                    problems.push(Problem::at(Level::Note, code, &document.path, &document.text, offset, message));
                }
            }
        }
        // Two views that would be written to one file.
        Err(message) => {
            problems.push(Problem { level: Level::Error, code: "view-file-taken", rule: None, place: None, message })
        }
    }
    Checked { problems, files }
}
