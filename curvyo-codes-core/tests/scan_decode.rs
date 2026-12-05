//! The decoder test of `specs/0170-qr-studio` criteria 52, 53 and 59 (ADR 0108 amendment A4, A9): the
//! 12 codes in `fixtures/scan/must_pass/` read back exactly, the 12 in `must_fail/` do not pass every
//! check (each file names which one fails), and every file of the two regression folders keeps its
//! recorded verdict. The decoder's version is the `Cargo.lock` entry.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::path::{Path, PathBuf};

use curvyo_codes_core::scan::{Conditions, DECODER, Ink, ScanRequest, Verdict, run, scene_of};
use curvyo_document_core::{Color, Length};
use curvyo_extension_core::ParamValue;
use serde_json::Value;
use support::{generate_from, params, record_of, text};

/// One fixture file.
pub struct Case {
    pub path: PathBuf,
    pub doc: Value,
}

pub fn fixtures(group: &str) -> Vec<Case> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/scan")
        .join(group);
    let mut cases: Vec<Case> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .map(|e| Case {
            doc: serde_json::from_str(&std::fs::read_to_string(e.path()).unwrap()).unwrap(),
            path: e.path(),
        })
        .collect();
    cases.sort_by(|a, b| a.path.cmp(&b.path));
    cases
}

pub fn colour(hex: &str) -> Color {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap();
    Color {
        r: u8::try_from(n >> 16 & 255).unwrap(),
        g: u8::try_from(n >> 8 & 255).unwrap(),
        b: u8::try_from(n & 255).unwrap(),
    }
}

/// `choice:dot`, `pct:85`, `on:true`, `count:0`, `mm:0.4` or `rgb:#fff6c8` as a value.
pub fn value(spec: &str) -> ParamValue {
    let (kind, rest) = spec.split_once(':').unwrap();
    match kind {
        "choice" => ParamValue::Choice(rest.to_owned()),
        "pct" => ParamValue::Percent(rest.parse().unwrap()),
        "on" => ParamValue::Switch(rest == "true"),
        "count" => ParamValue::Count(rest.parse().unwrap()),
        "mm" => ParamValue::Length(Length::from_mm(rest.parse().unwrap())),
        "rgb" => ParamValue::Colour(colour(rest)),
        other => panic!("unknown kind {other}"),
    }
}

/// The request a fixture describes.
pub fn request_of(doc: &Value) -> ScanRequest {
    let content = doc["content"].as_str().unwrap();
    let mut overrides = vec![("content", text(content))];
    let set: Vec<(String, ParamValue)> = doc["set"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), value(v.as_str().unwrap())))
        .collect();
    for (key, v) in &set {
        overrides.push((key.as_str(), v.clone()));
    }
    let generated = generate_from(&params(&overrides), None);
    assert!(!generated.parts.is_empty(), "{:?}", generated.warnings);
    let ground = doc["ground"].as_str().map_or(Color::WHITE, colour);
    let ink = Ink::Solid(colour(doc["ink"].as_str().unwrap()));
    let scene = scene_of(&record_of(&generated), &ink, ground).unwrap();
    ScanRequest {
        scene,
        expected: content.to_owned(),
        conditions: serde_json::from_value(doc["conditions"].clone()).unwrap(),
    }
}

fn check(case: &Case) {
    let name = case.path.display();
    let report = run(&request_of(&case.doc));
    let want = case.doc["decoder"].as_str().unwrap();
    let got = match report.verdict {
        Verdict::Match => "match",
        Verdict::Other { .. } => "other",
        Verdict::Nothing => "nothing",
    };
    if want != "any" {
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn twelve_codes_that_must_pass_are_read_back_exactly() {
    let cases = fixtures("must_pass");
    assert_eq!(cases.len(), 12);
    for case in &cases {
        check(case);
    }
}

#[test]
fn twelve_codes_that_must_fail_fail_the_check_their_file_names() {
    let cases = fixtures("must_fail");
    assert_eq!(cases.len(), 12);
    for case in &cases {
        let decoder = case.doc["decoder"].as_str().unwrap();
        let has_static = case.doc.get("static").is_some();
        assert!(
            decoder != "match" || has_static,
            "{}: a must-fail case that the decoder passes names the static check that fails",
            case.path.display()
        );
        check(case);
    }
}

#[test]
fn the_regression_folders_keep_their_recorded_verdicts() {
    for group in ["false_positive", "false_negative"] {
        for case in fixtures(group) {
            check(&case);
        }
    }
}

#[test]
fn the_report_names_the_decoder_and_it_is_the_locked_version() {
    let lock = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../Cargo.lock"))
        .unwrap();
    let at = lock.find("name = \"rqrr\"").unwrap();
    let version = lock[at..].lines().nth(1).unwrap();
    assert_eq!(
        DECODER,
        format!(
            "rqrr {}",
            version.trim_start_matches("version = ").trim_matches('"')
        )
    );
    let case = &fixtures("must_pass")[0];
    assert_eq!(run(&request_of(&case.doc)).decoder, DECODER);
}

#[test]
fn a_code_read_as_other_bytes_is_not_a_pass() {
    let case = &fixtures("must_pass")[0];
    let mut request = request_of(&case.doc);
    request.expected = "https://example.com/another".to_owned();
    let report = run(&request);
    assert!(
        matches!(report.verdict, Verdict::Other { ref bytes } if bytes == b"https://example.com/scan-check")
    );
}

#[test]
fn the_same_request_gives_the_same_report_every_time() {
    for case in fixtures("must_pass") {
        let request = request_of(&case.doc);
        assert_eq!(run(&request), run(&request), "{}", case.path.display());
    }
}

#[test]
fn conditions_come_back_within_their_limits() {
    let case = &fixtures("must_pass")[0];
    let mut request = request_of(&case.doc);
    request.conditions = Conditions {
        rotation: 900,
        blur: -3,
        downsample: 17,
        ..Conditions::default()
    };
    let report = run(&request);
    assert_eq!(report.conditions.rotation, 180);
    assert_eq!(report.conditions.blur, 0);
    assert_eq!(report.conditions.downsample, 0);
    assert_eq!(report.pixels_per_module, 10);
}
