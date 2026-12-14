#![allow(
    clippy::assert_is_empty,
    clippy::unwrap_used,
    clippy::expect_used,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 3, S3-C7 at the project file: the features
//! `laser.program_lines` and `cnc.program_lines` are listed only while a page copy holds lines, an
//! older build opens the file read-only and cannot save it, an older project opens unchanged and
//! the container `format_version` is untouched. Written from the specification and ADR hg07
//! before the implementation's tests were read (playbook: tester).

use std::io::{Cursor, Read};

use curvyo_document_core::{
    Document, DocumentSize, FixtureParams, NewOutputPage, SaveError, pack, unpack,
};
use serde_json::{Value, json};

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

fn params(v: &Value) -> FixtureParams {
    serde_json::from_value(v.clone()).unwrap()
}

fn laser(extra: &Value) -> FixtureParams {
    let mut c = json!({
        "id": "6f1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b5c", "name": "Ortur LM3", "origin": "bottom_left",
        "max_feed_mm_per_min": 6000, "max_power": 1000, "laser_mode": true, "motorised_z": false,
        "air_assist": false, "output_format": "grbl",
    });
    for (k, v) in extra.as_object().unwrap() {
        c[k] = v.clone();
    }
    params(&c)
}

fn cnc(extra: &Value) -> FixtureParams {
    let mut c = json!({ "id": "6f1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b5d", "name": "Router" });
    for (k, v) in extra.as_object().unwrap() {
        c[k] = v.clone();
    }
    params(&c)
}

fn bytes(process: &'static str, copy: &FixtureParams) -> Vec<u8> {
    let d = Document::new(1);
    d.add_output_page(NewOutputPage {
        process,
        label: "Page",
        profile: Some(copy),
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap();
    pack(&d, "0.1.0").unwrap()
}

fn manifest(bytes: &[u8]) -> Value {
    let mut a = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut t = String::new();
    a.by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut t)
        .unwrap();
    serde_json::from_str(&t).unwrap()
}

fn keys(f: &Value) -> Vec<String> {
    f.as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

#[test]
fn s3_c7_the_features_are_listed_only_while_lines_are_held() {
    // nothing held: no feature, for an absent key and for empty lists
    for extra in [
        json!({}),
        json!({"program_header": [], "program_footer": []}),
    ] {
        assert!(keys(&features_of(&bytes("curvyo.laser", &laser(&extra)))).is_empty());
        assert!(keys(&features_of(&bytes("curvyo.cnc", &cnc(&extra)))).is_empty());
    }
    // either list alone, or both
    for extra in [
        json!({"program_header": ["G54"]}),
        json!({"program_footer": ["M9"]}),
        json!({"program_header": ["G54"], "program_footer": ["M9"]}),
        json!({"program_header": [""]}),
    ] {
        let f = features_of(&bytes("curvyo.laser", &laser(&extra)));
        assert_eq!(keys(&f), ["laser.program_lines"], "{extra}");
        assert_eq!(f["laser.program_lines"]["level"], "readonly");
        assert_eq!(f["laser.program_lines"]["v"], 1);
        let f = features_of(&bytes("curvyo.cnc", &cnc(&extra)));
        assert_eq!(keys(&f), ["cnc.program_lines"], "{extra}");
        assert_eq!(f["cnc.program_lines"]["level"], "readonly");
        assert_eq!(f["cnc.program_lines"]["v"], 1);
    }
}

#[test]
fn s3_c7_format_version_is_untouched_and_an_older_project_opens_unchanged() {
    let plain = bytes("curvyo.laser", &laser(&json!({})));
    let with = bytes("curvyo.laser", &laser(&json!({"program_header": ["G54"]})));
    let with_cnc = bytes("curvyo.cnc", &cnc(&json!({"program_footer": ["M9"]})));
    let v = manifest(&plain)["format_version"].clone();
    assert!(v.is_u64());
    assert_eq!(
        manifest(&with)["format_version"],
        v,
        "laser lines do not bump it"
    );
    assert_eq!(
        manifest(&with_cnc)["format_version"],
        v,
        "cnc lines do not bump it"
    );
    // an older project (no lines) opens, writes back without any feature and keeps its copy
    let d = unpack(2, &plain).unwrap();
    assert!(d.read_only_notice().is_none());
    assert_eq!(d.own_step_count(), 0);
    let saved = pack(&d, "0.1.0").unwrap();
    assert!(keys(&features_of(&saved)).is_empty());
    assert_eq!(
        d.manufacturings()[0].profile,
        unpack(3, &saved).unwrap().manufacturings()[0].profile
    );
}

#[test]
fn s3_c7_an_older_build_opens_a_file_with_lines_read_only_and_cannot_save_it() {
    for (process, copy, feature) in [
        (
            "curvyo.laser",
            laser(&json!({"program_header": ["G54"], "program_footer": ["M9"]})),
            "laser.program_lines",
        ),
        (
            "curvyo.cnc",
            cnc(&json!({"program_header": ["G54"], "program_footer": ["M9"]})),
            "cnc.program_lines",
        ),
    ] {
        let b = bytes(process, &copy);
        let known = unpack(1, &b).unwrap();
        assert!(
            known.read_only_notice().is_none(),
            "this build knows {feature}"
        );
        // and the lines survive an open and a save of this build
        let again = unpack(2, &pack(&known, "0.1.0").unwrap()).unwrap();
        assert_eq!(
            known.manufacturings()[0].profile,
            again.manufacturings()[0].profile
        );
        // a build that does not know the feature
        let older = unpack(3, &as_older_build_sees_it(&b, feature)).unwrap();
        assert_eq!(older.read_only_notice().unwrap().feature, feature);
        assert_eq!(
            older.manufacturings()[0].profile,
            known.manufacturings()[0].profile,
            "shown as stored"
        );
        assert_eq!(
            pack(&older, "0.1.0"),
            Err(SaveError::ReadOnlyNewer {
                feature: feature.into()
            })
        );
    }
}
