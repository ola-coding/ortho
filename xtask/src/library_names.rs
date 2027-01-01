//! Lists the names OMG's standard library declares, package by package, into
//! `src/model/library.rs`, so that a view may name a library element without ortho
//! loading the library. Run after `cargo xtask omg-models` has fetched the library.
//!
//! Only names are kept: a declaration is read as far as its name, and every body is
//! skipped but a package's and, for the features every part or action has from the
//! library, a definition's.
use crate::{Result, write};
use ortho::parser::KEYWORDS;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const LIBRARY: &str = ".omg-models/sysml.library";
const OUT: &str = "src/model/library.rs";

/// KerML's reserved words that SysML's do not include (KerML §8.2.2.6).
const KERML_WORDS: &[&str] = &[
    "assoc",
    "behavior",
    "bool",
    "chains",
    "class",
    "classifier",
    "composite",
    "conjugate",
    "conjugates",
    "conjugation",
    "connector",
    "const",
    "datatype",
    "differences",
    "disjoining",
    "disjoint",
    "expr",
    "feature",
    "featured",
    "featuring",
    "function",
    "interaction",
    "intersects",
    "inv",
    "inverse",
    "inverting",
    "member",
    "metaclass",
    "multiplicity",
    "namespace",
    "portion",
    "predicate",
    "redefinition",
    "specialization",
    "step",
    "struct",
    "subclassifier",
    "subset",
    "subtype",
    "type",
    "typed",
    "typing",
    "unions",
    "var",
];
const SKIPPED: &[&str] = &["doc", "comment", "rep", "language", "filter", "dependency", "expose", "render"];

/// What SysML v2 makes each kind of definition and usage specialize (§8.4), so that
/// every part has `ownedPorts` and every action `done`; what most values and views are
/// typed by; and what the library's own keywords, such as `#derivation`, add.
const BASES: &[&str] = &[
    "Actions::AcceptAction",
    "Actions::Action",
    "Actions::AssignmentAction",
    "Actions::DecisionAction",
    "Actions::ForLoopAction",
    "Actions::ForkAction",
    "Actions::IfThenElseAction",
    "Actions::JoinAction",
    "Actions::MergeAction",
    "Actions::SendAction",
    "Actions::TerminateAction",
    "Actions::WhileLoopAction",
    "Allocations::Allocation",
    "AnalysisCases::AnalysisCase",
    "Base::DataValue",
    "Calculations::Calculation",
    "Cases::Case",
    "CausationConnections::Causation",
    "Connections::BinaryConnection",
    "Constraints::ConstraintCheck",
    "DerivationConnections::Derivation",
    "Flows::Message",
    "Flows::SuccessionFlow",
    "Interfaces::BinaryInterface",
    "Items::Item",
    "Metadata::MetadataItem",
    "Occurrences::Occurrence",
    "Parts::Part",
    "Ports::Port",
    "Quantities::ScalarQuantityValue",
    "Requirements::ConcernCheck",
    "Requirements::RequirementCheck",
    "ScalarValues::Boolean",
    "ScalarValues::Positive",
    "ScalarValues::String",
    "StandardViewDefinitions::ActionFlowView",
    "StandardViewDefinitions::BrowserView",
    "StandardViewDefinitions::GeneralView",
    "StandardViewDefinitions::GeometryView",
    "StandardViewDefinitions::GridView",
    "StandardViewDefinitions::InterconnectionView",
    "StandardViewDefinitions::SequenceView",
    "StandardViewDefinitions::StateTransitionView",
    "States::StateAction",
    "States::StateTransitionAction",
    "UseCases::UseCase",
    "VerificationCases::VerificationCase",
    "Views::Rendering",
    "Views::View",
    "Views::ViewpointCheck",
];
/// The words that declare a definition, in SysML and in KerML.
const DEFINING: &[&str] = &[
    "def",
    "class",
    "struct",
    "assoc",
    "behavior",
    "function",
    "predicate",
    "datatype",
    "interaction",
    "classifier",
    "metaclass",
];
/// What a definition that names no supertype specializes still, by the word that declares it.
const IMPLIED: &[(&str, &str)] = &[
    ("attribute", "DataValue"),
    ("behavior", "Performance"),
    ("connection", "Connection"),
    ("constraint", "ConstraintCheck"),
    ("datatype", "DataValue"),
    ("view", "View"),
];
/// What relates features in a definition's body, and names none of its own.
const RELATING: &[&str] = &["bind", "binding", "connector", "inv", "subset", "redefinition", "disjoint", "import"];

/// What a body belongs to.
#[derive(Clone)]
enum Body {
    Package(String),
    Definition(String),
    Other,
}

/// A definition's public features by name, and what it specializes, as written.
#[derive(Default)]
struct Definition {
    features: BTreeSet<String>,
    supertypes: Vec<String>,
}

/// Definitions by name, each with its features and its supertypes.
type Bases = BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)>;

#[derive(Default)]
struct Package {
    names: BTreeSet<String>,
    imports: BTreeSet<String>,
}

struct Scanner {
    packages: BTreeMap<String, Package>,
    definitions: BTreeMap<String, Definition>,
    plain_name: Regex,
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) -> Result {
    let entries =
        std::fs::read_dir(dir).map_err(|error| format!("{}: {error}; run cargo xtask omg-models", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_dir() {
            files(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "sysml" || e == "kerml") {
            out.push(path);
        }
    }
    Ok(())
}

fn tokens_of(text: &str) -> Vec<String> {
    let code = Regex::new(r"//\*[\s\S]*?\*/").unwrap().replace_all(text, " ");
    // A comment ends the `doc` or `comment` element it is the body of.
    let code = Regex::new(r"/\*[\s\S]*?\*/").unwrap().replace_all(&code, " ; ");
    let code = Regex::new(r"//[^\n]*").unwrap().replace_all(&code, " ");
    let code = Regex::new(r#""(?:\\.|[^"\\])*""#).unwrap().replace_all(&code, r#" "" "#);
    Regex::new(r"'(?:\\.|[^'\\])*'|[A-Za-z_][A-Za-z0-9_]*|::\*\*|::\*|::|[^\s0-9A-Za-z_]")
        .unwrap()
        .find_iter(&code)
        .map(|m| m.as_str().to_string())
        .collect()
}

fn unquote(token: &str) -> String {
    match token.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) {
        Some(inner) => Regex::new(r"\\(.)").unwrap().replace_all(inner, "$1").into_owned(),
        None => token.to_string(),
    }
}

impl Scanner {
    fn is_name(&self, token: Option<&String>) -> bool {
        token.is_some_and(|t| {
            t.starts_with('\'')
                || (self.plain_name.is_match(t)
                    && !KEYWORDS.contains(&t.as_str())
                    && !KERML_WORDS.contains(&t.as_str()))
        })
    }

    /// Between `<` and `>` a word KerML alone reserves is a name too: SI's `<var>`.
    fn is_short_name(&self, token: Option<&String>) -> bool {
        self.is_name(token) || token.is_some_and(|t| KERML_WORDS.contains(&t.as_str()))
    }

    fn package(&mut self, name: &str) -> &mut Package {
        self.packages.entry(name.to_string()).or_default()
    }

    /// The names a declaration gives, its short name included: `<kg> kilogram`.
    fn declared(&self, words: &[String]) -> Vec<String> {
        let mut names = Vec::new();
        let mut k = 0;
        while k < words.len() {
            let word = words[k].as_str();
            if word == "#" || word == "@" {
                // A metadata keyword, `#Safety`, or annotation names nothing here.
                k += 1;
                while words.get(k + 1).is_some_and(|w| w == "::") {
                    k += 2;
                }
            } else if word == "<" && self.is_short_name(words.get(k + 1)) && words.get(k + 2).is_some_and(|w| w == ">")
            {
                names.push(unquote(&words[k + 1]));
                k += 2;
            } else if self.is_name(Some(&words[k])) {
                names.push(unquote(word));
                break;
            } else if [":", "=", "[", "(", "~", "."].contains(&word) {
                break;
            }
            k += 1;
        }
        names
    }

    /// The name a feature that gives none takes from what it redefines: `:>> num = 2`.
    fn redefined(&self, words: &[String]) -> Option<String> {
        let sign = words.windows(3).position(|three| three[0] == ":" && three[1] == ">" && three[2] == ">")?;
        let mut at = sign + 3;
        while words.get(at + 1).is_some_and(|word| word == "::") {
            at += 2;
        }
        self.is_name(words.get(at)).then(|| unquote(&words[at]))
    }

    /// What a definition specializes: the names after `:>` or `specializes`.
    fn supertypes(&self, words: &[String]) -> Vec<String> {
        let sign = words.windows(2).position(|pair| pair[0] == ":" && pair[1] == ">").map(|at| at + 2);
        let Some(mut at) = words.iter().position(|word| word == "specializes").map(|at| at + 1).or(sign) else {
            return Vec::new();
        };
        let mut supertypes = Vec::new();
        while self.is_name(words.get(at)) {
            while words.get(at + 1).is_some_and(|word| word == "::") {
                at += 2;
            }
            supertypes.push(unquote(&words[at]));
            if words.get(at + 1).is_none_or(|word| word != ",") {
                break;
            }
            at += 2;
        }
        supertypes
    }

    /// The definition `name` names in `package`: one there, or else the library's only
    /// other one of that name.
    fn definition(&self, package: &str, name: &str) -> Option<&String> {
        let own = format!("{package}::{name}");
        let elsewhere = format!("::{name}");
        let mut others = self.definitions.keys().filter(|full| full.ends_with(&elsewhere));
        self.definitions.get_key_value(&own).map(|(full, _)| full).or_else(|| others.next())
    }

    /// `BASES` and all they specialize, each with its features and supertypes.
    fn bases(&self) -> std::result::Result<Bases, String> {
        let mut found = BTreeMap::new();
        let mut next: Vec<String> = BASES.iter().map(|name| name.to_string()).collect();
        while let Some(full) = next.pop() {
            if found.contains_key(&full) {
                continue;
            }
            let definition = self.definitions.get(&full).ok_or(format!("the library has no {full}"))?;
            let package = full.rsplit_once("::").map_or("", |(package, _)| package);
            let named = definition.supertypes.iter().filter_map(|name| self.definition(package, name));
            let supertypes: BTreeSet<String> = named.cloned().collect();
            next.extend(supertypes.iter().cloned());
            found.insert(full, (definition.features.clone(), supertypes));
        }
        Ok(found)
    }

    fn scan(&mut self, tokens: &[String]) {
        // What each open brace belongs to.
        let mut stack: Vec<Body> = Vec::new();
        let mut i = 0;
        while i < tokens.len() {
            if tokens[i] == "}" {
                stack.pop();
                i += 1;
                continue;
            }
            let mut j = i;
            while j < tokens.len() && !["{", "}", ";"].contains(&tokens[j].as_str()) {
                j += 1;
            }
            let words = &tokens[i..j];
            let owner: Option<String> = match stack.last() {
                None => Some(String::new()),
                Some(Body::Package(owner)) => Some(owner.clone()),
                Some(Body::Definition(owner)) => {
                    let relates = |word: &String| RELATING.contains(&word.as_str()) || word == "private";
                    if !words.iter().any(relates) && words.first().is_some_and(|w| !SKIPPED.contains(&w.as_str())) {
                        let mut names = self.declared(words);
                        if names.is_empty() {
                            names.extend(self.redefined(words));
                        }
                        // `end theCauses [*] occurrence theCause`: the end is the second.
                        if words[0] == "end"
                            && let Some(at) = words.iter().position(|word| word == "]")
                        {
                            names.extend(self.declared(&words[at + 1..]));
                        }
                        self.definitions.entry(owner.clone()).or_default().features.extend(names);
                    }
                    None
                }
                Some(Body::Other) => None,
            };
            let mut opened = Body::Other;
            if let Some(owner) = owner
                && !words.is_empty()
                && !SKIPPED.contains(&words[0].as_str())
            {
                let has = |word: &str| words.iter().position(|w| w == word);
                if let Some(at) = has("package") {
                    // `<USCU> USCustomaryUnits`: its short name shows what its name does.
                    let mut names = self.declared(&words[at + 1..]);
                    if let Some(name) = names.pop() {
                        let path =
                            |name: &str| if owner.is_empty() { name.to_string() } else { format!("{owner}::{name}") };
                        let full = path(&name);
                        self.package(&full);
                        for short in &names {
                            self.package(&path(short)).imports.insert(full.clone());
                        }
                        if !owner.is_empty() {
                            self.package(&owner).names.extend(names.into_iter().chain([name]));
                        }
                        opened = Body::Package(full);
                    }
                } else if !owner.is_empty()
                    && let Some(at) = has("import")
                {
                    let path: Vec<&String> = words[at + 1..].iter().filter(|w| *w != "all").collect();
                    if has("public").is_some()
                        && let Some(last) = path.last()
                    {
                        if *last == "::*" || *last == "::**" {
                            let imported: Vec<String> =
                                path[..path.len() - 1].iter().filter(|w| **w != "::").map(|w| unquote(w)).collect();
                            self.package(&owner).imports.insert(imported.join("::"));
                        } else if self.is_name(Some(last)) {
                            let name = unquote(last);
                            self.package(&owner).names.insert(name);
                        }
                    }
                } else if !owner.is_empty()
                    && let Some(at) = has("alias")
                {
                    for name in self.declared(&words[at + 1..]) {
                        self.package(&owner).names.insert(name);
                    }
                } else if !owner.is_empty() {
                    let names = self.declared(words);
                    if let Some(name) = names.last()
                        && words.iter().any(|word| DEFINING.contains(&word.as_str()))
                    {
                        let full = format!("{owner}::{name}");
                        let mut supertypes = self.supertypes(words);
                        if supertypes.is_empty() {
                            let base = |word: &String| IMPLIED.iter().find(|(kind, _)| kind == word);
                            supertypes.extend(words.iter().find_map(base).map(|(_, base)| base.to_string()));
                        }
                        self.definitions.entry(full.clone()).or_default().supertypes = supertypes;
                        opened = Body::Definition(full);
                    }
                    self.package(&owner).names.extend(names);
                }
            }
            if tokens.get(j).is_some_and(|t| t == "{") {
                stack.push(opened);
            }
            i = if tokens.get(j).is_some_and(|t| t == "}") { j } else { j + 1 };
        }
    }
}

fn list(names: &BTreeSet<String>) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("{name:?}")).collect();
    format!("&[{}]", quoted.join(", "))
}

pub fn run() -> Result {
    let mut paths = Vec::new();
    files(Path::new(LIBRARY), &mut paths)?;
    paths.sort();
    let mut scanner = Scanner {
        packages: BTreeMap::new(),
        definitions: BTreeMap::new(),
        plain_name: Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*$").unwrap(),
    };
    for path in &paths {
        let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        scanner.scan(&tokens_of(&String::from_utf8_lossy(&bytes)));
    }

    // As a reader looks a package up: case aside first.
    let mut packages: Vec<(&String, &Package)> = scanner.packages.iter().collect();
    packages.sort_by_key(|(name, _)| (name.to_lowercase(), (*name).clone()));
    let entries: Vec<String> = packages
        .iter()
        .map(|(name, package)| {
            format!(
                "    LibraryPackage {{ name: {name:?}, names: {}, imports: {} }},\n",
                list(&package.names),
                list(&package.imports)
            )
        })
        .collect();
    let bases: Vec<String> = scanner
        .bases()?
        .iter()
        .map(|(name, (features, supertypes))| {
            let (features, supertypes) = (list(features), list(supertypes));
            format!("    LibraryBase {{ name: {name:?}, features: {features}, supertypes: {supertypes} }},\n")
        })
        .collect();
    write(
        OUT,
        &format!(
            "// Generated by `cargo xtask library-names` from OMG's standard library, release\n\
             // 2026-09; do not edit. Run it again to regenerate this file.\n\
             \n\
             /// A package of the standard library: its name, the names it declares, and the\n\
             /// packages it imports publicly, so that a view may name a library element, such as a\n\
             /// part typed `SpatialItems::SpatialItem`, without ortho loading the library.\n\
             pub struct LibraryPackage {{\n    pub name: &'static str,\n    pub names: &'static [&'static str],\n    \
             pub imports: &'static [&'static str],\n}}\n\
             \n\
             #[rustfmt::skip]\n\
             pub const LIBRARY: &[LibraryPackage] = &[\n{}];\n\
             \n\
             /// A definition every element of its kind specializes (§8.4), as each part does\n\
             /// `Parts::Part`, one that types most values or views, or what one of those\n\
             /// specializes: its name, the features it gives them, and its supertypes.\n\
             pub struct LibraryBase {{\n    pub name: &'static str,\n    pub features: &'static [&'static str],\n    \
             pub supertypes: &'static [&'static str],\n}}\n\
             \n\
             #[rustfmt::skip]\n\
             pub const BASES: &[LibraryBase] = &[\n{}];\n",
            entries.concat(),
            bases.concat()
        ),
    )?;
    let names: usize = scanner.packages.values().map(|p| p.names.len()).sum();
    println!("Wrote {OUT}: {} packages, {names} names", scanner.packages.len());
    Ok(())
}
