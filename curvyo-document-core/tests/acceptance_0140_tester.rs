//! Independent acceptance tests for `specs/0140-laser-positioning` criterion 15 at the document
//! model: the page's stored points are a format feature `laser.stored_points` at version 1 and
//! level optional, never a new `format_version`; a file without points carries no feature; the
//! points survive a save and reopen. Written from the specification.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Cursor, Read};

use curvyo_document_core::{
    ADD_PAGE_POINT_COMMIT_LABEL, Document, DocumentSize, FixtureParams, LASER_REFERENCE_POINTS_KEY,
    NewOutputPage, pack, unpack,
};
use serde_json::{Value, json};
use zip::ZipArchive;

fn laser_copy() -> FixtureParams {
    serde_json::from_value(json!({
        "id": "6f1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b5c", "name": "Ortur LM3", "origin": "bottom_left",
        "max_feed_mm_per_min": 6000, "max_power": 1000, "laser_mode": true, "motorised_z": false,
        "air_assist": false, "output_format": "grbl",
    }))
    .unwrap()
}

fn document(points: Option<Value>) -> Document {
    let d = Document::new(1);
    let page = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Page",
            profile: Some(&laser_copy()),
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap()
        .kind
        .manufacturing()
        .unwrap();
    if let Some(points) = points {
        d.set_process_register(
            page,
            "reference_points",
            Some(&points),
            ADD_PAGE_POINT_COMMIT_LABEL,
        )
        .unwrap();
    }
    d
}

fn manifest(bytes: &[u8]) -> Value {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn points() -> Value {
    json!([
        { "name": "Corner jig", "at_um": [12_500, 30_000] },
        { "name": "Zero", "at_um": [0, 0] },
    ])
}

#[test]
fn c15_stored_points_list_the_feature_at_version_1_level_optional() {
    let m = manifest(&pack(&document(Some(points())), "0.1.0").unwrap());
    let entry = &m["features"]["laser.stored_points"];
    assert_eq!(entry["v"], 1, "{m}");
    assert_eq!(entry["level"], "optional", "{m}");
    assert_eq!(
        m["features"].as_object().unwrap().len(),
        1,
        "only this feature: {m}"
    );
}

#[test]
fn c15_the_format_version_is_the_same_with_and_without_points() {
    let with = manifest(&pack(&document(Some(points())), "0.1.0").unwrap());
    let without = manifest(&pack(&document(None), "0.1.0").unwrap());
    assert!(with.get("format_version").is_some(), "{with}");
    assert_eq!(with["format_version"], without["format_version"]);
}

#[test]
fn c15_a_file_without_points_carries_no_feature_and_opens_with_none() {
    let bytes = pack(&document(None), "0.1.0").unwrap();
    let m = manifest(&bytes);
    assert!(
        m.get("features")
            .is_none_or(|f| f.is_null() || f.as_object().is_some_and(serde_json::Map::is_empty)),
        "{m}"
    );
    let opened = unpack(2, &bytes).unwrap();
    assert!(
        !opened.manufacturings()[0]
            .process_values
            .contains_key(LASER_REFERENCE_POINTS_KEY)
    );
}

#[test]
fn c15_points_round_trip_through_save_and_reopen_in_order_with_names_and_positions() {
    let bytes = pack(&document(Some(points())), "0.1.0").unwrap();
    let opened = unpack(2, &bytes).unwrap();
    assert_eq!(
        opened.manufacturings()[0].process_values[LASER_REFERENCE_POINTS_KEY],
        points()
    );
    // And again: a second save is the same data.
    let again = unpack(3, &pack(&opened, "0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings()[0].process_values[LASER_REFERENCE_POINTS_KEY],
        points()
    );
}

#[test]
fn c15_the_golden_file_of_the_feature_opens_and_lists_the_feature() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/laser_stored_points_v1.curvyo");
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(
        manifest(&bytes)["features"]["laser.stored_points"]["level"],
        "optional"
    );
    let opened = unpack(2, &bytes).unwrap();
    assert!(
        opened.manufacturings()[0]
            .process_values
            .contains_key(LASER_REFERENCE_POINTS_KEY)
    );
}
