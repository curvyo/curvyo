//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 1b "no fallback"
//! (Frage r4q1, 2026-12-26): the canonical 2 extensions E6 to E8 at the text level of the formats
//! crate (S1b-C32, S1b-C34, S1b-C35, S1b-C36), and the config fields change height and spin-up
//! (S1b-C33). Written from specification.md before the implementation was read. Black-box: the
//! public `canonical::parse` and the JSON form of `MachineConfig`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};

use machine_formats_core::gcode::MachineConfig;
use machine_formats_core::gcode::canonical::parse;
use serde_json::Value;

fn dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn fixture(name: &str) -> String {
    let path = dir("canonical").join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("golden {} must exist: {e}", path.display()))
}

/// The version a text parses to, or the refusal's words.
fn version_or_words(text: &str) -> Result<u32, String> {
    parse(text)
        .map(|p| p.program.version())
        .map_err(|r| r.to_string())
}

/// The 1-based number of the first line of `text` that starts with `prefix`.
fn line_of(text: &str, prefix: &str) -> Option<usize> {
    text.lines()
        .position(|l| l.starts_with(prefix))
        .map(|i| i + 1)
}

/// The 1-based number of the first move (`G0` or `G1`) of `text`.
fn first_move_line(text: &str) -> usize {
    text.lines()
        .position(|l| l.starts_with("G0 ") || l.starts_with("G1 ") || l == "G0" || l == "G1")
        .map(|i| i + 1)
        .expect("a move exists")
}

// S1b-C32: a raised change makes canonical 2; the file's E1 line says so.
#[test]
fn s1b_c32_a_raised_change_job_reads_as_canonical_2() {
    assert_eq!(version_or_words(&fixture("change_raised.ngc")), Ok(2));
}

// S1b-C32: a job whose changes are not raised carries no E6 and stays canonical 1.
#[test]
fn s1b_c32_an_unraised_two_tool_job_stays_canonical_1() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S12000\nG0 Z5\n\
                G0 X10 Y10\nG1 Z-1 F300\nG1 X30 F600\nG0 Z5\nT2 M6\nM3 S8000\nG0 Z5\nM5\nM2\n";
    assert_eq!(version_or_words(text), Ok(1));
}

// S1b-C32: the line stands on the line before that `T<n> M6`, never before the first.
#[test]
fn s1b_c32_the_change_safe_z_line_stands_on_the_line_before_the_second_tool_change() {
    let text = fixture("change_raised.ngc");
    let e6 = line_of(&text, "(curvyo change_safe_z ").expect("an E6 line");
    let second = text
        .lines()
        .enumerate()
        .filter(|(_, l)| *l == "T2 M6")
        .map(|(i, _)| i + 1)
        .next()
        .expect("a second tool change");
    assert_eq!(e6 + 1, second, "E6 is on the line before T2 M6");
    assert_eq!(
        text.lines()
            .filter(|l| l.starts_with("(curvyo change_safe_z"))
            .count(),
        1,
        "one E6 line"
    );
    let first = text.lines().position(|l| l == "T1 M6").unwrap() + 1;
    assert!(e6 > first, "E6 is never before the program's first change");
}

// S1b-C32: the E6 number is machine Z with three decimals at most, as written.
#[test]
fn s1b_c32_the_change_safe_z_number_is_written_as_typed_in_the_golden() {
    let text = fixture("change_raised.ngc");
    assert!(
        text.lines().any(|l| l == "(curvyo change_safe_z -3)"),
        "the golden's raise is -3"
    );
}

// S1b-C34: the stock centre is canonical 2, on the line after the header comments, before the
// first move, and once.
#[test]
fn s1b_c34_the_stock_centre_line_is_canonical_2_once_after_the_header_and_before_the_first_move() {
    let text = fixture("stock_centre.ngc");
    assert_eq!(version_or_words(&text), Ok(2));
    assert_eq!(
        text.lines()
            .filter(|l| l.starts_with("(curvyo stock_centre "))
            .count(),
        1,
        "once"
    );
    let e7 = line_of(&text, "(curvyo stock_centre ").unwrap();
    assert!(
        e7 < first_move_line(&text),
        "the stock centre is before the first move"
    );
    // The header is the comment lines after the E1 line; the E7 line comes after them.
    assert!(
        text.lines().nth(e7 - 2).unwrap().starts_with('('),
        "the line before E7 is a header comment"
    );
}

// S1b-C34: a job with one tool carries no E7 (its golden is the same job without a plate).
#[test]
fn s1b_c34_a_one_tool_job_carries_no_stock_centre() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S12000\nG0 Z5\nG0 X10 Y10\nM5\nM2\n";
    assert_eq!(version_or_words(text), Ok(1));
    assert!(!text.contains("stock_centre"));
}

// S1b-C35: a laser home is canonical 2, once, before the first move.
#[test]
fn s1b_c35_the_laser_home_line_is_canonical_2_once_before_the_first_move() {
    let text = fixture("laser_home.ngc");
    assert_eq!(version_or_words(&text), Ok(2));
    assert_eq!(
        text.lines().filter(|l| *l == "(curvyo home)").count(),
        1,
        "once"
    );
    assert!(line_of(&text, "(curvyo home)").unwrap() < first_move_line(&text));
}

// S1b-C35: a laser job with another Start carries no E8 and stays canonical 1.
#[test]
fn s1b_c35_a_laser_job_without_home_stays_canonical_1() {
    let text = "(curvyo canonical 1 laser)\nG21 G90 G17 G94\nM4 S0\nG0 X5 Y5\nG1 X20 Y5 F6000 S500\nM5\nM2\n";
    assert_eq!(version_or_words(text), Ok(1));
}

// S1b-C36: every refusal of the table is by name and with its line; the words are the golden's.
#[test]
fn s1b_c36_every_refusal_fixture_is_refused_with_the_words_of_its_text_file() {
    let refuse = dir("refuse");
    let mut checked = 0;
    for entry in std::fs::read_dir(&refuse).expect("the refuse folder") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("ngc") {
            continue;
        }
        let words = std::fs::read_to_string(path.with_extension("txt")).expect("its words");
        let text = std::fs::read_to_string(&path).unwrap();
        let got = version_or_words(&text).expect_err(&format!("{} is refused", path.display()));
        assert_eq!(
            got,
            words.trim_end(),
            "{}: the refusal words",
            path.display()
        );
        checked += 1;
    }
    // The table names 26 refusals in the fixtures of this slice's step 4 and 5, plus the old ones.
    assert!(checked >= 26, "the refusal table is complete: {checked}");
}

// S1b-C36: the table row "one given twice" holds for E6 too (no fixture of its own in the folder).
#[test]
fn s1b_c36_two_change_safe_z_lines_before_one_change_are_refused_by_the_next_line_rule() {
    // ADR bw87's table: E6 needs a `T<n> M6` on the next line that is not blank. The second E6 is
    // that line, so the first one (line 6) is refused; "given twice" is for E7 and E8 only.
    let text = "(curvyo canonical 2 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 Z5\n\
                (curvyo change_safe_z -5)\n(curvyo change_safe_z -5)\nT2 M6\nM2\n";
    assert_eq!(
        version_or_words(text),
        Err("Line 6: (curvyo change_safe_z) needs T<n> M6 on the next line".to_owned())
    );
}

// S1b-C36: the wire of canonical 1 is unchanged: every old fixture that says canonical 1 reads as
// version 1 and carries none of the extensions, so its bytes and goldens stay.
#[test]
fn s1b_c36_every_canonical_1_fixture_still_reads_as_version_1() {
    let folder = dir("canonical");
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
        assert!(
            !text.contains("(curvyo change_safe_z")
                && !text.contains("(curvyo stock_centre")
                && !text.contains("(curvyo home)"),
            "{name}: canonical 1 carries no extension"
        );
        assert_eq!(version_or_words(&text), Ok(1), "{name}");
        count += 1;
    }
    assert!(
        count >= 5,
        "the old canonical 1 fixtures are there: {count}"
    );
}

// S1b-C33: the config holds change height and spin-up; the defaults (30 and 3) are not written.
fn config_bytes(config: &MachineConfig) -> String {
    let mut s = serde_json::to_string_pretty(config).unwrap();
    s.push('\n');
    s
}

fn spindle_of(json: &str) -> Value {
    let v: Value = serde_json::from_str(json).unwrap();
    v["spindle"].clone()
}

// S1b-C33: a config with 45 mm and 7 s reads and writes both fields without loss.
#[test]
fn s1b_c33_change_height_and_spin_up_round_trip_without_loss() {
    // The probe block is written always (a documented rule); the two new keys follow it.
    let text = r#"{
  "format": 1,
  "spindle": {
    "dialect": "mill-grbl",
    "probe": {
      "on": false,
      "plate_mm": 10.0,
      "feed_mm_min": 50.0,
      "distance_mm": 25.0
    },
    "change_height_mm": 45.0,
    "spin_up_s": 7.0
  }
}
"#;
    let config: MachineConfig = serde_json::from_str(text).expect("the fields read");
    let written = config_bytes(&config);
    assert_eq!(written, text, "the stored bytes come back unchanged");
    let spindle = spindle_of(&written);
    assert_eq!(spindle["change_height_mm"], 45.0);
    assert_eq!(spindle["spin_up_s"], 7.0);
}

// S1b-C33: the defaults are not written: a config without the fields keeps its bytes, so the
// config format stays 1 and the unreleased file gains nothing it did not have.
#[test]
fn s1b_c33_default_change_height_and_spin_up_are_left_out() {
    let text = r#"{
  "format": 1,
  "spindle": {
    "dialect": "mill-grbl",
    "probe": {
      "on": false,
      "plate_mm": 10.0,
      "feed_mm_min": 50.0,
      "distance_mm": 25.0
    }
  }
}
"#;
    let config: MachineConfig = serde_json::from_str(text).unwrap();
    let written = config_bytes(&config);
    assert_eq!(written, text);
    let spindle = spindle_of(&written);
    assert!(spindle.get("change_height_mm").is_none(), "{spindle}");
    assert!(spindle.get("spin_up_s").is_none(), "{spindle}");
    let v: Value = serde_json::from_str(&written).unwrap();
    assert_eq!(v["format"], 1, "the format number stays 1");
}

// S1b-C33: an explicit default is also left out when written (it equals the default, not a value).
#[test]
fn s1b_c33_an_explicit_default_is_not_written_back() {
    let text = r#"{
  "format": 1,
  "spindle": {
    "dialect": "mill-grbl",
    "change_height_mm": 30.0,
    "spin_up_s": 3.0
  }
}
"#;
    let config: MachineConfig = serde_json::from_str(text).unwrap();
    let spindle = spindle_of(&config_bytes(&config));
    assert!(
        spindle.get("change_height_mm").is_none() && spindle.get("spin_up_s").is_none(),
        "the defaults are omitted: {spindle}"
    );
}

// S1b-C33: the existing format-1 goldens keep their bytes (none of them carries the new fields).
#[test]
fn s1b_c33_the_existing_format_1_goldens_keep_their_bytes() {
    for name in [
        "config_v1.json",
        "config_v1_laser_marker.json",
        "config_v1_empty.json",
        "config_v1_stock.json",
    ] {
        let text = std::fs::read_to_string(dir("config").join(name)).unwrap();
        let config: MachineConfig = serde_json::from_str(&text).unwrap();
        assert_eq!(config_bytes(&config), text, "{name}");
    }
}

// S1b-C33: the laser section is unchanged: no change height or spin-up key appears in it.
#[test]
fn s1b_c33_the_laser_section_gets_no_change_height_or_spin_up() {
    let text = std::fs::read_to_string(dir("config").join("config_v1_laser_marker.json")).unwrap();
    let v: Value = serde_json::from_str(&text).unwrap();
    let laser = v["laser"].to_string();
    assert!(!laser.contains("change_height_mm") && !laser.contains("spin_up_s"));
}
