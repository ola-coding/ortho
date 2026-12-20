//! The codes `ortho check` gives problems: each one listed in README.md, and each
//! one the checks give listed in `CODES`.
use ortho::check::{CODES, Level, check};

mod common;
use common::repository;

fn level(level: Level) -> &'static str {
    match level {
        Level::Error => "error",
        Level::Warning => "warning",
        Level::Note => "note",
    }
}

#[test]
fn the_readme_lists_every_code_with_its_level() {
    let readme = std::fs::read_to_string(repository().join("README.md")).unwrap();
    let listed: Vec<(String, String)> = readme
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let code = cells.get(1)?.strip_prefix('`')?.strip_suffix('`')?;
            Some((code.to_string(), cells.get(2)?.to_string()))
        })
        .collect();
    let codes: Vec<(String, String)> =
        CODES.iter().map(|(code, kind)| (code.to_string(), level(*kind).to_string())).collect();
    assert_eq!(listed, codes);
}

#[test]
fn every_code_the_checks_give_is_listed() {
    // The codes written in the checks' sources, found as quoted words of letters and
    // hyphens that look like a code.
    let listed: Vec<&str> = CODES.iter().map(|(code, _)| *code).collect();
    for file in ["src/parser/validator.rs", "src/check.rs"] {
        let source = std::fs::read_to_string(repository().join(file)).unwrap();
        for line in source.lines().filter(|line| !line.trim_start().starts_with("//")) {
            for (index, quoted) in line.split('"').enumerate() {
                let is_code = index % 2 == 1
                    && !quoted.is_empty()
                    && quoted.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
                    && (quoted.contains('-') || quoted.starts_with("validate") || quoted == "originalNotDerived");
                if is_code {
                    assert!(listed.contains(&quoted), "{file}: '{quoted}' is not in CODES");
                }
            }
        }
    }
}

#[test]
fn a_standard_rule_has_the_standards_name() {
    let model = "package P {\n    action def Brew;\n    part def Machine;\n    part m : Brew;\n}\n";
    let checked = check(vec![("model.sysml".to_string(), model.to_string())]);
    let codes: Vec<&str> = checked.problems.iter().map(|problem| problem.code).collect();
    assert_eq!(codes, ["validatePartUsagePartDefinition"]);
}
