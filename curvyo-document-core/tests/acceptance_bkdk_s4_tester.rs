//! Tester's acceptance test of `specs/bkdk-canonical-machine-interface` S4-C8 for the project
//! file: the stored golden `laser_gcode_dialects_v1.curvyo` names the feature at level readonly,
//! an older reading (the feature unknown) opens it view-only and cannot save, so the job is never
//! exported as GRBL by it. Written from specification.md before the implementation was read.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{SaveError, pack, unpack};

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

fn golden() -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/laser_gcode_dialects_v1.curvyo"),
    )
    .unwrap()
}

#[test]
fn s4_c8_the_project_golden_names_the_feature_readonly() {
    let features = features_of(&golden());
    assert_eq!(features["laser.gcode_dialects"]["level"], "readonly");
    assert_eq!(features["laser.gcode_dialects"]["v"], 1);
}

#[test]
fn s4_c8_an_older_reading_is_view_only_and_refuses_to_save() {
    let older = unpack(
        9,
        &as_older_build_sees_it(&golden(), "laser.gcode_dialects"),
    )
    .unwrap();
    assert_eq!(
        older.read_only_notice().unwrap().feature,
        "laser.gcode_dialects"
    );
    assert!(matches!(
        pack(&older, "0.1.0"),
        Err(SaveError::ReadOnlyNewer { .. })
    ));
}

#[test]
fn s4_c8_the_project_format_version_is_not_raised() {
    // the manifest of a project that uses no dialect feature and the golden carry the same number
    let version = |bytes: &[u8]| {
        use std::io::Read;
        let mut a = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut t = String::new();
        a.by_name("manifest.json")
            .unwrap()
            .read_to_string(&mut t)
            .unwrap();
        serde_json::from_str::<serde_json::Value>(&t).unwrap()["format_version"].clone()
    };
    let plain = pack(&curvyo_document_core::Document::new(1), "0.1.0").unwrap();
    assert_eq!(version(&golden()), version(&plain));
}
