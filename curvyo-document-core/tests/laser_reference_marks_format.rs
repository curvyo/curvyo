//! Feature `laser.reference_marks` (ADR dqvc and `specs/x0k2-continue-job` adrs X14, criterion 37):
//! the laser page's Reference marks register. The golden reads back and saves unchanged, a build
//! that does not know the feature opens it normally (level optional, saving stays on) and keeps
//! the register, and a page without the register lists no feature. `CURVYO_WRITE_FIXTURES=1`
//! rewrites the golden.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{
    Document, DocumentSize, FixtureParams, LASER_REFERENCE_MARKS_KEY, NewOutputPage,
    REFERENCE_MARKS_ON_COMMIT_LABEL, pack, unpack,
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

fn laser_copy() -> FixtureParams {
    serde_json::from_value(json!({
        "id": "6f1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b5c", "name": "Ortur LM3", "origin": "bottom_left",
        "max_feed_mm_per_min": 6000, "max_power": 1000, "laser_mode": true, "motorised_z": false,
        "air_assist": false, "output_format": "grbl",
    }))
    .unwrap()
}

fn page(d: &Document) -> curvyo_document_core::NodeId {
    d.add_output_page(NewOutputPage {
        process: "curvyo.laser",
        label: "Page",
        profile: Some(&laser_copy()),
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap()
    .kind
    .manufacturing()
    .unwrap()
}

fn marks_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let id = page(&d);
    let moved = json!({ "on": true, "at_um": [[10_000, 290_000], [390_000, 10_000]] });
    d.set_process_register(
        id,
        "reference_marks",
        Some(&moved),
        REFERENCE_MARKS_ON_COMMIT_LABEL,
    )
    .unwrap();
    pack(&d, "0.1.0").unwrap()
}

/// C37: the golden lists only `laser.reference_marks` at level optional, keeps the register and
/// saves it back unchanged.
#[test]
fn c37_the_golden_lists_the_feature_at_level_optional_and_keeps_the_register() {
    let bytes = read_or_write("laser_reference_marks_v1.curvyo", marks_bytes);
    let features = features_of(&bytes);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["laser.reference_marks"]
    );
    assert_eq!(features["laser.reference_marks"]["level"], "optional");
    let opened = unpack(2, &bytes).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let saved = pack(&opened, "0.1.0").unwrap();
    let again = unpack(2, &saved).unwrap();
    let register = |d: &Document| -> Value {
        d.manufacturings()[0]
            .process_values
            .get(LASER_REFERENCE_MARKS_KEY)
            .cloned()
            .unwrap()
    };
    assert_eq!(register(&opened), register(&again));
    assert_eq!(register(&opened)["at_um"][0], json!([10_000, 290_000]));
}

/// C37: a build that does not know the feature (an entry one version above) opens the file
/// normally, can save it, and the register stays in the saved file.
#[test]
fn c37_an_older_build_opens_it_saves_it_and_keeps_the_register() {
    let bytes = read_or_write("laser_reference_marks_v1.curvyo", marks_bytes);
    let d = unpack(3, &as_older_build_sees_it(&bytes, "laser.reference_marks")).unwrap();
    assert!(
        d.read_only_notice().is_none(),
        "level optional: saving stays on"
    );
    let saved = pack(&d, "0.1.0").expect("an older build saves");
    let again = unpack(4, &saved).unwrap();
    assert!(
        again.manufacturings()[0]
            .process_values
            .contains_key(LASER_REFERENCE_MARKS_KEY),
        "the register is kept"
    );
}

/// C37: a page without the register lists no feature, so a project from before opens for every
/// build.
#[test]
fn c37_a_page_without_the_register_lists_no_feature() {
    let d = Document::new(1);
    page(&d);
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
}
