//! `ortho render`: every view a model declares, one SVG each, or Markdown for a table
//! of requirements, once or on every save; `ortho check`, a pass or a fail for CI and
//! agents; `ortho site`, the model as a website; `ortho lsp`, the same checks for an
//! editor; `ortho init`, what a project starts with; and `ortho import`, requirements
//! from DOORS, Polarion or another tool.
use clap::{Parser, Subcommand, ValueEnum};
use ortho::model::views::view_heading;
use ortho::parser::workspace::parse_sysml_files;
use ortho::pipeline::render_views;
use ortho::render::theme::{THEME_NAMES, Theme};
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

#[derive(Parser)]
#[command(name = "ortho", version, about = "Render diagrams from SysML v2 model files")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Render every view the model declares, one SVG each, or Markdown for a table of requirements
    Render {
        /// One or more .sysml files or folders, read as one model
        #[arg(required = true, value_name = "MODELS")]
        models: Vec<String>,
        /// The folder to write the files to, each named after its view
        #[arg(short, long, value_name = "FOLDER")]
        out: String,
        /// Paint the diagrams with a theme
        #[arg(long, value_name = "NAME", default_value = "light", value_parser = THEME_NAMES)]
        theme: String,
        /// Keep running, and render again whenever a model file changes
        #[arg(short, long)]
        watch: bool,
    },
    /// Check a model and say every problem it has, exiting 1 on any error or warning
    /// and 2 if it cannot be read; a note on the drawing passes. Nothing is written
    Check {
        /// One or more .sysml files or folders, read as one model
        #[arg(required = true, value_name = "MODELS")]
        models: Vec<String>,
        /// How to say the problems: a line each, JSON for agents, or GitHub Actions
        /// annotations on the lines of a pull request
        #[arg(long, value_name = "FORMAT", default_value = "text")]
        format: Format,
    },
    /// Write the model as a website: one page, index.html, of every view, its levels
    /// and the requirements, each box opening the line that declares it
    Site {
        /// One or more .sysml files or folders, read as one model
        #[arg(required = true, value_name = "MODELS")]
        models: Vec<String>,
        /// The folder to write index.html to
        #[arg(short, long, value_name = "FOLDER")]
        out: String,
        /// Where the model's files are, as the folder ortho runs in, for a box to open
        /// its line at <URL>/<file>#L<line>: on GitHub,
        /// <server>/<owner>/<repository>/blob/<commit>
        #[arg(long, value_name = "URL")]
        source: Option<String>,
        /// Paint the diagrams with a theme
        #[arg(long, value_name = "NAME", default_value = "light", value_parser = THEME_NAMES)]
        theme: String,
    },
    /// Write AI instructions for Claude Code, GitHub Copilot and other agents into a
    /// folder, so an agent there knows the SysML v2 ortho reads and checks its work
    /// with ortho
    Init {
        /// The folder to write into
        #[arg(value_name = "FOLDER", default_value = ".")]
        folder: String,
        /// Also copy an example model into a folder of its own there
        #[arg(long, value_name = "NAME", value_parser = ortho::init::example_names())]
        example: Option<String>,
        /// Replace AI instructions that differ from the ones ortho writes
        #[arg(long)]
        force: bool,
    },
    /// Import requirements into SysML v2, from DOORS, Polarion or another tool, exported as
    /// ReqIF, or from an Excel sheet or a CSV file: requirements.sysml, and
    /// verification.sysml for how each is verified. Says what SysML v2 has no place for
    /// and is left out. Nothing is written over
    Import {
        /// A .reqif or .reqifz a tool exported, or an .xlsx or .csv whose header row names
        /// the requirement text, such as Requirement
        #[arg(value_name = "FILE")]
        file: String,
        /// The folder to write the model to
        #[arg(short, long, value_name = "FOLDER")]
        out: String,
    },
    /// Serve editors as a language server over stdin and stdout: the problems of each
    /// model folder as it is typed, go to definition, hover, references, rename, an
    /// outline, completion, and a live preview of the diagrams in the browser
    Lsp {
        /// Accepted and ignored: editors pass it to say the server talks over stdio
        #[arg(long, hide = true)]
        stdio: bool,
    },
}

/// How `ortho check` says what it found.
#[derive(Clone, Copy, ValueEnum)]
enum Format {
    /// `Warning: file line n: message`, `Error: …` or `Note: …`, then how many
    Text,
    /// One JSON object: passed, files, errors, warnings, notes and the problems
    Json,
    /// `::warning file=…,line=…::message`, which GitHub Actions shows on the line;
    /// a note as `::notice`
    Github,
}

fn main() -> ExitCode {
    let (models, out, theme, watching) = match Cli::parse().command {
        Command::Render { models, out, theme, watch } => (models, out, theme, watch),
        Command::Check { models, format } => return check(&models, format),
        Command::Site { models, out, source, theme } => {
            let theme = Theme::named(&theme).expect("clap admits only the themes there are");
            return match site(&models, &out, source.as_deref(), theme) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    eprintln!("{message}");
                    ExitCode::FAILURE
                }
            };
        }
        Command::Init { folder, example, force } => {
            return match ortho::init::init(Path::new(&folder), example.as_deref(), force) {
                Ok(done) => {
                    for line in done {
                        println!("{line}");
                    }
                    ExitCode::SUCCESS
                }
                Err(message) => {
                    eprintln!("{message}");
                    ExitCode::FAILURE
                }
            };
        }
        Command::Import { file, out } => {
            return match ortho::import::import(Path::new(&file), Path::new(&out)) {
                Ok(imported) => {
                    for line in imported.wrote {
                        println!("{line}");
                    }
                    for (heading, lines) in
                        [("Left out:", imported.left_out), ("Written differently:", imported.changed)]
                    {
                        if !lines.is_empty() {
                            println!("{heading}");
                            for line in lines {
                                println!("  {line}");
                            }
                        }
                    }
                    println!("Run ortho check {out} to see what the model still needs.");
                    ExitCode::SUCCESS
                }
                Err(message) => {
                    eprintln!("{message}");
                    ExitCode::FAILURE
                }
            };
        }
        Command::Lsp { .. } => {
            let stdin = std::io::BufReader::new(std::io::stdin());
            return match ortho::lsp::serve(stdin, std::io::stdout()) {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::FAILURE,
                Err(error) => {
                    eprintln!("ortho lsp: {error}");
                    ExitCode::FAILURE
                }
            };
        }
    };
    let theme = Theme::named(&theme).expect("clap admits only the themes there are");
    if watching {
        watch(&models, &out, theme);
    }
    match render(&models, &out, theme) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// A file, or the .sysml files in a folder, by name.
fn expand_input(path: &str) -> Result<Vec<String>, String> {
    if !Path::new(path).is_dir() {
        return Ok(vec![path.to_string()]);
    }
    let entries = std::fs::read_dir(path).map_err(|error| format!("{path}: {error}"))?;
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".sysml"))
        .collect();
    names.sort();
    Ok(names.into_iter().map(|name| Path::new(path).join(name).to_string_lossy().into_owned()).collect())
}

/// The .sysml files the inputs name, each once, with forward slashes.
fn model_files(models: &[String]) -> Result<Vec<String>, String> {
    let mut files: Vec<String> = Vec::new();
    for model in models {
        for file in expand_input(model)? {
            let file = file.replace('\\', "/");
            if !files.contains(&file) {
                files.push(file);
            }
        }
    }
    if files.is_empty() {
        return Err("No .sysml files found in the given inputs.".to_string());
    }
    Ok(files)
}

fn render(models: &[String], out: &str, theme: &Theme) -> Result<(), String> {
    let files = model_files(models)?;

    // A model that does not load is reported, not a crash.
    let parsed = parse_sysml_files(&files)?;
    for warning in &parsed.warnings {
        eprintln!("Warning: {warning}");
    }
    let workspace = &parsed.workspace;
    let rendering = render_views(workspace, theme, out)?;
    for skipped in &rendering.skipped {
        eprintln!("Skipped '{}': {}", view_heading(&workspace.ast, skipped.view), skipped.reason);
    }
    if rendering.rendered.is_empty() {
        return Err(if rendering.skipped.is_empty() {
            "The model declares no view. ortho draws the views a model declares, such as \
             view 'Functions' : GeneralView { expose Functions; }."
        } else {
            "The model declares no view ortho can draw."
        }
        .to_string());
    }
    std::fs::create_dir_all(out).map_err(|error| format!("{out}: {error}"))?;
    for rendered in &rendering.rendered {
        let path = Path::new(out).join(&rendered.file);
        std::fs::write(&path, &rendered.result.content).map_err(|error| format!("{}: {error}", path.display()))?;
        println!("Wrote {} ({})", path.display(), rendered.result.summary);
        if let Some(warning) = &rendered.warning {
            eprintln!("Warning: {warning}");
        }
    }
    Ok(())
}

/// Writes the model as one page, `index.html` in `out`, named after the model's folder.
fn site(models: &[String], out: &str, source: Option<&str>, theme: &Theme) -> Result<(), String> {
    let files = model_files(models)?;
    let parsed = parse_sysml_files(&files)?;
    for warning in &parsed.warnings {
        eprintln!("Warning: {warning}");
    }
    let workspace = &parsed.workspace;
    let site = ortho::site::site(workspace, theme, &model_name(&models[0]), source)?;
    for skipped in &site.rendering.skipped {
        eprintln!("Skipped '{}': {}", view_heading(&workspace.ast, skipped.view), skipped.reason);
    }
    if site.views == 0 {
        return Err(if site.rendering.skipped.is_empty() {
            "The model declares no view. ortho draws the views a model declares, such as \
             view 'Functions' : GeneralView { expose Functions; }."
        } else {
            "The model declares no view ortho can draw."
        }
        .to_string());
    }
    for warning in site.rendering.rendered.iter().filter_map(|rendered| rendered.warning.as_ref()) {
        eprintln!("Warning: {warning}");
    }
    std::fs::create_dir_all(out).map_err(|error| format!("{out}: {error}"))?;
    let path = Path::new(out).join("index.html");
    std::fs::write(&path, &site.html).map_err(|error| format!("{}: {error}", path.display()))?;
    let plural = if site.views == 1 { "" } else { "s" };
    println!("Wrote {} ({} view{plural})", path.display(), site.views);
    Ok(())
}

/// A model's name: its folder's, or the folder of its file.
fn model_name(model: &str) -> String {
    let path = std::path::absolute(model).unwrap_or_else(|_| Path::new(model).to_path_buf());
    let folder = if path.is_dir() { path.as_path() } else { path.parent().unwrap_or(&path) };
    folder.file_name().map_or_else(|| "Model".to_string(), |name| name.to_string_lossy().into_owned())
}

/// Checks a model and says what it found: exit 0 if nothing but notes, 1 on any
/// error or warning, and 2 if the model's files cannot be read, so CI can tell a
/// model with problems from a step set up wrong.
fn check(models: &[String], format: Format) -> ExitCode {
    let read = || -> Result<Vec<(String, String)>, String> {
        let mut sources = Vec::new();
        for file in model_files(models)? {
            let bytes = std::fs::read(&file).map_err(|error| format!("{file}: {error}"))?;
            sources.push((file, String::from_utf8_lossy(&bytes).into_owned()));
        }
        Ok(sources)
    };
    let sources = match read() {
        Ok(sources) => sources,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let checked = ortho::check::check(sources);
    match format {
        Format::Text => {
            for problem in &checked.problems {
                println!("{}", problem.line());
            }
            println!("{}", checked.summary());
        }
        Format::Json => println!("{}", checked.json()),
        Format::Github => {
            for problem in &checked.problems {
                println!("{}", problem.github());
            }
            println!("{}", checked.summary());
        }
    }
    if checked.passed() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// How often `--watch` looks at the model files.
const POLL: Duration = Duration::from_millis(250);

/// What a model file looked like when last seen: when it was changed and how long it
/// was, or nothing while it cannot be read, as during an editor's save.
type Seen = Vec<(String, Option<(SystemTime, u64)>)>;

/// The model files the inputs name now, so a file added to a folder is seen too.
fn look(models: &[String]) -> Seen {
    let files = model_files(models).unwrap_or_default();
    files
        .into_iter()
        .map(|file| {
            let state = std::fs::metadata(&file).ok().and_then(|meta| Some((meta.modified().ok()?, meta.len())));
            (file, state)
        })
        .collect()
}

/// Renders, then renders again on every change to the model files, until stopped
/// with Ctrl+C. Files are looked at rather than subscribed to, which works the same
/// on every system and network drive, with no dependency. A model that does not load
/// is reported and waited on, not the end: the next save may fix it.
fn watch(models: &[String], out: &str, theme: &Theme) -> ! {
    let mut seen = look(models);
    loop {
        if let Err(message) = render(models, out, theme) {
            eprintln!("{message}");
        }
        println!("Watching {} file(s) for changes. Press Ctrl+C to stop.", seen.len());
        // Waits for a change, then for the files to settle, since an editor may save
        // in more than one write.
        loop {
            std::thread::sleep(POLL);
            let now = look(models);
            if now != seen {
                seen = now;
                break;
            }
        }
        loop {
            std::thread::sleep(POLL);
            let now = look(models);
            if now == seen {
                break;
            }
            seen = now;
        }
        println!();
    }
}
