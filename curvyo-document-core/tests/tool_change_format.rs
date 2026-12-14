//! Feature `cnc.tool_change` (ADR dqvc and 5r7c; `specs/3q0n-machine-setup-and-jog` S7-C1): the
//! profile copy's `change_setup`. The golden reads back and saves unchanged, a build that does
//! not know the feature opens it read-only, and a copy without a description lists no feature.
//! `CURVYO_WRITE_FIXTURES=1` rewrites the golden.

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

fn cnc_copy(extra: &Value) -> FixtureParams {
    let mut copy = json!({
        "id": "generic-grbl-router", "name": "Generic GRBL router", "output_format": "grbl",
        "work_width_mm": 300.0, "work_height_mm": 300.0, "z_travel_mm": 60.0,
    });
    for (key, value) in extra.as_object().unwrap() {
        copy[key] = value.clone();
    }
    serde_json::from_value(copy).unwrap()
}

fn page(d: &Document, copy: &FixtureParams) {
    d.add_output_page(NewOutputPage {
        process: "curvyo.cnc",
        label: "Page",
        profile: Some(copy),
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap();
}

fn setup() -> Value {
    json!({
        "scenario": "sensor", "safe_z_mm": -5.0, "change_at_mm": [-10.0, -10.0],
        "spin_down_s": 3.0, "at_mm": [-30.0, -40.0], "sensor_top_z_mm": -50.0,
        "probe_feed_mm_min": 50.0, "max_probe_travel_mm": 55.0, "route_mm": [[-60.0, -10.0]],
    })
}

fn bytes() -> Vec<u8> {
    let d = Document::new(1);
    page(&d, &cnc_copy(&json!({ "change_setup": setup() })));
    pack(&d, "0.1.0").unwrap()
}

#[test]
fn s7_c01_the_golden_keeps_the_description_and_an_older_build_opens_it_read_only() {
    let name = "cnc_tool_change_v1.curvyo";
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), bytes()).unwrap();
    }
    let golden = std::fs::read(fixture_path(name)).unwrap();
    let features = features_of(&golden);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["cnc.tool_change"]
    );
    assert_eq!(features["cnc.tool_change"]["level"], "readonly");
    assert_eq!(features["cnc.tool_change"]["v"], 1);
    let opened = unpack(2, &golden).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let again = unpack(2, &pack(&opened, "0.1.0").unwrap()).unwrap();
    assert_eq!(
        opened.manufacturings()[0].profile,
        again.manufacturings()[0].profile
    );
    assert_eq!(
        opened.manufacturings()[0].profile.clone().unwrap()["change_setup"],
        setup()
    );
    let older = unpack(3, &as_older_build_sees_it(&golden, "cnc.tool_change")).unwrap();
    assert_eq!(older.read_only_notice().unwrap().feature, "cnc.tool_change");
    assert_eq!(
        pack(&older, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: "cnc.tool_change".into()
        })
    );
}

#[test]
fn s7_c01_a_copy_without_a_description_lists_no_feature() {
    let d = Document::new(1);
    page(&d, &cnc_copy(&json!({})));
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
}
