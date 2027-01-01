//! `ortho render`, `ortho check`, `ortho site` and `ortho init`, run as a user runs them.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;
use common::repository;

/// Runs ortho in the repository's folder, as the examples are rendered.
fn ortho(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ortho")).args(args).current_dir(repository()).output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// An empty folder of the test's own.
fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli").join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// A folder holding one model file of `text`.
fn model(name: &str, text: &str) -> PathBuf {
    let folder = scratch(name);
    std::fs::write(folder.join("model.sysml"), text).unwrap();
    folder
}

fn path(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn files_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> =
        std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn says_its_version() {
    let output = ortho(&["--version"]);
    assert!(output.status.success());
    assert_eq!(stdout(&output).trim(), format!("ortho {}", env!("CARGO_PKG_VERSION")));
}

#[test]
fn renders_the_examples_as_their_committed_diagrams() {
    // The web shop has no hardware, so no physical or deployment view. The views in
    // tests/views are written by hand, for what no example draws.
    for (folder, views) in
        [("examples/coffee-machine", 17), ("examples/survey-drone", 21), ("examples/web-shop", 11), ("tests/views", 12)]
    {
        let out = scratch(&folder.replace('/', "-"));
        let output = ortho(&["render", folder, "-o", path(&out)]);
        assert!(output.status.success(), "{}", stderr(&output));
        // Every example fits landscape A4 and is whole, so ortho warns of none; the
        // views written by hand leave out what they do not draw.
        if folder.starts_with("examples/") {
            assert_eq!(stderr(&output).lines().collect::<Vec<_>>(), Vec::<&str>::new(), "{folder}");
        }
        let committed = repository().join(folder).join("diagrams");
        let written = files_in(&out);
        assert_eq!(written, files_in(&committed));
        for file in &written {
            // As Git on Windows may check it out.
            let mut expected = std::fs::read_to_string(committed.join(file)).unwrap().replace("\r\n", "\n");
            let mut actual = std::fs::read_to_string(out.join(file)).unwrap();
            // A table of requirements links to the model from where it is written.
            if file.ends_with(".md") {
                (expected, actual) = (links_by_name(&expected), links_by_name(&actual));
            }
            assert!(actual == expected, "{folder}: {file} is not as committed");
        }
        // One line for each file, saying what it holds.
        let said: Vec<String> = stdout(&output).lines().map(String::from).collect();
        assert_eq!(said.len(), views, "{folder}");
        let messages = out.join("messages.svg");
        let written = |file: &Path| said.iter().any(|line| line.starts_with(&format!("Wrote {} (", file.display())));
        if let Some(example) = folder.strip_prefix("examples/") {
            assert!(written(&out.join(format!("logical-view-{example}.svg"))), "{said:?}");
        } else {
            assert!(written(&messages), "{said:?}");
        }
        assert!(said.iter().any(|line| line.ends_with("message(s))")), "{said:?}");
    }
}

/// Markdown with each link into the model reduced to the file's name, which is the
/// same wherever it is written from: `](../requirements.sysml#L5)` to
/// `](requirements.sysml#L5)`.
fn links_by_name(markdown: &str) -> String {
    let mut out = String::new();
    let mut rest = markdown;
    while let Some(at) = rest.find("](") {
        let (before, after) = rest.split_at(at + 2);
        out.push_str(before);
        let end = after.find(')').unwrap_or(after.len());
        out.push_str(after[..end].rsplit('/').next().unwrap_or_default());
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

#[test]
fn reads_a_file_named_twice_or_inside_a_folder_named_too_once() {
    let out = scratch("twice");
    let output = ortho(&[
        "render",
        "examples/coffee-machine",
        "examples/coffee-machine/use-case.sysml",
        "examples/coffee-machine/use-case.sysml",
        "-o",
        path(&out),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(files_in(&out).len(), 17);
}

#[test]
fn paints_a_theme_by_name() {
    let out = scratch("dark");
    let output =
        ortho(&["render", "examples/coffee-machine/use-case.sysml", "--theme", "dark-glass", "-o", path(&out)]);
    assert!(output.status.success(), "{}", stderr(&output));
    let svg = std::fs::read_to_string(out.join("use-case-view-coffee-machine.svg")).unwrap();
    assert!(svg.contains(r#"id="gloss""#));

    let output = ortho(&["render", "examples/coffee-machine", "--theme", "sepia", "-o", path(&out)]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("light, dark-glass"), "{}", stderr(&output));
}

#[test]
fn needs_a_model_and_a_folder_to_write_to() {
    assert!(!ortho(&["render", "-o", "out"]).status.success());
    let output = ortho(&["render", "examples/coffee-machine"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("--out"), "{}", stderr(&output));
}

#[test]
fn says_when_a_folder_holds_no_model() {
    let empty = scratch("empty");
    let output = ortho(&["render", path(&empty), "-o", path(&scratch("empty-out"))]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr(&output), "No .sysml files found in the given inputs.\n");
}

#[test]
fn says_which_file_cannot_be_read() {
    let output = ortho(&["render", "examples/no-such-model.sysml", "-o", path(&scratch("unread"))]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).starts_with("examples/no-such-model.sysml: "), "{}", stderr(&output));
}

#[test]
fn reports_a_model_that_does_not_load_and_writes_nothing() {
    let folder = model("broken", "package P {\n    part def A;\n    part a : Missing;\n}\n");
    let out = folder.join("diagrams");
    let output = ortho(&["render", path(&folder), "-o", path(&out)]);
    assert_eq!(output.status.code(), Some(1));
    let file = folder.join("model.sysml").to_string_lossy().replace('\\', "/");
    assert_eq!(
        stderr(&output),
        format!("Failed to parse:\n  {file} line 3: Could not resolve reference to Definition named 'Missing'.\n")
    );
    assert!(!out.exists());
}

#[test]
fn warns_and_still_renders() {
    let folder = model(
        "warned",
        "package ScalarValues { private import StandardViewDefinitions::*;\n    action def A;\n    view v : GeneralView { expose A; }\n}\n",
    );
    let out = folder.join("diagrams");
    let output = ortho(&["render", path(&folder), "-o", path(&out)]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stderr(&output).starts_with("Warning: "), "{}", stderr(&output));
    assert_eq!(files_in(&out), ["v.svg"]);
}

#[test]
fn says_why_it_draws_nothing() {
    let none = model("no-view", "package P { action def A; }");
    let output = ortho(&["render", path(&none), "-o", path(&none.join("diagrams"))]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).starts_with("The model declares no view."), "{}", stderr(&output));

    let undrawable = model(
        "undrawable",
        "package P { private import StandardViewDefinitions::*; action def A; view flows : ActionFlowView { expose A; } }",
    );
    let output = ortho(&["render", path(&undrawable), "-o", path(&undrawable.join("diagrams"))]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "Skipped 'flows': ortho renders a GeneralView, an InterconnectionView, a SequenceView, a StateTransitionView \
         or a GridView, not 'ActionFlowView'.\nThe model declares no view ortho can draw.\n"
    );
}

#[test]
fn refuses_two_views_for_one_file() {
    let folder = model(
        "same-file",
        "package P { private import StandardViewDefinitions::*; action def A; view 'Functions' : GeneralView { expose A; } view functions : GeneralView { expose A; } }",
    );
    let output = ortho(&["render", path(&folder), "-o", path(&folder.join("diagrams"))]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stderr(&output).starts_with("'Functions' and 'functions' would both be written to functions.svg"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn check_passes_the_examples_and_writes_nothing() {
    for example in ["coffee-machine", "survey-drone", "web-shop"] {
        let output = ortho(&["check", &format!("examples/{example}")]);
        assert!(output.status.success(), "{example}: {}", stdout(&output));
        assert!(stdout(&output).starts_with("No problems in "), "{}", stdout(&output));
        assert_eq!(stderr(&output), "");
    }
}

#[test]
fn check_fails_on_a_warning_and_says_where_it_is() {
    let folder = model(
        "check-warned",
        "package ScalarValues { private import StandardViewDefinitions::*;\n    action def A;\n    view v : GeneralView { expose A; }\n    view flows : ActionFlowView { expose A; }\n}\n",
    );
    let file = folder.join("model.sysml").to_string_lossy().replace('\\', "/");
    let output = ortho(&["check", path(&folder)]);
    assert_eq!(output.status.code(), Some(1));
    let said = stdout(&output);
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 3, "{said}");
    assert!(lines[0].starts_with(&format!("Warning: {file} line 1: Package 'ScalarValues'")), "{said}");
    assert!(lines[0].ends_with(" Rename it. [library-package-name]"), "{said}");
    assert!(lines[1].starts_with(&format!("Note: {file} line 4: ortho does not draw 'flows'")), "{said}");
    assert!(lines[1].ends_with(" [view-kind-not-drawn]"), "{said}");
    assert_eq!(lines[2], "1 warning and 1 note in 1 file.");
    assert!(!folder.join("v.svg").exists() && !folder.join("diagrams").exists());
}

#[test]
fn check_passes_a_model_with_only_notes_on_its_drawing() {
    let folder = model(
        "check-noted",
        "package P { private import StandardViewDefinitions::*;\n    action def A;\n    view v : GeneralView { expose A; }\n    view flows : ActionFlowView { expose A; }\n}\n",
    );
    let file = folder.join("model.sysml").to_string_lossy().replace('\\', "/");
    let output = ortho(&["check", path(&folder)]);
    assert!(output.status.success(), "{}", stdout(&output));
    let said = stdout(&output);
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 2, "{said}");
    assert!(lines[0].starts_with(&format!("Note: {file} line 4: ortho does not draw 'flows'")), "{said}");
    assert_eq!(lines[1], "1 note in 1 file.");

    let output = ortho(&["check", path(&folder), "--format", "json"]);
    assert!(output.status.success());
    let said: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!((said["passed"].clone(), said["notes"].clone()), (serde_json::json!(true), serde_json::json!(1)));
    assert_eq!(said["problems"][0]["severity"], "note");
    assert_eq!(said["problems"][0]["code"], "view-kind-not-drawn");

    let output = ortho(&["check", path(&folder), "--format", "github"]);
    assert!(output.status.success());
    assert!(stdout(&output).starts_with("::notice file="), "{}", stdout(&output));
}

#[test]
fn check_says_the_problems_as_json() {
    let folder = model("check-json", "package P {\n    part a : Missing;\n}\n");
    let file = folder.join("model.sysml").to_string_lossy().replace('\\', "/");
    let output = ortho(&["check", path(&folder), "--format", "json"]);
    assert_eq!(output.status.code(), Some(1));
    let said: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        said,
        serde_json::json!({
            "format": 1, "ortho": env!("CARGO_PKG_VERSION"),
            "passed": false, "files": 1, "errors": 1, "warnings": 0, "notes": 0,
            "problems": [{
                "severity": "error", "code": "unresolved-name", "file": file, "line": 2, "column": 14,
                "message": "Could not resolve reference to Definition named 'Missing'.",
            }],
        })
    );

    let output = ortho(&["check", "examples/coffee-machine", "--format", "json"]);
    assert!(output.status.success());
    let said: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(said["passed"], true);
    assert_eq!(said["problems"], serde_json::json!([]));
}

#[test]
fn check_annotates_the_lines_of_a_pull_request() {
    let folder = model("check-github", "package P {\n    part a : Missing;\n}\n");
    let file = folder.join("model.sysml").to_string_lossy().replace('\\', "/").replace(':', "%3A");
    let output = ortho(&["check", path(&folder), "--format", "github"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        format!(
            "::error file={file},line=2,col=14,title=ortho unresolved-name::Could not resolve reference to Definition named 'Missing'.\n\
             1 error in 1 file.\n"
        )
    );
}

#[test]
fn check_tells_a_model_it_cannot_read_from_one_with_problems() {
    let output = ortho(&["check", "examples/no-such-model.sysml"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).starts_with("examples/no-such-model.sysml: "), "{}", stderr(&output));
    let output = ortho(&["check", path(&scratch("check-empty"))]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(stderr(&output), "No .sysml files found in the given inputs.\n");
}

/// The model `ortho site` wrote into its page.
fn model_in_page(page: &str) -> serde_json::Value {
    let start = r#"<script type="application/json" id="model">"#;
    let from = page.find(start).unwrap() + start.len();
    let to = from + page[from..].find("</script>").unwrap();
    serde_json::from_str(&page[from..to]).unwrap()
}

#[test]
fn site_writes_one_page_of_the_views_render_draws() {
    let out = scratch("site");
    // An address on GHE.com, at a commit, which the page takes as given.
    let source = "https://acme.ghe.com/team/coffee/blob/0123abc";
    let output = ortho(&["site", "examples/coffee-machine", "-o", path(&out), "--source", source]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stderr(&output), "");
    let index = out.join("index.html");
    assert_eq!(stdout(&output), format!("Wrote {} (17 views)\n", index.display()));
    assert_eq!(files_in(&out), ["index.html"]);
    let page = std::fs::read_to_string(&index).unwrap();
    // Nothing to fetch, so it can be served from anywhere, or opened from disk.
    assert!(!page.contains("<script src") && !page.contains("<link"), "the page fetches a file");
    assert!(page.contains("<title>coffee-machine</title>"));
    let model = model_in_page(&page);
    assert_eq!(model["folder"], "coffee-machine");
    assert_eq!(model["source"], source);
    let views = model["views"].as_array().unwrap();
    let mut names: Vec<&str> = views.iter().map(|view| view["file"].as_str().unwrap()).collect();
    names.sort();
    assert_eq!(names, files_in(&repository().join("examples/coffee-machine/diagrams")));
    // A box or a requirement opens <source>/<file>#L<line>, the file named from the
    // folder ortho ran in, so that the address leads to it.
    let mut files = std::collections::BTreeSet::new();
    for view in views {
        for after in view["svg"].as_str().unwrap().split(r#"data-file=""#).skip(1) {
            files.insert(after.split('"').next().unwrap().to_string());
        }
        for after in view["markdown"].as_str().unwrap().split("](").skip(1) {
            let link = after.split(')').next().unwrap();
            if !link.starts_with('#') {
                files.insert(link.split('#').next().unwrap().to_string());
            }
        }
    }
    assert!(files.contains("examples/coffee-machine/requirements.sysml"), "{files:?}");
    for file in &files {
        assert!(repository().join(file).is_file(), "{file} is not where the page says");
    }
}

#[test]
fn site_without_a_source_opens_no_line() {
    let folder = model(
        "site-alone",
        "package P { private import StandardViewDefinitions::*; action def A; view v : GeneralView { expose A; } }",
    );
    let out = folder.join("site");
    let output = ortho(&["site", path(&folder), "-o", path(&out)]);
    assert!(output.status.success(), "{}", stderr(&output));
    let page = std::fs::read_to_string(out.join("index.html")).unwrap();
    assert_eq!(model_in_page(&page)["source"], "");
}

#[test]
fn site_writes_nothing_for_a_model_it_cannot_draw() {
    let broken = model("site-broken", "package P {\n    part def A;\n    part a : Missing;\n}\n");
    let output = ortho(&["site", path(&broken), "-o", path(&broken.join("site"))]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).starts_with("Failed to parse:\n"), "{}", stderr(&output));
    assert!(!broken.join("site").exists());

    let none = model("site-no-view", "package P { action def A; }");
    let output = ortho(&["site", path(&none), "-o", path(&none.join("site"))]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).starts_with("The model declares no view."), "{}", stderr(&output));
    assert!(!none.join("site").exists());
}

/// ortho run with `--watch` on `folder`, writing to its `diagrams/`, stopped when dropped.
struct Watching(std::process::Child);

impl Watching {
    fn start(folder: &Path) -> Watching {
        let child = Command::new(env!("CARGO_BIN_EXE_ortho"))
            .args(["render", path(folder), "-o", path(&folder.join("diagrams")), "--watch"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        Watching(child)
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The file once it holds what `ready` looks for, waiting up to ten seconds.
fn eventually(file: &Path, ready: impl Fn(&str) -> bool) -> String {
    for _ in 0..100 {
        if let Ok(text) = std::fs::read_to_string(file)
            && ready(&text)
        {
            return text;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("{} was not written as expected", file.display());
}

const FUNCTIONS: &str = "package P { private import StandardViewDefinitions::*; action def Brew; view functions : GeneralView { expose Brew; } }";

#[test]
fn watches_and_renders_again_on_every_save() {
    let folder = model("watch", FUNCTIONS);
    let _watching = Watching::start(&folder);
    let svg = folder.join("diagrams").join("functions.svg");
    eventually(&svg, |text| text.contains("Brew"));

    std::fs::write(folder.join("model.sysml"), FUNCTIONS.replace("Brew", "Grind")).unwrap();
    eventually(&svg, |text| text.contains("Grind") && !text.contains("Brew"));

    // A file added to the folder is part of the model from then on.
    let more = "package Q { private import StandardViewDefinitions::*; action def Heat; view heating : GeneralView { expose Heat; } }";
    std::fs::write(folder.join("more.sysml"), more).unwrap();
    eventually(&folder.join("diagrams").join("heating.svg"), |text| text.contains("Heat"));
}

#[test]
fn watching_outlasts_a_model_that_does_not_load() {
    let folder = model("watch-broken", "package P { part a : Missing; }");
    let _watching = Watching::start(&folder);
    std::thread::sleep(std::time::Duration::from_millis(600));
    std::fs::write(folder.join("model.sysml"), FUNCTIONS).unwrap();
    eventually(&folder.join("diagrams").join("functions.svg"), |text| text.contains("Brew"));
}

#[test]
fn init_writes_the_ai_instructions_and_keeps_changed_ones() {
    let folder = scratch("init");
    let output = ortho(&["init", path(&folder)]);
    assert!(output.status.success(), "{}", stderr(&output));
    let skill = folder.join(".claude/skills/sysml-v2-ortho/SKILL.md");
    assert!(std::fs::read_to_string(&skill).unwrap().contains("ortho render"));
    for reference in ["LANGUAGE.md", "VIEWS.md", "MISTAKES.md"] {
        assert!(folder.join(".claude/skills/sysml-v2-ortho").join(reference).exists(), "{reference}");
    }
    assert!(folder.join(".github/instructions/sysml-v2.instructions.md").exists());
    assert!(std::fs::read_to_string(folder.join("AGENTS.md")).unwrap().starts_with("# "));
    assert_eq!(stdout(&output).lines().filter(|line| line.starts_with("Wrote ")).count(), 6);

    // Again changes nothing; once changed by hand, they are replaced only when told to.
    let again = ortho(&["init", path(&folder)]);
    assert_eq!(stdout(&again).lines().filter(|line| line.starts_with("Up to date: ")).count(), 5);
    assert!(stdout(&again).contains("Kept "), "{}", stdout(&again));
    std::fs::write(&skill, "mine").unwrap();
    let kept = ortho(&["init", path(&folder)]);
    assert!(!kept.status.success());
    assert!(stderr(&kept).contains("--force"), "{}", stderr(&kept));
    assert_eq!(std::fs::read_to_string(&skill).unwrap(), "mine");
    assert!(ortho(&["init", path(&folder), "--force"]).status.success());
    assert_ne!(std::fs::read_to_string(&skill).unwrap(), "mine");
}

#[test]
fn init_leaves_a_projects_own_agent_file_alone() {
    let folder = scratch("init-agents");
    std::fs::write(folder.join("CLAUDE.md"), "ours").unwrap();
    let output = ortho(&["init", path(&folder), "--force"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!folder.join("AGENTS.md").exists());
    assert_eq!(std::fs::read_to_string(folder.join("CLAUDE.md")).unwrap(), "ours");
    assert!(stdout(&output).contains("CLAUDE.md"), "{}", stdout(&output));
}

#[test]
fn init_copies_an_example_that_renders_into_a_free_folder() {
    let folder = scratch("init-example");
    std::fs::create_dir(folder.join("coffee-machine")).unwrap();
    let output = ortho(&["init", path(&folder), "--example", "coffee-machine"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let copied = folder.join("coffee-machine-2");
    let source = repository().join("examples/coffee-machine");
    let models: Vec<String> = files_in(&source).into_iter().filter(|name| name.ends_with(".sysml")).collect();
    assert_eq!(files_in(&copied), models);
    for name in &models {
        assert_eq!(std::fs::read(copied.join(name)).unwrap(), std::fs::read(source.join(name)).unwrap(), "{name}");
    }
    let rendered = ortho(&["render", path(&copied), "-o", path(&folder.join("out"))]);
    assert!(rendered.status.success(), "{}", stderr(&rendered));
    assert!(!ortho(&["init", path(&folder), "--example", "teapot"]).status.success());
}
