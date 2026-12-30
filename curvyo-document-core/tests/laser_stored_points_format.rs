//! Feature `laser.stored_points` (ADR dqvc and `specs/0140-laser-positioning` `adrs.md` P4,
//! criterion 15): the laser page's list of reference points. The golden reads back and saves
//! unchanged, a build that does not know the feature opens it normally (level optional, saving
//! stays on) and keeps the register, and a page without points, or whose last point was deleted,
//! lists no feature. `CURVYO_WRITE_FIXTURES=1` rewrites the golden.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{
    ADD_PAGE_POINT_COMMIT_LABEL, DELETE_PAGE_POINT_COMMIT_LABEL, Document, DocumentSize,
    FixtureParams, LASER_REFERENCE_POINTS_KEY, NewOutputPage, pack, unpack,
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

fn points() -> Value {
    json!([
        { "name": "Corner jig", "at_um": [12_500, 30_000] },
        { "name": "Zero", "at_um": [0, 0] },
    ])
}

fn points_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let id = page(&d);
    d.set_process_register(
        id,
        "reference_points",
        Some(&points()),
        ADD_PAGE_POINT_COMMIT_LABEL,
    )
    .unwrap();
    pack(&d, "0.1.0").unwrap()
}

fn register(d: &Document) -> Option<Value> {
    d.manufacturings()[0]
        .process_values
        .get(LASER_REFERENCE_POINTS_KEY)
        .cloned()
}

/// C15: the golden lists only `laser.stored_points` at level optional, keeps the list and saves
/// it back unchanged.
#[test]
fn c15_the_golden_lists_the_feature_at_level_optional_and_keeps_the_points() {
    let bytes = read_or_write("laser_stored_points_v1.curvyo", points_bytes);
    let features = features_of(&bytes);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["laser.stored_points"]
    );
    assert_eq!(features["laser.stored_points"]["level"], "optional");
    let opened = unpack(2, &bytes).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let again = unpack(3, &pack(&opened, "0.1.0").unwrap()).unwrap();
    assert_eq!(register(&opened), Some(points()));
    assert_eq!(register(&again), register(&opened));
}

/// C15: a build that does not know the feature opens the file normally, can save it, and the
/// list stays in the saved file.
#[test]
fn c15_an_older_build_opens_it_saves_it_and_keeps_the_points() {
    let bytes = read_or_write("laser_stored_points_v1.curvyo", points_bytes);
    let d = unpack(3, &as_older_build_sees_it(&bytes, "laser.stored_points")).unwrap();
    assert!(
        d.read_only_notice().is_none(),
        "level optional: saving stays on"
    );
    let again = unpack(4, &pack(&d, "0.1.0").expect("an older build saves")).unwrap();
    assert_eq!(register(&again), Some(points()), "the list is kept");
}

/// C15: the key removed (a file from before) opens as a page without points.
#[test]
fn c15_a_page_without_the_register_lists_no_feature() {
    let d = Document::new(1);
    page(&d);
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
    assert_eq!(register(&d), None);
}

/// C15: deleting the last point removes the key, so the emptied page lists no feature again.
#[test]
fn c15_removing_the_last_point_removes_the_key_and_the_feature() {
    let d = Document::new(1);
    let id = page(&d);
    d.set_process_register(
        id,
        "reference_points",
        Some(&points()),
        ADD_PAGE_POINT_COMMIT_LABEL,
    )
    .unwrap();
    assert!(!features_of(&pack(&d, "0.1.0").unwrap()).is_null());
    d.set_process_register(id, "reference_points", None, DELETE_PAGE_POINT_COMMIT_LABEL)
        .unwrap();
    assert_eq!(register(&d), None);
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
}
