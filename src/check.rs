//! `ortho check`: every problem of a model, each with where it is, so CI and agents
//! get a pass or a fail instead of reading what `ortho render` says on stderr.
//!
//! The problems are those `ortho render` and `ortho lsp` report: a file that does not
//! parse, a name that does not resolve, what the model's checks warn of, a view ortho
//! does not draw and a diagram too big for landscape A4. Nothing is written.
use crate::model::views::view_heading;
use crate::parser::position;
use crate::parser::workspace::{Severity, Workspace};
use crate::pipeline::render_views;
use crate::render::theme::Theme;
use serde_json::{Value, json};

/// One problem: where it is, when it is in a file, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub severity: Severity,
    /// The file as it was named, with forward slashes, and the line and column there,
    /// both counted from 1; none for a problem of the whole model.
    pub place: Option<(String, usize, usize)>,
    pub message: String,
}

impl Problem {
    fn at(severity: Severity, path: &str, text: &str, offset: usize, message: String) -> Problem {
        let (line, column) = position(text, offset.min(text.len()));
        Problem { severity, place: Some((path.to_string(), line, column)), message }
    }

    /// `Warning: file line n: message`, as `ortho render` warns, or `Error: …`.
    pub fn line(&self) -> String {
        let severity = match self.severity {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
        };
        match &self.place {
            Some((file, line, _)) => format!("{severity}: {file} line {line}: {}", self.message),
            None => format!("{severity}: {}", self.message),
        }
    }

    /// A GitHub Actions workflow command, which shows the problem on the line of the
    /// pull request it is about: `::warning file=…,line=…,col=…::message`.
    pub fn github(&self) -> String {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let place = match &self.place {
            Some((file, line, column)) => format!(" file={},line={line},col={column},", property(file)),
            None => " ".to_string(),
        };
        format!("::{severity}{place}title=ortho::{}", data(&self.message))
    }

    pub fn json(&self) -> Value {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let (file, line, column) = match &self.place {
            Some((file, line, column)) => (json!(file), json!(line), json!(column)),
            None => (Value::Null, Value::Null, Value::Null),
        };
        json!({ "severity": severity, "file": file, "line": line, "column": column, "message": self.message })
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

/// What checking a model found.
#[derive(Debug, Default)]
pub struct Checked {
    pub problems: Vec<Problem>,
    /// How many model files were read.
    pub files: usize,
}

impl Checked {
    pub fn count(&self, severity: Severity) -> usize {
        self.problems.iter().filter(|problem| problem.severity == severity).count()
    }

    pub fn passed(&self) -> bool {
        self.problems.is_empty()
    }

    /// `2 warnings in 3 files.` or `No problems in 3 files.`
    pub fn summary(&self) -> String {
        let plural = |n: usize, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
        let files = plural(self.files, "file");
        let (errors, warnings) = (self.count(Severity::Error), self.count(Severity::Warning));
        match (errors, warnings) {
            (0, 0) => format!("No problems in {files}."),
            (0, _) => format!("{} in {files}.", plural(warnings, "warning")),
            (_, 0) => format!("{} in {files}.", plural(errors, "error")),
            _ => format!("{} and {} in {files}.", plural(errors, "error"), plural(warnings, "warning")),
        }
    }

    pub fn json(&self) -> Value {
        json!({
            "passed": self.passed(),
            "files": self.files,
            "errors": self.count(Severity::Error),
            "warnings": self.count(Severity::Warning),
            "problems": self.problems.iter().map(Problem::json).collect::<Vec<_>>(),
        })
    }
}

/// Checks a model given as its files' paths and texts, read as one. A model with
/// errors is not drawn, so what drawing it would warn of waits until they are fixed.
pub fn check(sources: Vec<(String, String)>) -> Checked {
    let files = sources.len();
    let texts = sources.clone();
    let workspace = match Workspace::load(sources) {
        Ok(workspace) => workspace,
        Err(failures) => {
            let problems = failures
                .into_iter()
                .map(|(index, error)| {
                    let (path, text) = &texts[index];
                    Problem::at(Severity::Error, path, text, error.offset, error.message)
                })
                .collect();
            return Checked { problems, files };
        }
    };
    let mut problems: Vec<Problem> = Vec::new();
    for document in &workspace.documents {
        for diagnostic in &document.diagnostics {
            let message = diagnostic.message.clone();
            problems.push(Problem::at(diagnostic.severity, &document.path, &document.text, diagnostic.offset, message));
        }
    }
    if problems.iter().any(|problem| problem.severity == Severity::Error) {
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
                found.push((skipped.view, message));
            }
            for rendered in rendering.rendered {
                if let Some(warning) = rendered.warning {
                    found.push((rendered.view, warning));
                }
            }
            for (view, message) in found {
                let root = ast.root_of(view);
                if let Some(document) = workspace.documents.iter().find(|document| document.root == root) {
                    let offset = ast[view].offset as usize;
                    problems.push(Problem::at(Severity::Warning, &document.path, &document.text, offset, message));
                }
            }
        }
        Err(message) => problems.push(Problem { severity: Severity::Error, place: None, message }),
    }
    Checked { problems, files }
}
