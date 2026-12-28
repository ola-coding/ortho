//! `ortho import`: requirements exported as ReqIF or kept in a sheet, written as SysML
//! v2 that ortho reads with no error. Each rule of the mapping is tried on
//! `every-rule.reqif`, and the whole on `doors.reqif` and `polarion.reqifz`, shaped as
//! those tools export (`tests/reqif/README.md`); sheets on `tests/sheets/`.
use ortho::check::{Level, check};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;
use common::repository;

/// A folder of the test's own, not there yet, as the import makes it.
fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("import").join(name);
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

/// A file of `tests/`, such as `reqif/doors.reqif`.
fn test_file(path: &str) -> PathBuf {
    repository().join("tests").join(path)
}

/// What the import of a file wrote, and said.
struct Imported {
    requirements: String,
    verification: Option<String>,
    said: ortho::import::Imported,
}

impl Imported {
    fn left_out(&self) -> String {
        self.said.left_out.join("\n")
    }

    fn changed(&self) -> String {
        self.said.changed.join("\n")
    }

    fn verification(&self) -> &str {
        self.verification.as_deref().expect("a verification.sysml")
    }
}

/// Imports a file of `tests/` into a folder named for the test.
fn import(file: &str, test: &str) -> Imported {
    let out = scratch(test);
    let said = ortho::import::import(&test_file(file), &out).unwrap();
    let read = |name: &str| std::fs::read_to_string(out.join(name)).ok();
    Imported { requirements: read("requirements.sysml").unwrap(), verification: read("verification.sysml"), said }
}

fn ortho(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ortho")).args(args).current_dir(repository()).output().unwrap()
}

#[test]
fn writes_a_model_ortho_reads_with_no_error() {
    for file in [
        "reqif/every-rule.reqif",
        "reqif/doors.reqif",
        "reqif/polarion.reqifz",
        "sheets/lamp.xlsx",
        "sheets/toaster.csv",
    ] {
        let imported = import(file, &format!("reads-{}", file.replace('/', "-")));
        let mut sources = vec![("requirements.sysml".to_string(), imported.requirements.clone())];
        sources.extend(imported.verification.clone().map(|text| ("verification.sysml".to_string(), text)));
        let errors: Vec<String> = check(sources)
            .problems
            .iter()
            .filter(|problem| problem.level == Level::Error)
            .map(|problem| problem.line())
            .collect();
        assert_eq!(errors, Vec::<String>::new(), "{file}");
    }
}

#[test]
fn a_specification_is_a_package_and_a_heading_a_package_in_it() {
    let imported = import("reqif/every-rule.reqif", "packages");
    let text = &imported.requirements;
    assert!(text.starts_with("// Imported by ortho from every-rule.reqif, exported by a hand-written file.\n"));
    assert!(text.contains("package 'Kettle requirements' {\n    doc /* What the kettle shall do. */\n"));
    assert!(text.contains("\n    package Heating {\n        requirement <'KET-1'> 'Boil time' {\n"));
    assert!(text.contains(
        "    view 'Requirements — Kettle requirements' : GridView {\n        expose 'Kettle requirements';\n    }\n"
    ));
    // A heading named like its specification would hide it from its view.
    assert!(text.contains("    package 'Kettle requirements (2)' {\n        requirement <'KET-14'> {\n"));
    // Items no specification lists go in a package named after the file's title.
    assert!(
        text.contains(
            "package Kettle {\n    private import StandardViewDefinitions::*;\n\n    requirement <'SYS-3'> {\n"
        )
    );
}

#[test]
fn a_requirement_has_its_id_as_short_name_its_title_as_name_and_its_text_as_doc() {
    let imported = import("reqif/every-rule.reqif", "requirements");
    let text = &imported.requirements;
    // DOORS's number after its module's prefix; two paragraphs.
    assert!(text.contains(concat!(
        "        requirement <'KET-1'> 'Boil time' {\n",
        "            doc /* The kettle shall boil 1 L of water from 20 °C within 3 min.\n",
        "                 *\n",
        "                 * Measured at 230 V. */\n",
    )));
    // A requirement nested in another, a list, its white space collapsed.
    assert!(text.contains(concat!(
        "            requirement <'KET-2'> {\n",
        "                doc /* While heating, the kettle shall:\n",
        "                     *\n",
        "                     * - show a red light;\n",
        "                     *\n",
        "                     * - keep its lid closed. */\n",
    )));
    assert!(text.contains("requirement <'KET-11'> 'It\\'s lit' {"));
    assert!(text.contains("A note such as * / ends no\n"), "a comment's end in the text is parted");
    // Polarion's title made of the start of the text is no title.
    assert!(text.contains("requirement <'KET-13'> {"));
}

#[test]
fn a_heading_below_a_requirement_is_written_after_it() {
    let imported = import("reqif/every-rule.reqif", "lifted");
    let text = &imported.requirements;
    let after_requirement = text.find("        package 'Safety notes' {").unwrap();
    assert!(text[..after_requirement].ends_with("        }\n\n"), "after KET-1 closes");
    assert!(text.contains("        package 'Safety notes' {\n            requirement <'KET-3'> {\n"));
    // What is below an item with neither text nor heading takes its place.
    assert!(text.contains("        requirement <'KET-10'> {"));
}

#[test]
fn statuses_are_written_as_status_kinds_and_approved_as_none() {
    let imported = import("reqif/every-rule.reqif", "statuses");
    let text = &imported.requirements;
    // The status in a requirement's own lines, before any nested in it.
    let status_of = |id: &str| {
        let start = text.find(&format!("requirement <'{id}'>")).unwrap();
        let own = text[start..].lines().skip(1).take_while(|line| {
            let line = line.trim();
            !line.starts_with("requirement ") && line != "}"
        });
        own.filter_map(|line| line.trim().strip_prefix("@StatusInfo { status = StatusKind::")?.strip_suffix("; }"))
            .map(String::from)
            .next()
    };
    assert_eq!(status_of("KET-1"), None, "approved");
    assert_eq!(status_of("KET-2").as_deref(), Some("open"), "a draft");
    assert_eq!(status_of("KET-3").as_deref(), Some("tbc"), "proposed");
    assert_eq!(status_of("KET-11").as_deref(), Some("open"), "the default, a draft");
    assert_eq!(status_of("KET-4"), None, "a status with no match");
    assert!(text.contains("    private import ModelingMetadata::*;"));
    for left_out in ["KET-5", "KET-6", "KET-7", "KET-8"] {
        assert!(!text.contains(&format!("'{left_out}'")), "{left_out}");
    }
    let left_out = imported.left_out();
    assert!(left_out.contains("Rejected, obsolete or deleted, with what is below: KET-5 (Rejected)"));
    assert!(left_out.contains("Deleted in the tool: KET-7"));
    assert!(left_out.contains("Statuses with no match in StatusKind: In Clarification (1)"));
    assert!(left_out.contains("1 table cell"));
}

#[test]
fn derive_and_refine_links_are_written_as_the_library_defines_them() {
    let imported = import("reqif/every-rule.reqif", "links");
    let text = &imported.requirements;
    // In the package of the original, which names it, from another specification.
    assert!(text.contains(concat!(
        "    #derivation connection {\n",
        "        end #original ::> 'Requirements specification'::'SYS-1';\n",
        "        end #derive ::> 'Kettle requirements'::Heating::'KET-1';\n",
        "        end #derive ::> 'Kettle requirements'::Heating::'KET-10';\n",
        "    }\n",
    )));
    assert!(text.contains("    private import RequirementDerivation::*;"));
    assert!(text.contains(
        "    #refinement dependency 'Kettle requirements'::'Heating (2)'::'KET-13' to 'Requirements specification'::'SYS-2';"
    ));
    let left_out = imported.left_out();
    assert!(left_out.contains("2 links SysML v2 has nothing for: fulfills (1), unnamed (1)"));
    assert!(left_out.contains("1 link to an item not in the file: verifies (1)"));
    assert!(left_out.contains("2 links to an item not written as a requirement: DeriveReqt (1), verifies (1)"));
}

#[test]
fn test_cases_and_planned_methods_are_verification_cases() {
    let imported = import("reqif/every-rule.reqif", "verification");
    let text = imported.verification();
    assert!(text.contains("package 'Kettle verification' {\n    private import VerificationCases::*;\n"));
    // A test case that verifies, with its own method.
    assert!(text.contains(concat!(
        "    verification def <'TC-1'> 'Boil test' {\n",
        "        doc /* Time ten boils from 20 °C. */\n",
        "        @VerificationMethod { kind = VerificationMethodKind::test; }\n",
        "        objective {\n",
        "            verify 'Kettle requirements'::Heating::'KET-1';\n",
        "        }\n",
    )));
    // One a requirement is validated by, reaching a nested requirement with a dot.
    assert!(text.contains("verification def <'TC-2'> {"));
    assert!(text.contains("verify 'Kettle requirements'::Heating::'KET-1'.'KET-2';"));
    // A planned method no test case stands for; N/A is none.
    assert!(text.contains(concat!(
        "    verification def 'Verify KET-12' {\n",
        "        @VerificationMethod { kind = VerificationMethodKind::test; }\n",
        "        objective {\n",
        "            verify 'Kettle requirements'::'part'::'KET-12';\n",
    )));
    assert!(!text.contains("'Verify KET-1'") && !text.contains("'Verify KET-2'"));
    assert!(!imported.requirements.contains("TC-"), "a test case is no requirement");
    let left_out = imported.left_out();
    assert!(left_out.contains(
        "Planned methods of requirements a test case in the file verifies: KET-1 (test), KET-2 (analyze, inspect)"
    ));
    assert!(left_out.contains("1 test case verifying no requirement written: TC-3"));
    assert!(left_out.contains("Verification methods with no match in VerificationMethodKind: Comparison (1)"));
}

#[test]
fn names_beside_each_other_stay_distinct() {
    let imported = import("reqif/every-rule.reqif", "names");
    let text = &imported.requirements;
    assert!(text.contains("\n    package 'Heating (2)' {\n"));
    assert!(text.contains("        requirement <'KET-4'> {\n"), "its title is KET-1's");
    assert!(text.contains("\n    package 'part' {\n"), "a keyword is quoted");
    assert!(text.contains("package 'Requirements specification' {"));
    let changed = imported.changed();
    assert!(changed.contains("Written with their ID only, as one beside them has their title: KET-4"));
    assert!(changed.contains("'Heating' (once)"));
    assert!(changed.contains("'Requirements' written as 'Requirements specification'"));
}

#[test]
fn says_what_no_place_in_sysml_v2_holds() {
    let left_out = import("reqif/every-rule.reqif", "attributes").left_out();
    assert!(left_out.contains("2 attributes SysML v2 has no place for: Priority, SAFETY-CLASS"));
    assert!(left_out.contains("1 picture"));
    assert!(left_out.contains("1 item with neither text nor a heading"));
    assert!(left_out.contains("1 place in a specification to an item the file does not hold"));
}

#[test]
fn reads_doors_modules_and_their_derivations() {
    let imported = import("reqif/doors.reqif", "doors");
    let text = &imported.requirements;
    // A heading an object with no text; the module's prefix before the object's number;
    // a requirement below another; the text's lines and bold run together.
    assert!(text.contains(concat!(
        "    package Light {\n",
        "        requirement <'LAMP-2'> {\n",
        "            doc /* The lamp shall light the road 10 m ahead of the bike. */\n",
        "\n",
        "            requirement <'LAMP-3'> {\n",
    )));
    // In no specification, under no title, so in a package named after the file; named
    // by its ID only.
    assert!(text.contains("package doors {\n"));
    assert!(text.contains("    requirement <'BIKE-1'> {\n"));
    // One connection for each original; a link given twice written once.
    assert!(text.contains(concat!(
        "    #derivation connection {\n",
        "        end #original ::> doors::'BIKE-1';\n",
        "        end #derive ::> 'Bike lamp'::Light::'LAMP-2';\n",
        "        end #derive ::> 'Bike lamp'::Power::'LAMP-5';\n",
        // Satisfied By, from the original's end; its Satisfies from LAMP-2 is a derivation above.
        "        end #derive ::> 'Bike lamp'::Light::'LAMP-2'.'LAMP-3';\n",
        "    }\n",
    )));
    // A requirement that satisfies another is derived from it.
    assert!(text.contains(concat!(
        "        end #original ::> doors::'BIKE-2';\n",
        "        end #derive ::> 'Bike lamp'::Power::'LAMP-5';\n",
        "        end #derive ::> 'Bike lamp'::Power::'LAMP-6';\n",
    )));
    assert_eq!(imported.said.wrote.len(), 1, "no verification");
    assert!(imported.said.wrote[0].ends_with("(6 requirements, 2 sections, 5 derivations)"));
    assert_eq!(
        imported.said.left_out,
        [
            "1 link SysML v2 has nothing for: DOORS Links (1)",
            "1 link to an item not in the file: DeriveReqt (1)",
            "2 attributes SysML v2 has no place for: ReqIF.ForeignCreatedBy, ReqIF.ForeignModifiedOn",
        ]
    );
    assert_eq!(
        imported.said.changed,
        ["Links between requirements written as derivations: Satisfied By (1), Satisfies (2)"]
    );
}

#[test]
fn reads_a_zipped_polarion_document() {
    let imported = import("reqif/polarion.reqifz", "polarion");
    let text = &imported.requirements;
    assert!(text.starts_with(
        "// Imported by ortho from polarion.reqifz, exported by Polarion.\npackage 'Toaster requirements' {\n"
    ));
    // A heading's text, written as a string, is its package's doc.
    assert!(text.contains("    package Toasting {\n        doc /* What the toaster does with a slice. */\n"));
    assert!(text.contains("requirement <'TOAST-2'> 'Even browning' {"));
    // The title Polarion fills in from the start of the text is no title.
    assert!(text.contains("requirement <'TOAST-3'> {"));
    assert!(text.contains(concat!(
        "                package Defaults {\n",
        "                    requirement <'TOAST-7'> 'Medium shade' {\n",
        "                        doc /* The toaster shall start at a medium shade. */\n",
        "                        @StatusInfo { status = StatusKind::tbc; }\n",
    )));
    assert!(imported.said.wrote[0].ends_with("(4 requirements, 5 sections)"));
    assert_eq!(
        imported.said.left_out,
        [
            "1 link SysML v2 has nothing for: parent (1)",
            "1 link to an item not in the file: verifies (1)",
            "Rejected, obsolete or deleted, with what is below: TOAST-8 (Rejected)",
            "2 attributes SysML v2 has no place for: ReqIF.ForeignCreatedBy, ReqIF.ForeignCreatedOn",
        ]
    );
}

#[test]
fn reads_an_excel_workbook_a_package_for_each_sheet_with_a_header_row() {
    let imported = import("sheets/lamp.xlsx", "workbook");
    let text = &imported.requirements;
    assert!(text.starts_with("// Imported by ortho from lamp.xlsx.\npackage Lamp {\n"));
    // Below rows above the header row: a heading merged across its row and numbered; a
    // cell's lines as paragraphs.
    assert!(text.contains(concat!(
        "    package Light {\n",
        "        requirement <'LAMP-1'> Beam {\n",
        "            doc /* The lamp shall light the road 10 m ahead.\n",
        "                 *\n",
        "                 * Measured on a dark road. */\n",
    )));
    // A heading numbered 1.1 in the one numbered 1; bullets; a row below its parent.
    assert!(text.contains(concat!(
        "        package 'Beam shape' {\n",
        "            requirement <'LAMP-2'> {\n",
        "                doc /* The beam shall:\n",
        "                     *\n",
        "                     * - light the road evenly;\n",
    )));
    assert!(text.contains("                requirement <'LAMP-3'> {\n"));
    // No ID; a number as ID; rich text with a carriage return as Excel writes one.
    assert!(text.contains("        requirement <'Row 11'> {\n"));
    assert!(text.contains(concat!(
        "        requirement <'8'> Battery {\n",
        "            doc /* The battery shall be replaceable.\n",
        "                 *\n",
        "                 * Without tools. */\n",
    )));
    // Other headers for the same columns; a section column; an ID a formula makes.
    assert!(text.contains("package Charger {\n"));
    assert!(text.contains("    package Cable {\n        requirement <'CH-1'> 'Cable length' {\n"));
    assert!(text.contains("        requirement <'CH-2'> {\n"));
    assert!(imported.said.wrote[0].ends_with("(9 requirements, 5 sections)"));
    // Two methods in one cell.
    assert!(imported.verification().contains(
        "@VerificationMethod { kind = (VerificationMethodKind::inspect, VerificationMethodKind::analyze); }"
    ));
    assert_eq!(
        imported.said.left_out,
        [
            "Rejected, obsolete or deleted, with what is below: LAMP-5 (Rejected)",
            "Statuses with no match in StatusKind: In review (1)",
            "2 columns SysML v2 has no place for: Owner, Comment",
            "Rows with no requirement text: Lamp 14",
            "2 rows above the header row",
            "Sheets with no header row: Lists",
        ]
    );
    assert_eq!(
        imported.said.changed,
        [
            "Rows with no ID, given 'Row' and their number as ID: Lamp 11",
            "Rows not nested in their parent, which the sheet does not hold or holds below them: Lamp 13 (LAMP-99)",
        ]
    );
}

#[test]
fn reads_a_csv_file_as_excel_saves_one() {
    let imported = import("sheets/toaster.csv", "csv");
    let text = &imported.requirements;
    // Its only sheet, named after the file; semicolons; Windows-1252; quoted fields.
    assert!(text.contains(concat!(
        "package toaster {\n",
        "    private import ModelingMetadata::*;\n",
        "    private import StandardViewDefinitions::*;\n",
        "\n",
        "    package Browning {\n",
        "        requirement <'1'> {\n",
        "            doc /* The toaster shall brown both sides evenly; within 2 min. */\n",
    )));
    assert!(text.contains("doc /* The toaster shall reach 200 °C. */"));
    // A field over two lines, its row numbered as Excel shows it.
    assert!(text.contains(concat!(
        "        requirement <'Row 6'> {\n",
        "            doc /* The toaster shall stop when the lever is lifted.\n",
        "                 *\n",
        "                 * It shall then pop up the slice. */\n",
    )));
    assert!(text.contains("doc /* The lever shall be marked \"Push\". */"));
    assert_eq!(imported.said.left_out, ["1 column SysML v2 has no place for: Comment", "1 row above the header row"]);
}

#[test]
fn a_csv_file_may_name_its_separator_as_excel_reads_it() {
    let folder = scratch("separator");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("kettle.csv");
    std::fs::write(&file, "\u{feff}sep=,\r\nText,ID\r\nThe kettle shall boil 1 L in 3 min.,K-1\r\n").unwrap();
    let said = ortho::import::import(&file, &folder.join("out")).unwrap();
    assert!(said.left_out.is_empty(), "{:?}", said.left_out);
    let text = std::fs::read_to_string(folder.join("out/requirements.sysml")).unwrap();
    assert!(text.contains("    requirement <'K-1'> {\n        doc /* The kettle shall boil 1 L in 3 min. */\n"));
}

#[test]
fn writes_over_nothing() {
    let out = scratch("over-nothing");
    ortho::import::import(&test_file("reqif/polarion.reqifz"), &out).unwrap();
    let before = std::fs::read_to_string(out.join("requirements.sysml")).unwrap();
    let error = ortho::import::import(&test_file("reqif/every-rule.reqif"), &out).err().unwrap();
    assert!(error.contains("requirements.sysml is there already"), "{error}");
    assert!(!out.join("verification.sysml").exists());
    assert_eq!(std::fs::read_to_string(out.join("requirements.sysml")).unwrap(), before);
}

#[test]
fn says_why_a_file_cannot_be_imported() {
    let folder = scratch("cannot");
    std::fs::create_dir_all(&folder).unwrap();
    let cases = [
        ("text.reqif", "not XML".as_bytes(), "it is not well-formed XML"),
        ("other.reqif", b"<?xml version=\"1.0\"?><html/>".as_slice(), "it is not ReqIF: its root element is <html>"),
        ("archive.reqifz", b"PK\x05\x06".as_slice(), "not a zip archive"),
        ("headings.reqif", HEADINGS_ONLY.as_bytes(), "holds no item with text"),
        ("list.csv", b"Name;Owner\nKettle;Kim\n".as_slice(), "no header row naming the requirement text"),
        ("old.xls", b"\xd0\xcf\x11\xe0".as_slice(), "not the older .xls"),
        ("locked.xlsx", b"\xd0\xcf\x11\xe0".as_slice(), "saved with a password"),
    ];
    for (name, bytes, says) in cases {
        let file = folder.join(name);
        std::fs::write(&file, bytes).unwrap();
        let error = ortho::import::import(&file, &folder.join("out")).err().unwrap();
        assert!(error.contains(says), "{name}: {error}");
        assert!(!folder.join("out").exists(), "{name}");
    }
}

/// A ReqIF file whose only item is a heading.
const HEADINGS_ONLY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<REQ-IF xmlns="http://www.omg.org/spec/ReqIF/20110401/reqif.xsd"><CORE-CONTENT><REQ-IF-CONTENT>
<SPEC-TYPES><SPEC-OBJECT-TYPE IDENTIFIER="t"><SPEC-ATTRIBUTES>
<ATTRIBUTE-DEFINITION-STRING IDENTIFIER="h" LONG-NAME="ReqIF.ChapterName"/>
</SPEC-ATTRIBUTES></SPEC-OBJECT-TYPE></SPEC-TYPES>
<SPEC-OBJECTS><SPEC-OBJECT IDENTIFIER="o"><TYPE><SPEC-OBJECT-TYPE-REF>t</SPEC-OBJECT-TYPE-REF></TYPE><VALUES>
<ATTRIBUTE-VALUE-STRING THE-VALUE="Introduction"><DEFINITION><ATTRIBUTE-DEFINITION-STRING-REF>h</ATTRIBUTE-DEFINITION-STRING-REF></DEFINITION></ATTRIBUTE-VALUE-STRING>
</VALUES></SPEC-OBJECT></SPEC-OBJECTS>
</REQ-IF-CONTENT></CORE-CONTENT></REQ-IF>"#;

#[test]
fn the_command_says_what_it_wrote_and_left_out_and_the_table_lists_every_requirement() {
    let out = scratch("command");
    let out_path = out.to_str().unwrap();
    let output = ortho(&["import", "tests/reqif/every-rule.reqif", "-o", out_path]);
    let said = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success(), "{said}");
    assert!(said.contains("requirements.sysml (12 requirements, 5 sections, 2 derivations, 1 refinement)\n"), "{said}");
    assert!(said.contains("verification.sysml (2 test cases from the file, 2 cases for a planned method)\n"), "{said}");
    assert!(said.contains("\nLeft out:\n  2 links SysML v2 has nothing for"), "{said}");
    assert!(said.contains("\nWritten differently:\n"), "{said}");
    assert!(said.ends_with(&format!("Run ortho check {out_path} to see what the model still needs.\n")), "{said}");

    let diagrams = out.join("diagrams");
    let rendered = ortho(&["render", out_path, "-o", diagrams.to_str().unwrap()]);
    let rendered = String::from_utf8(rendered.stdout).unwrap();
    assert!(
        rendered.contains("requirements-kettle-requirements.md (9 requirement(s), 0 satisfied, 4 verified)"),
        "{rendered}"
    );

    let again = ortho(&["import", "tests/reqif/every-rule.reqif", "-o", out_path]);
    assert_eq!(again.status.code(), Some(1));
    assert!(
        String::from_utf8(again.stderr).unwrap().contains("are there already, and ortho import writes over nothing")
    );
}
