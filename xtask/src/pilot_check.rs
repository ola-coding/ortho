//! Checks with OMG's pilot implementation, the reference for SysML v2, that every
//! example, each block of LANGUAGE.md, each model in tests/fixtures/, each right
//! shape in ai/MISTAKES.md and what `ortho import` writes from tests/reqif/ loads with
//! no errors or warnings, but the one of `LIBRARY_DEFECT`, and that a broken model does
//! not.
//! Needs Java 21 and curl.
//!
//! The pilot comes as conda-forge's `jupyter-sysml-kernel`, a zip holding a `.tar.zst`
//! with the pilot's jar and its standard library. It is EPL-2.0, so it is fetched into
//! `.pilot/`, not committed. `PilotCheck.java` drives it; see there for how a model in
//! one file and one in several are each checked.
use crate::{Result, read, write};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;

const DIR: &str = ".pilot";
/// Release 2026-09.1, as OMG's models: 2026-10 changed neither the language nor the
/// library, and is not on conda-forge yet.
const VERSION: &str = "0.63.1";
const URL: &str = "https://conda.anaconda.org/conda-forge/noarch/jupyter-sysml-kernel-0.63.1-pyhd8ed1ab_0.conda";
const SHA256: &str = "8da665d2b2131dcfbde62d32926864d0d03a62393ffdf4598efa64e0bc4b2251";

/// What the pilot warns of every `satisfy` of a nested requirement in a part or part
/// def, from a defect in the standard library: such a `satisfy` inherits a feature
/// `this` from `Object::ownedPerformances`, as any constraint a part checks does, and
/// another from `Performance::subperformances`, as any nested requirement does. OMG
/// fixed the same collision in `View::viewpointConformance` (pilot #679), not this one,
/// reported as #832: drop this once that is fixed.
/// Accepted only on a line that starts with `satisfy`, so any other still fails.
const LIBRARY_DEFECT: &str = "Duplicate of inherited member name 'this' from ownedPerformances, subperformances";

/// The model the check has to fail, or it proves nothing.
const BROKEN: &str = "package Broken {\n    part def Drone {\n        part frame : Missing;\n    }\n}\n";
const BROKEN_NAME: &str = "a broken model";

/// A model the pilot checks: its name, and each file as its path, the path shown for
/// it and the line of that file its first line is.
struct Model {
    name: String,
    files: Vec<(PathBuf, String, usize)>,
}

impl Model {
    fn of_files(name: String, files: Vec<PathBuf>) -> Model {
        let files = files.into_iter().map(|path| (path.clone(), path.display().to_string(), 1)).collect();
        Model { name, files }
    }
}

pub fn run() -> Result {
    let pilot = Path::new(DIR).join(VERSION);
    let jar = pilot.join(format!("jupyter-sysml-kernel-{VERSION}-all.jar"));
    let library = pilot.join("library");
    if !jar.exists() || !library.exists() {
        fetch(&pilot)?;
    }
    let java = java()?;
    let models = models()?;
    let list: String = models
        .iter()
        .flat_map(|model| {
            let files =
                model.files.iter().map(|(path, shown, first)| format!("file\t{}\t{shown}\t{first}\n", path.display()));
            std::iter::once(format!("model\t{}\n", model.name)).chain(files)
        })
        .collect();
    let list_path = Path::new(DIR).join("models.tsv");
    write(&list_path, &list)?;

    let output = Command::new(&java)
        .arg("-cp")
        .arg(&jar)
        .arg("xtask/src/PilotCheck.java")
        .arg(&library)
        .arg(&list_path)
        .output()
        .map_err(|error| format!("{}: {error}", java.display()))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        return Err(format!("the pilot stopped:\n{stdout}{}", String::from_utf8_lossy(&output.stderr)));
    }

    let mut checked = BTreeSet::new();
    let mut issues: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut defects = 0;
    for line in stdout.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields[..] {
            ["checked", model] => _ = checked.insert(model),
            ["issue", model, "WARNING", at, LIBRARY_DEFECT] if model != BROKEN_NAME && is_satisfy(at) => defects += 1,
            ["issue", model, severity, at, message] if severity != "INFO" => {
                issues.entry(model).or_default().push(format!("  {at}: {severity}: {message}"));
            }
            _ => {}
        }
    }
    if let Some(model) = models.iter().find(|model| !checked.contains(model.name.as_str())) {
        return Err(format!("the pilot never got to {}:\n{stdout}", model.name));
    }
    if issues.remove(BROKEN_NAME).is_none() {
        return Err(format!("the pilot found nothing wrong with {BROKEN_NAME}, so this check proves nothing"));
    }
    if !issues.is_empty() {
        let found: Vec<String> =
            issues.into_iter().map(|(model, lines)| format!("{model}:\n{}", lines.join("\n"))).collect();
        return Err(format!("OMG's pilot implementation {VERSION} reports:\n{}", found.join("\n")));
    }
    println!(
        "OMG's pilot implementation {VERSION} reports nothing for {} models, but its library's defect on {defects} `satisfy` lines",
        models.len() - 1
    );
    Ok(())
}

/// Whether the line `at`, as `path:line`, starts with `satisfy`.
fn is_satisfy(at: &str) -> bool {
    let Some((path, line)) = at.rsplit_once(':') else { return false };
    let text = line
        .parse::<usize>()
        .ok()
        .and_then(|line| Some(read(path).ok()?.lines().nth(line.checked_sub(1)?)?.to_string()));
    text.is_some_and(|text| text.trim_start().starts_with("satisfy "))
}

/// Everything checked, then the broken model.
fn models() -> Result<Vec<Model>> {
    let mut models = Vec::new();
    for example in sorted_entries("examples")? {
        let files = sorted_entries(&example)?.into_iter().filter(|path| is_sysml(path)).collect();
        models.push(Model::of_files(example.display().to_string(), files));
    }
    let blocks = Path::new(DIR).join("blocks");
    if blocks.exists() {
        std::fs::remove_dir_all(&blocks).map_err(|error| format!("{}: {error}", blocks.display()))?;
    }
    std::fs::create_dir_all(&blocks).map_err(|error| format!("{}: {error}", blocks.display()))?;
    for (page, fence) in [("LANGUAGE.md", "```sysml"), ("ai/MISTAKES.md", "```sysml")] {
        for (line, text) in sysml_blocks(&read(page)?, fence) {
            let path = blocks.join(format!("{}-{line}.sysml", page.replace(['/', '.'], "-")));
            write(&path, &text)?;
            models.push(Model { name: format!("{page}:{line}"), files: vec![(path, page.to_string(), line)] });
        }
    }
    // Not tests/views/, which draws odd models on purpose, such as a part shadowing
    // its type's, that the pilot rightly warns of.
    for path in sorted_entries("tests/fixtures")?.into_iter().filter(|path| is_sysml(path)) {
        models.push(Model::of_files(path.display().to_string(), vec![path]));
    }
    // What the import writes from the file that tries each of its rules, and from the
    // one shaped as DOORS exports, for its derivations.
    for reqif in ["tests/reqif/every-rule.reqif", "tests/reqif/doors.reqif"] {
        let stem = Path::new(reqif).file_stem().unwrap_or_default().to_string_lossy();
        let out = Path::new(DIR).join("imported").join(stem.as_ref());
        if out.exists() {
            std::fs::remove_dir_all(&out).map_err(|error| format!("{}: {error}", out.display()))?;
        }
        ortho::import::import(Path::new(reqif), &out)?;
        let files = sorted_entries(&out)?.into_iter().filter(|path| is_sysml(path)).collect();
        models.push(Model::of_files(format!("ortho import {reqif}"), files));
    }
    let broken = Path::new(DIR).join("broken.sysml");
    write(&broken, BROKEN)?;
    models.push(Model { name: BROKEN_NAME.to_string(), files: vec![(broken, "broken.sysml".to_string(), 1)] });
    Ok(models)
}

/// Each block opened by exactly `fence` on a line of its own, with the line of the
/// page its first line is. MISTAKES.md opens its wrong shapes with `fence wrong`.
fn sysml_blocks(page: &str, fence: &str) -> Vec<(usize, String)> {
    let mut blocks = Vec::new();
    let mut block: Option<(usize, String)> = None;
    for (index, line) in page.lines().enumerate() {
        match &mut block {
            None if line.trim_end() == fence => block = Some((index + 2, String::new())),
            Some((first, text)) if line.trim_end() == "```" => {
                blocks.push((*first, std::mem::take(text)));
                block = None;
            }
            Some((_, text)) => {
                text.push_str(line);
                text.push('\n');
            }
            None => {}
        }
    }
    blocks
}

fn is_sysml(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "sysml")
}

fn sorted_entries(folder: impl AsRef<Path>) -> Result<Vec<PathBuf>> {
    let folder = folder.as_ref();
    let entries = std::fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut paths: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
    paths.sort();
    Ok(paths)
}

/// `$JAVA_HOME/bin/java`, else the `java` on the PATH, if it is Java 21 or later.
fn java() -> Result<PathBuf> {
    let java = std::env::var_os("JAVA_HOME")
        .map(|home| Path::new(&home).join("bin").join("java"))
        .unwrap_or_else(|| PathBuf::from("java"));
    let needs = "the pilot needs Java 21 or later, as `java` on the PATH or in JAVA_HOME";
    let output = Command::new(&java)
        .arg("-version")
        .output()
        .map_err(|error| format!("{}: {error}; {needs}", java.display()))?;
    // `openjdk version "21.0.5" 2024-10-15`, or "1.8.0_402" for Java 8.
    let banner = String::from_utf8_lossy(&output.stderr);
    let major = banner.split('"').nth(1).and_then(|version| version.split('.').next()?.parse::<u32>().ok());
    match major {
        Some(major) if major >= 21 => Ok(java),
        _ => Err(format!("{}: {}; {needs}", java.display(), banner.lines().next().unwrap_or("no version"))),
    }
}

/// Downloads the package, checks it is the one pinned, and unpacks the jar and the
/// library into `pilot`, naming the library's folders without spaces.
fn fetch(pilot: &Path) -> Result {
    let _ = std::fs::remove_dir_all(DIR);
    std::fs::create_dir_all(pilot).map_err(|error| format!("{}: {error}", pilot.display()))?;
    let conda = Path::new(DIR).join("kernel.conda");
    println!("Fetching OMG's pilot implementation {VERSION} into {DIR}/ ...");
    let status = Command::new("curl")
        .args(["-sSfL", "-o"])
        .arg(&conda)
        .arg(URL)
        .status()
        .map_err(|error| format!("curl: {error}"))?;
    if !status.success() {
        return Err(format!("curl could not fetch {URL}"));
    }
    let bytes = std::fs::read(&conda).map_err(|error| format!("{}: {error}", conda.display()))?;
    let sha256: String = Sha256::digest(&bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    if sha256 != SHA256 {
        return Err(format!("{URL} has SHA-256 {sha256}, not the {SHA256} pinned"));
    }
    let entry = stored_zip_entry(&bytes, "pkg-").ok_or(format!("{URL} holds no stored pkg-*.tar.zst"))?;
    let tar = ruzstd::decoding::StreamingDecoder::new(entry).map_err(|error| format!("{URL}: {error}"))?;
    let kernel = "share/jupyter/kernels/sysml/";
    let mut archive = tar::Archive::new(tar);
    for entry in archive.entries().map_err(|error| format!("{URL}: {error}"))? {
        let mut entry = entry.map_err(|error| format!("{URL}: {error}"))?;
        let path = entry.path().map_err(|error| format!("{URL}: {error}"))?.to_string_lossy().into_owned();
        let Some(inside) = path.strip_prefix(kernel) else { continue };
        let target = if let Some(file) = inside.strip_prefix("sysml.library/") {
            pilot.join("library").join(file.replace(' ', "_"))
        } else if inside.ends_with("-all.jar") {
            pilot.join(inside)
        } else {
            continue;
        };
        if entry.header().entry_type().is_file() {
            std::fs::create_dir_all(target.parent().unwrap())
                .map_err(|error| format!("{}: {error}", target.display()))?;
            let mut file = File::create(&target).map_err(|error| format!("{}: {error}", target.display()))?;
            std::io::copy(&mut entry, &mut file).map_err(|error| format!("{}: {error}", target.display()))?;
        }
    }
    std::fs::remove_file(&conda).map_err(|error| format!("{}: {error}", conda.display()))?;
    Ok(())
}

/// The bytes of the zip's first entry whose name starts with `prefix`, if it is stored
/// uncompressed, as a `.conda` package's are. The central directory, found from its end
/// record, gives each entry's name, method, size and where its local header starts.
fn stored_zip_entry<'a>(zip: &'a [u8], prefix: &str) -> Option<&'a [u8]> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(zip.get(at..at + 2)?.try_into().ok()?) as usize);
    let u32_at = |at: usize| Some(u32::from_le_bytes(zip.get(at..at + 4)?.try_into().ok()?) as usize);
    let end = (0..zip.len().saturating_sub(21)).rev().find(|&at| zip[at..].starts_with(b"PK\x05\x06"))?;
    let mut at = u32_at(end + 16)?;
    for _ in 0..u16_at(end + 10)? {
        let (method, size, name_length) = (u16_at(at + 10)?, u32_at(at + 20)?, u16_at(at + 28)?);
        let name = zip.get(at + 46..at + 46 + name_length)?;
        if method == 0 && name.starts_with(prefix.as_bytes()) {
            let local = u32_at(at + 42)?;
            let data = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
            return zip.get(data..data + size);
        }
        at += 46 + name_length + u16_at(at + 30)? + u16_at(at + 32)?;
    }
    None
}
