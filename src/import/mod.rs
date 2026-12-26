//! `ortho import`: requirements exported from DOORS, Polarion or another tool as
//! ReqIF, or kept in an Excel sheet or a CSV file, written once as SysML v2, which is
//! the source from then on. The model is checked before it is written, and nothing is
//! written over.
mod csv;
mod reqif;
mod sysml;
mod table;
mod xlsx;
mod zip;

use std::path::Path;

/// What the import wrote, and what it left out or changed, for the person who ran it.
pub struct Imported {
    /// A line for each file written.
    pub wrote: Vec<String>,
    /// A line for each kind of thing left out.
    pub left_out: Vec<String>,
    /// A line for each kind of thing written differently from the tool.
    pub changed: Vec<String>,
}

/// The files the import writes.
const REQUIREMENTS: &str = "requirements.sysml";
const VERIFICATION: &str = "verification.sysml";

/// Reads `file`, a `.reqif`, `.reqifz`, `.xlsx` or `.csv`, and writes
/// `requirements.sysml` into `out`, and `verification.sysml` when a test case or a
/// planned method gives it a case.
pub fn import(file: &Path, out: &Path) -> Result<Imported, String> {
    let name = file.display().to_string();
    let bytes = std::fs::read(file).map_err(|error| format!("{name}: {error}"))?;
    let stem = file.file_stem().map_or_else(|| name.clone(), |stem| stem.to_string_lossy().into_owned());
    let extension = file.extension().map(|extension| extension.to_string_lossy().to_lowercase()).unwrap_or_default();
    let loaded = match extension.as_str() {
        "csv" => table::read(&[csv::sheet(&bytes, &stem)], &stem),
        "xlsx" | "xlsm" => xlsx::sheets(&bytes).and_then(|sheets| table::read(&sheets, &stem)),
        "xls" => Err("ortho reads Excel's .xlsx, not the older .xls: save it as .xlsx".to_string()),
        _ => read(&bytes).map(|reqif| (reqif, table::Notes::default())),
    };
    let (reqif, notes) = loaded.map_err(|error| format!("{name} cannot be imported: {error}."))?;
    let sheet = matches!(extension.as_str(), "csv" | "xlsx" | "xlsm");
    let model = sysml::model(&reqif, &name);
    if reqif.objects.is_empty() || sheet && model.report.requirements() == 0 {
        return Err(format!("{name} holds no requirements."));
    }
    if model.report.requirements() == 0 {
        let mut attributes: Vec<&str> =
            reqif.objects.iter().flat_map(|object| object.attributes.iter().map(|(name, _)| name.as_str())).collect();
        attributes.sort_unstable();
        attributes.dedup();
        return Err(format!(
            "{name} holds no item with text, which is what ortho imports as a requirement: it reads the text from \
             {}, and the items here have {}.",
            sysml::TEXT.join(", "),
            if attributes.is_empty() { "no attributes".to_string() } else { attributes.join(", ") }
        ));
    }
    let mut files = vec![(REQUIREMENTS, model.requirements)];
    if let Some(verification) = model.verification {
        files.push((VERIFICATION, verification));
    }
    let there: Vec<String> = files
        .iter()
        .map(|(file, _)| out.join(file))
        .filter(|path| path.exists())
        .map(|path| path.display().to_string())
        .collect();
    if !there.is_empty() {
        return Err(format!(
            "{} there already, and ortho import writes over nothing. Import into another folder.",
            if there.len() == 1 { format!("{} is", there[0]) } else { format!("{} are", there.join(" and ")) }
        ));
    }
    // What ortho writes it must read: an error here is a fault in the import.
    let checked = crate::check::check(files.iter().map(|(file, text)| (file.to_string(), text.clone())).collect());
    let errors: Vec<String> = checked
        .problems
        .iter()
        .filter(|problem| problem.level == crate::check::Level::Error)
        .map(|problem| problem.line())
        .collect();
    if !errors.is_empty() {
        return Err(format!(
            "ortho wrote a model from {name} that it cannot read, which is a fault in ortho; please report it:\n  {}",
            errors.join("\n  ")
        ));
    }
    std::fs::create_dir_all(out).map_err(|error| format!("{}: {error}", out.display()))?;
    let mut wrote = Vec::new();
    for (file, text) in &files {
        let path = out.join(file);
        std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
        let summary = if *file == REQUIREMENTS {
            model.report.requirements_summary()
        } else {
            model.report.verification_summary()
        };
        wrote.push(format!("Wrote {} ({summary})", path.display()));
    }
    let mut left_out = model.report.left_out();
    left_out.extend(notes.left_out);
    let mut changed = model.report.changed();
    changed.extend(notes.changed);
    Ok(Imported { wrote, left_out, changed })
}

/// A ReqIF file, or each ReqIF file in a `.reqifz` archive, as one.
fn read(bytes: &[u8]) -> Result<reqif::ReqIf, String> {
    let mut reqif = reqif::ReqIf::default();
    if bytes.starts_with(b"PK") {
        let files = zip::files(bytes, |name| name.to_lowercase().ends_with(".reqif"))?;
        if files.is_empty() {
            return Err("the archive holds no .reqif file".to_string());
        }
        for (name, content) in files {
            let text = std::str::from_utf8(&content).map_err(|_| format!("{name} is not UTF-8"))?;
            reqif::read(text, &mut reqif).map_err(|error| format!("{name}: {error}"))?;
        }
    } else {
        let text = std::str::from_utf8(bytes).map_err(|_| "it is not UTF-8, as ReqIF is".to_string())?;
        reqif::read(text, &mut reqif)?;
    }
    Ok(reqif)
}
