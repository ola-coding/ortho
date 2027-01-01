//! The codes `ortho check` gives problems, and the standard's rules: each one
//! listed in LANGUAGE.md, and each one the checks give listed in `CODES`.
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
fn language_md_lists_every_code_with_its_level() {
    // As Git on Windows may check it out.
    let language = std::fs::read_to_string(repository().join("LANGUAGE.md")).unwrap().replace("\r\n", "\n");
    // Its other tables start rows with code too, so only this section's.
    let section = language.split("\n## Problem codes\n").nth(1).unwrap();
    let section = section.split("\n## ").next().unwrap();
    let listed: Vec<(String, String, String)> = section
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let code = cells.get(1)?.strip_prefix('`')?.strip_suffix('`')?;
            Some((code.to_string(), cells.get(2)?.to_string(), cells.get(4)?.replace('`', "")))
        })
        .collect();
    let codes: Vec<(String, String, String)> = CODES
        .iter()
        .map(|(code, kind, rules)| (code.to_string(), level(*kind).to_string(), rules.join(", ")))
        .collect();
    assert_eq!(listed, codes);
}

#[test]
fn every_code_the_checks_give_is_listed() {
    // The codes written in the checks' sources, found as quoted words of letters and
    // hyphens that look like a code.
    let listed: Vec<&str> =
        CODES.iter().flat_map(|(code, _, rules)| std::iter::once(*code).chain(rules.iter().copied())).collect();
    for file in ["src/parser/validator.rs", "src/check.rs"] {
        let source = std::fs::read_to_string(repository().join(file)).unwrap();
        for line in source.lines().filter(|line| !line.trim_start().starts_with("//")) {
            for (index, quoted) in line.split('"').enumerate() {
                let is_code = index % 2 == 1
                    && !quoted.is_empty()
                    && quoted.chars().all(|c| c.is_ascii_alphabetic() || c == '-')
                    && (quoted.contains('-') || quoted.starts_with("validate") || quoted == "originalNotDerived");
                if is_code {
                    assert!(listed.contains(&quoted), "{file}: '{quoted}' is not a code or rule in CODES");
                }
            }
        }
    }
}

#[test]
fn a_rule_of_the_standard_is_named_as_the_standard_names_it() {
    let model = "package P {\n    action def Brew;\n    part def Machine;\n    part m : Brew;\n}\n";
    let checked = check(vec![("model.sysml".to_string(), model.to_string())]);
    let found: Vec<(&str, Option<&str>)> = checked.problems.iter().map(|p| (p.code, p.rule)).collect();
    assert_eq!(found, [("part-type", Some("validatePartUsagePartDefinition"))]);
    let json = checked.json();
    assert_eq!(json["problems"][0]["rule"], "validatePartUsagePartDefinition");

    // ortho's own rules have no rule of the standard, and no "rule" in the JSON.
    let model = "package P {\n    private import StandardViewDefinitions::*;\n    requirement def R;\n    requirement r : R;\n    view t : GridView { expose r; }\n}\n";
    let checked = check(vec![("model.sysml".to_string(), model.to_string())]);
    let problem = &checked.problems[0];
    assert_eq!((problem.code, problem.rule), ("requirement-without-id", None));
    assert!(checked.json()["problems"][0].get("rule").is_none());
}
