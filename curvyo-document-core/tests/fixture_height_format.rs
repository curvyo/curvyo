//! Feature `cnc.fixture_height` (ADR dqvc and eaet; `specs/3q0n-machine-setup-and-jog` S15-C1): a
//! CNC page's fixture holding `x.curvyo.cnc.fixture_height` and the page's Raise over fixtures
//! register. The golden reads back and saves unchanged, a build that does not know the feature
//! opens it read-only, and a page whose fixtures have no height lists no feature. A laser page's
//! fixtures never list it (S15-C3). `CURVYO_WRITE_FIXTURES=1` rewrites the golden.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{
    CNC_FIXTURE_HEIGHT_KEY, CNC_RAISE_OVER_FIXTURES_KEY, Document, DocumentSize, FixtureAdd,
    FixtureParams, NewFixture, NewOutputPage, NodeId, SaveError, pack, unpack,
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

fn params(extra: Option<Value>) -> FixtureParams {
    let mut p: FixtureParams =
        serde_json::from_value(json!({ "width_mm": 30.0, "height_mm": 12.0 })).unwrap();
    if let Some(height) = extra {
        p.insert(CNC_FIXTURE_HEIGHT_KEY.to_owned(), height);
    }
    p
}

/// A page of `process` with a clamp whose parameter values are `params`.
fn document(process: &str, params: &FixtureParams) -> (Document, NodeId) {
    let d = Document::new(1);
    let profile: FixtureParams = serde_json::from_value(json!({
        "id": "generic-grbl-router", "name": "Generic GRBL router", "output_format": "grbl",
        "work_width_mm": 300.0, "work_height_mm": 300.0, "z_travel_mm": 60.0,
    }))
    .unwrap();
    let page = d
        .add_output_page(NewOutputPage {
            process,
            label: "Page",
            profile: Some(&profile),
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap()
        .kind
        .manufacturing()
        .unwrap();
    d.add_fixture(
        page,
        &NewFixture {
            add: FixtureAdd::Clamp,
            kind: "curvyo.laser/clamp",
            label: "Clamp",
            params,
            matrix: None,
        },
    )
    .unwrap();
    (d, page)
}

fn bytes() -> Vec<u8> {
    let (d, page) = document(
        "curvyo.cnc",
        &params(Some(json!({ "mm": 20.0, "origin": "typed" }))),
    );
    d.set_process_register(
        page,
        "raise_over_fixtures",
        Some(&json!(false)),
        "Raise over fixtures",
    )
    .unwrap();
    pack(&d, "0.1.0").unwrap()
}

#[test]
fn s15_c01_the_golden_keeps_the_height_and_an_older_build_opens_it_read_only() {
    let name = "cnc_fixture_height_v1.curvyo";
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), bytes()).unwrap();
    }
    let golden = std::fs::read(fixture_path(name)).unwrap();
    let features = features_of(&golden);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["cnc.fixture_height"]
    );
    assert_eq!(features["cnc.fixture_height"]["level"], "readonly");
    assert_eq!(features["cnc.fixture_height"]["v"], 1);
    let opened = unpack(2, &golden).unwrap();
    assert_eq!(opened.own_step_count(), 0, "opening writes no step");
    let m = &opened.manufacturings()[0];
    assert_eq!(
        m.fixtures[0].params[CNC_FIXTURE_HEIGHT_KEY],
        json!({ "mm": 20.0, "origin": "typed" })
    );
    assert_eq!(m.process_values[CNC_RAISE_OVER_FIXTURES_KEY], json!(false));
    let again = unpack(2, &pack(&opened, "0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings()[0].fixtures[0].params,
        m.fixtures[0].params
    );
    let older = unpack(3, &as_older_build_sees_it(&golden, "cnc.fixture_height")).unwrap();
    assert_eq!(
        older.read_only_notice().unwrap().feature,
        "cnc.fixture_height"
    );
    assert_eq!(
        pack(&older, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: "cnc.fixture_height".into()
        })
    );
}

#[test]
fn s15_c01_a_page_whose_fixtures_have_no_height_lists_no_feature() {
    let (d, _) = document("curvyo.cnc", &params(None));
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
}

#[test]
fn s15_c03_a_laser_page_lists_no_height_feature() {
    let (d, _) = document(
        "curvyo.laser",
        &params(Some(json!({ "mm": 20.0, "origin": "typed" }))),
    );
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
}
