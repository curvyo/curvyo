//! Feature `cnc.tool_changer` (ADR dqvc and qyhc; `specs/3q0n-machine-setup-and-jog` S9-C1): the
//! profile copy's `changer`. The golden reads back and saves unchanged, a build that does not
//! know the feature opens it read-only, and a copy without a changer lists no feature.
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

fn changer() -> Value {
    json!({
        "path": "written",
        "pockets": [
            { "tool": 1, "at_mm": [-100.0, -20.0], "pick_z_mm": -30.0 },
            { "tool": 2, "at_mm": [-120.0, -20.0], "pick_z_mm": -30.0 },
        ],
        "drawbar_word": "M8", "drawbar_dwell_s": 1.5,
        "sensor_at_mm": [-30.0, -40.0], "sensor_top_z_mm": -50.0,
        "safe_z_mm": -5.0, "spin_down_s": 3.0, "probe_feed_mm_min": 50.0,
        "max_probe_travel_mm": 55.0, "route_mm": [[-60.0, -10.0]],
    })
}

fn bytes() -> Vec<u8> {
    let d = Document::new(1);
    page(&d, &cnc_copy(&json!({ "changer": changer() })));
    pack(&d, "0.1.0").unwrap()
}

#[test]
fn s9_c01_the_golden_keeps_the_changer_and_an_older_build_opens_it_read_only() {
    let name = "cnc_tool_changer_v1.curvyo";
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), bytes()).unwrap();
    }
    let golden = std::fs::read(fixture_path(name)).unwrap();
    let features = features_of(&golden);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["cnc.tool_changer"]
    );
    assert_eq!(features["cnc.tool_changer"]["level"], "readonly");
    assert_eq!(features["cnc.tool_changer"]["v"], 1);
    let opened = unpack(2, &golden).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let again = unpack(2, &pack(&opened, "0.1.0").unwrap()).unwrap();
    assert_eq!(
        opened.manufacturings()[0].profile,
        again.manufacturings()[0].profile
    );
    assert_eq!(
        opened.manufacturings()[0].profile.clone().unwrap()["changer"],
        changer()
    );
    let older = unpack(3, &as_older_build_sees_it(&golden, "cnc.tool_changer")).unwrap();
    assert_eq!(
        older.read_only_notice().unwrap().feature,
        "cnc.tool_changer"
    );
    assert_eq!(
        pack(&older, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: "cnc.tool_changer".into()
        })
    );
}

#[test]
fn s9_c01_a_copy_without_a_changer_lists_no_feature() {
    let d = Document::new(1);
    page(&d, &cnc_copy(&json!({})));
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
}
