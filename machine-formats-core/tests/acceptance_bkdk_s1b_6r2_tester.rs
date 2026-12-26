//! Tester's round-2 acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1b "no
//! fallback" (Frage r4q1 and ndek, 2026-12-26): the canonical 2 extensions E6 to E8 at the text
//! level of the formats crate (S1b-C32, S1b-C34, S1b-C35, S1b-C36) and the config's change height
//! and spin-up (S1b-C33). Black-box: the public `parse` and `write` of the canonical text, and
//! the JSON form of `MachineConfig`. Refusal words are the exact words of ADR bw87's note of
//! 2026-12-26 (the table of its E6 to E8 rows).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use machine_formats_core::gcode::MachineConfig;
use machine_formats_core::gcode::canonical::{Instruction, parse, write};
use serde_json::Value;

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn golden(name: &str) -> String {
    let path = fixture_dir("canonical").join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("golden {} must exist: {e}", path.display()))
}

/// The refusal words of a text, or the version it parses to.
fn version_or_words(text: &str) -> Result<u32, String> {
    parse(text)
        .map(|p| p.program.version())
        .map_err(|r| r.to_string())
}

/// The refusal words of a text that must be refused.
fn refused(text: &str) -> String {
    match version_or_words(text) {
        Err(words) => words,
        Ok(v) => panic!("expected a refusal, the text parses as canonical {v}"),
    }
}

// ---- S1b-C32: a raised change is canonical 2 with its E6 on the line before the change ----

#[test]
fn s1b_c32_the_raised_golden_is_canonical_2_and_only_its_second_change_carries_a_safe_z() {
    let parsed = parse(&golden("change_raised.ngc")).expect("the golden parses");
    assert_eq!(parsed.program.version(), 2);
    let safe_zs: Vec<bool> = parsed
        .program
        .body
        .iter()
        .filter_map(|i| match i {
            Instruction::ToolChange { safe_z, .. } => Some(safe_z.is_some()),
            _ => None,
        })
        .collect();
    assert_eq!(
        safe_zs,
        vec![false, true],
        "first change not raised, second raised"
    );
}

#[test]
fn s1b_c32_the_writer_reproduces_the_raised_golden_byte_for_byte() {
    let text = golden("change_raised.ngc");
    let parsed = parse(&text).expect("the golden parses");
    assert_eq!(
        write(&parsed.program).text,
        text,
        "the writer writes it back"
    );
}

#[test]
fn s1b_c32_an_unraised_two_tool_job_is_written_as_canonical_1() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S12000\nG0 Z5\n\
                G0 X10 Y10\nG1 Z-1 F300\nG1 X30 F600\nG0 Z5\nT2 M6\nM3 S8000\nG0 Z5\nM5\nM2\n";
    let parsed = parse(text).expect("the job parses");
    let written = write(&parsed.program).text;
    assert!(
        written.starts_with("(curvyo canonical 1 spindle)\n"),
        "{written}"
    );
    assert!(!written.contains("change_safe_z"));
}

#[test]
fn s1b_c32_e6_in_a_canonical_1_file_is_refused_with_its_line() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 Z5\n\
                (curvyo change_safe_z -5)\nT2 M6\nM2\n";
    assert_eq!(
        refused(text),
        "Line 6: (curvyo change_safe_z) needs canonical 2"
    );
}

#[test]
fn s1b_c32_e6_at_the_end_is_refused_with_its_line() {
    let text = "(curvyo canonical 2 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 Z5\n\
                (curvyo change_safe_z -5)\n";
    assert_eq!(
        refused(text),
        "Line 6: (curvyo change_safe_z) needs T<n> M6 on the next line"
    );
}

#[test]
fn s1b_c32_e6_before_the_first_tool_is_refused_with_its_line() {
    let text = "(curvyo canonical 2 spindle)\nG21 G90 G17 G94\n(curvyo change_safe_z -5)\n\
                T1 M6\nM3 S1000\nG0 Z5\nM2\n";
    assert_eq!(
        refused(text),
        "Line 3: (curvyo change_safe_z) before the first tool is not taken"
    );
}

#[test]
fn s1b_c32_two_e6_lines_before_one_change_are_refused_by_the_next_line_rule() {
    // The table's rule: E6 needs a `T<n> M6` on the next line that is not blank. The second E6
    // is that next line, so the first is refused by name with its own line.
    let text = "(curvyo canonical 2 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 Z5\n\
                (curvyo change_safe_z -5)\n(curvyo change_safe_z -5)\nT2 M6\nM2\n";
    assert_eq!(
        refused(text),
        "Line 6: (curvyo change_safe_z) needs T<n> M6 on the next line"
    );
}

#[test]
fn s1b_c32_e6_with_a_missing_or_non_number_is_refused_by_name() {
    let base = "(curvyo canonical 2 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 Z5\n";
    let missing = format!("{base}(curvyo change_safe_z)\nT2 M6\nM2\n");
    assert_eq!(
        refused(&missing),
        "Line 6: (curvyo change_safe_z) is not a canonical extension"
    );
    let exponent = format!("{base}(curvyo change_safe_z 1e3)\nT2 M6\nM2\n");
    assert_eq!(
        refused(&exponent),
        "Line 6: (curvyo change_safe_z 1e3) is not a canonical extension"
    );
}

// ---- S1b-C34: the stock centre is canonical 2, once, after the header, before the first move ----

#[test]
fn s1b_c34_the_stock_golden_is_canonical_2_with_its_stock_centre_and_the_writer_reproduces_it() {
    let text = golden("stock_centre.ngc");
    let parsed = parse(&text).expect("the golden parses");
    assert_eq!(parsed.program.version(), 2);
    let centre = parsed.program.stock_centre.expect("an E7 stock centre");
    assert_eq!(centre.len(), 2, "X and Y");
    assert_eq!(
        write(&parsed.program).text,
        text,
        "the writer writes it back"
    );
}

#[test]
fn s1b_c34_e7_after_the_first_move_is_refused_with_its_line() {
    let text = "(curvyo canonical 2 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 Z5\n\
                (curvyo stock_centre 1 2)\nM2\n";
    assert_eq!(
        refused(text),
        "Line 6: (curvyo stock_centre) after the first move is not taken in a canonical job"
    );
}

#[test]
fn s1b_c34_e7_given_twice_is_refused_with_its_line() {
    let words = refused(&golden_text_with_two_e7());
    assert_eq!(words, "Line 3: (curvyo stock_centre) is given twice");
}

fn golden_text_with_two_e7() -> String {
    "(curvyo canonical 2 spindle)\n(curvyo stock_centre 1 2)\n(curvyo stock_centre 3 4)\n\
     G21 G90 G17 G94\nM2\n"
        .to_owned()
}

#[test]
fn s1b_c34_e7_in_a_laser_job_or_a_canonical_1_file_is_refused_with_its_line() {
    let laser = "(curvyo canonical 2 laser)\n(curvyo stock_centre 1 2)\nG21 G90 G17 G94\nM2\n";
    assert_eq!(
        refused(laser),
        "Line 2: (curvyo stock_centre) is not taken in a laser job"
    );
    let v1 = "(curvyo canonical 1 spindle)\n(curvyo stock_centre 10 20)\nG21 G90 G17 G94\nM2\n";
    assert_eq!(
        refused(v1),
        "Line 2: (curvyo stock_centre) needs canonical 2"
    );
}

// ---- S1b-C35: the laser home is canonical 2, once, before the first move ----

#[test]
fn s1b_c35_the_laser_home_golden_is_canonical_2_and_the_writer_reproduces_it() {
    let text = golden("laser_home.ngc");
    let parsed = parse(&text).expect("the golden parses");
    assert_eq!(parsed.program.version(), 2);
    assert!(parsed.program.home_first, "E8 is read");
    assert_eq!(
        write(&parsed.program).text,
        text,
        "the writer writes it back"
    );
}

#[test]
fn s1b_c35_a_laser_job_with_another_start_carries_no_e8_and_stays_canonical_1() {
    let text = "(curvyo canonical 1 laser)\nG21 G90 G17 G94\nM4 S0\nG0 X5 Y5\n\
                G1 X20 Y5 F6000 S500\nM5\nM2\n";
    let parsed = parse(text).expect("the job parses");
    assert_eq!(parsed.program.version(), 1);
    assert!(!parsed.program.home_first);
    assert!(!write(&parsed.program).text.contains("(curvyo home)"));
}

#[test]
fn s1b_c35_e8_in_a_spindle_job_or_after_a_move_or_with_a_number_is_refused_with_its_line() {
    let spindle = "(curvyo canonical 2 spindle)\n(curvyo home)\nG21 G90 G17 G94\nM2\n";
    assert_eq!(
        refused(spindle),
        "Line 2: (curvyo home) is not taken in a spindle job"
    );
    let after = "(curvyo canonical 2 laser)\nG21 G90 G17 G94\nM4 S0\nG0 X1 Y1\n(curvyo home)\nM2\n";
    assert_eq!(
        refused(after),
        "Line 5: (curvyo home) after the first move is not taken in a canonical job"
    );
    let number = "(curvyo canonical 2 laser)\n(curvyo home 1)\nG21 G90 G17 G94\nM2\n";
    assert_eq!(
        refused(number),
        "Line 2: (curvyo home 1) is not a canonical extension"
    );
}

// ---- S1b-C36: the refusal table, every fixture by its words, and the version rule ----

#[test]
fn s1b_c36_every_refuse_fixture_is_refused_with_the_words_of_its_text_file() {
    let refuse = fixture_dir("refuse");
    let mut checked = 0;
    let mut extension_fixtures = 0;
    for entry in std::fs::read_dir(&refuse).expect("the refuse folder") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("ngc") {
            continue;
        }
        let words = std::fs::read_to_string(path.with_extension("txt")).expect("its words");
        let text = std::fs::read_to_string(&path).unwrap();
        let got = refused(&text);
        assert_eq!(
            got,
            words.trim_end(),
            "{}: the refusal words",
            path.display()
        );
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name.starts_with("e6_") || name.starts_with("e7_") || name.starts_with("e8_") {
            extension_fixtures += 1;
        }
        checked += 1;
    }
    // 17 pairs: E6 has no "given twice" fixture; its twice case is the next-line rule (tested above).
    assert_eq!(
        extension_fixtures, 17,
        "the 17 E6 to E8 refusal pairs are all there"
    );
    assert!(checked >= 26, "the refusal table is complete: {checked}");
}

#[test]
fn s1b_c36_every_canonical_1_golden_reads_as_version_1_and_round_trips() {
    let folder = fixture_dir("canonical");
    let mut count = 0;
    for entry in std::fs::read_dir(&folder).expect("the canonical folder") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("ngc") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        if !text.starts_with("(curvyo canonical 1") {
            continue;
        }
        assert_eq!(version_or_words(&text), Ok(1), "{name}");
        count += 1;
    }
    assert!(count >= 5, "the canonical 1 goldens are there: {count}");
}

#[test]
fn s1b_c36_the_canonical_2_goldens_are_the_only_ones_with_an_extension() {
    let folder = fixture_dir("canonical");
    for name in ["change_raised.ngc", "stock_centre.ngc", "laser_home.ngc"] {
        let text = golden(name);
        assert!(text.starts_with("(curvyo canonical 2"), "{name}");
    }
    for entry in std::fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("ngc") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let has_extension = text.contains("(curvyo change_safe_z")
            || text.contains("(curvyo stock_centre")
            || text.contains("(curvyo home)");
        if has_extension {
            assert!(
                text.starts_with("(curvyo canonical 2"),
                "{}",
                path.display()
            );
        }
    }
}

// ---- S1b-C33: change height and spin-up in the config; defaults are not written ----

fn written_spindle(text: &str) -> Value {
    let config: MachineConfig = serde_json::from_str(text).expect("the config reads");
    let mut out = serde_json::to_string_pretty(&config).unwrap();
    out.push('\n');
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["format"], 1, "the format number stays 1");
    v["spindle"].clone()
}

#[test]
fn s1b_c33_change_height_45_and_spin_up_7_are_written_back_and_read_again() {
    let text =
        r#"{"format":1,"spindle":{"dialect":"mill-grbl","change_height_mm":45.0,"spin_up_s":7.0}}"#;
    let spindle = written_spindle(text);
    assert_eq!(spindle["change_height_mm"], 45.0, "{spindle}");
    assert_eq!(spindle["spin_up_s"], 7.0, "{spindle}");
    let again = written_spindle(&serde_json::to_string(&spindle_wrap(&spindle)).unwrap());
    assert_eq!(again["change_height_mm"], 45.0);
    assert_eq!(again["spin_up_s"], 7.0);
}

fn spindle_wrap(spindle: &Value) -> Value {
    serde_json::json!({"format": 1, "spindle": spindle})
}

#[test]
fn s1b_c33_the_defaults_30_and_3_are_not_written() {
    let plain = written_spindle(r#"{"format":1,"spindle":{"dialect":"mill-grbl"}}"#);
    assert!(plain.get("change_height_mm").is_none(), "{plain}");
    assert!(plain.get("spin_up_s").is_none(), "{plain}");
    let explicit = written_spindle(
        r#"{"format":1,"spindle":{"dialect":"mill-grbl","change_height_mm":30.0,"spin_up_s":3.0}}"#,
    );
    assert!(explicit.get("change_height_mm").is_none(), "{explicit}");
    assert!(explicit.get("spin_up_s").is_none(), "{explicit}");
}

#[test]
fn s1b_c33_the_unreleased_goldens_without_the_fields_keep_their_meaning() {
    for name in ["config_v1.json", "config_v1_stock.json"] {
        let text = std::fs::read_to_string(fixture_dir("config").join(name)).unwrap();
        let config: MachineConfig = serde_json::from_str(&text).unwrap();
        let v: Value = serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert_eq!(v["format"], 1, "{name}");
        assert_eq!(
            v["spindle"].get("change_height_mm").is_some(),
            name == "config_v1.json",
            "{name}"
        );
    }
}

#[test]
fn s1b_c33_the_laser_section_gets_no_change_height_or_spin_up() {
    let text =
        std::fs::read_to_string(fixture_dir("config").join("config_v1_laser_marker.json")).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    let laser = v["laser"].to_string();
    assert!(
        !laser.contains("change_height_mm") && !laser.contains("spin_up_s"),
        "{laser}"
    );
}
