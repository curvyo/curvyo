//! Features `laser.program_lines` and `cnc.program_lines` (ADR dqvc and hg07;
//! `specs/3q0n-machine-setup-and-jog` criterion S3-C7): the profile copy's `program_header` and
//! `program_footer`. The goldens read back and save unchanged, a build that does not know a
//! feature opens them read-only, and a copy without lines lists no feature (an older project
//! opens unchanged). `CURVYO_WRITE_FIXTURES=1` rewrites the goldens.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{
    Document, DocumentSize, FixtureParams, NewOutputPage, SaveError, pack, unpack,
};
use serde_json::{Value, json};

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn read_or_write(name: &str, build: impl Fn() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), build()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

fn params(value: &Value) -> FixtureParams {
    serde_json::from_value(value.clone()).unwrap()
}

fn page(d: &Document, process: &str, profile: &FixtureParams) {
    d.add_output_page(NewOutputPage {
        process,
        label: "Page",
        profile: Some(profile),
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap();
}

fn laser_copy(lines: &Value) -> FixtureParams {
    let mut copy = json!({
        "id": "6f1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b5c", "name": "Ortur LM3", "origin": "bottom_left",
        "max_feed_mm_per_min": 6000, "max_power": 1000, "laser_mode": true, "motorised_z": false,
        "air_assist": false, "output_format": "grbl",
    });
    for (key, value) in lines.as_object().unwrap() {
        copy[key] = value.clone();
    }
    params(&copy)
}

fn cnc_copy(lines: &Value) -> FixtureParams {
    let mut copy = json!({
        "id": "generic-grbl-router", "name": "Generic GRBL router", "output_format": "grbl",
        "work_width_mm": 300.0, "work_height_mm": 300.0, "z_travel_mm": 60.0,
    });
    for (key, value) in lines.as_object().unwrap() {
        copy[key] = value.clone();
    }
    params(&copy)
}

fn laser_bytes() -> Vec<u8> {
    let d = Document::new(1);
    page(
        &d,
        "curvyo.laser",
        &laser_copy(&json!({ "program_header": ["G54", "M8"], "program_footer": ["M9"] })),
    );
    pack(&d, "0.1.0").unwrap()
}

fn cnc_bytes() -> Vec<u8> {
    let d = Document::new(1);
    page(
        &d,
        "curvyo.cnc",
        &cnc_copy(&json!({ "program_footer": ["M9", "G0 X0 Y0"] })),
    );
    pack(&d, "0.1.0").unwrap()
}

fn open_unchanged(bytes: &[u8]) -> Document {
    let opened = unpack(2, bytes).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let saved = pack(&opened, "0.1.0").unwrap();
    let again = unpack(2, &saved).unwrap();
    for (a, b) in opened.manufacturings().iter().zip(again.manufacturings()) {
        assert_eq!(a.profile, b.profile, "saved back unchanged");
    }
    opened
}

fn an_older_build_opens_it_read_only(name: &str, feature: &str) {
    let bytes = std::fs::read(fixture_path(name)).unwrap();
    let d = unpack(3, &as_older_build_sees_it(&bytes, feature)).unwrap();
    assert_eq!(d.read_only_notice().unwrap().feature, feature);
    assert_eq!(
        pack(&d, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: feature.into()
        })
    );
}

/// S3-C7: the laser golden lists only `laser.program_lines` at level readonly, keeps the lines
/// and opens read-only for a build that does not know the feature.
#[test]
fn s3_c07_the_laser_golden_keeps_the_lines_and_an_older_build_opens_it_read_only() {
    let bytes = read_or_write("laser_program_lines_v1.curvyo", laser_bytes);
    let features = features_of(&bytes);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["laser.program_lines"]
    );
    assert_eq!(features["laser.program_lines"]["level"], "readonly");
    let d = open_unchanged(&bytes);
    let copy = d.manufacturings()[0].profile.clone().unwrap();
    assert_eq!(copy["program_header"], json!(["G54", "M8"]));
    assert_eq!(copy["program_footer"], json!(["M9"]));
    an_older_build_opens_it_read_only("laser_program_lines_v1.curvyo", "laser.program_lines");
}

/// S3-C7: the same for the CNC feature, with a footer only.
#[test]
fn s3_c07_the_cnc_golden_keeps_the_lines_and_an_older_build_opens_it_read_only() {
    let bytes = read_or_write("cnc_program_lines_v1.curvyo", cnc_bytes);
    let features = features_of(&bytes);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["cnc.program_lines"]
    );
    assert_eq!(features["cnc.program_lines"]["level"], "readonly");
    let d = open_unchanged(&bytes);
    assert_eq!(
        d.manufacturings()[0].profile.clone().unwrap()["program_footer"],
        json!(["M9", "G0 X0 Y0"])
    );
    an_older_build_opens_it_read_only("cnc_program_lines_v1.curvyo", "cnc.program_lines");
}

/// S3-C7: a page without lines, or with empty lists, lists no feature, so a project from before
/// opens and saves for every build.
#[test]
fn s3_c07_a_copy_without_lines_lists_no_feature() {
    let d = Document::new(1);
    page(&d, "curvyo.laser", &laser_copy(&json!({})));
    page(
        &d,
        "curvyo.cnc",
        &cnc_copy(&json!({ "program_header": [] })),
    );
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
}
