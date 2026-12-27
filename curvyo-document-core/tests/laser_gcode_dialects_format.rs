//! Feature `laser.gcode_dialects` (ADR dqvc; `specs/bkdk-canonical-machine-interface` S4-C8): a
//! laser page's profile copy names the output format `smoothie`, `fluidnc` or `marlin`. The golden
//! reads back and saves unchanged, a build that does not know the feature opens it read-only (so
//! it never exports the job as GRBL), and the project's `format_version` is not raised. The laser
//! extension's reading of the value is tested in `curvyo-laser-core`
//! (`tests/gcode_dialects_bkdk_s4.rs`). `CURVYO_WRITE_FIXTURES=1` rewrites the golden.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{
    Document, DocumentSize, FixtureParams, NewOperation, NewOutputPage, SaveError, pack, unpack,
};
use serde_json::json;

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

const FEATURE: &str = "laser.gcode_dialects";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn copy(format: &str) -> FixtureParams {
    serde_json::from_value(json!({
        "id": "6f1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b5c",
        "name": "Ortur LM3",
        "origin": "bottom_left",
        "max_feed_mm_per_min": 6000,
        "max_power": 1000,
        "laser_mode": true,
        "motorised_z": false,
        "air_assist": true,
        "output_format": format,
    }))
    .unwrap()
}

/// One page per dialect, one cut each.
fn bytes_of(formats: &[&str]) -> Vec<u8> {
    let d = Document::new(1);
    for format in formats {
        let profile = copy(format);
        let m = d
            .add_output_page(NewOutputPage {
                process: "curvyo.laser",
                label: "Laser",
                profile: Some(&profile),
                work_area: DocumentSize::from_mm(400.0, 300.0),
            })
            .unwrap()
            .kind
            .manufacturing()
            .unwrap();
        let settings = json!({ "main": { "power_pct": 50.0, "speed_mm_min": 3000, "passes": 1 } });
        d.add_operation(
            m,
            &NewOperation {
                kind: "cut",
                name: "Cut 1",
                settings: Some(settings.as_object().unwrap()),
            },
            usize::MAX,
            &[],
        )
        .unwrap();
        d.set_start(m, "head_position").unwrap();
    }
    pack(&d, "0.1.0").unwrap()
}

fn golden() -> Vec<u8> {
    bytes_of(&["smoothie", "fluidnc", "marlin"])
}

fn read_golden() -> Vec<u8> {
    let name = "laser_gcode_dialects_v1.curvyo";
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), golden()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

/// The golden lists only this feature, at level readonly, keeps all three spellings and saves back
/// unchanged; opening writes no step.
#[test]
fn s4_c8_the_golden_lists_the_feature_and_saves_back_unchanged() {
    let bytes = read_golden();
    let features = features_of(&bytes);
    assert_eq!(
        features.as_object().unwrap().keys().collect::<Vec<_>>(),
        [FEATURE]
    );
    assert_eq!(features[FEATURE]["level"], "readonly");
    assert_eq!(features[FEATURE]["v"], 1);
    let opened = unpack(2, &bytes).unwrap();
    assert_eq!(opened.own_step_count(), 0);
    let again = unpack(3, &pack(&opened, "0.1.0").unwrap()).unwrap();
    let formats: Vec<_> = again
        .manufacturings()
        .iter()
        .map(|page| page.profile.clone().unwrap()["output_format"].clone())
        .collect();
    assert_eq!(
        formats,
        [json!("smoothie"), json!("fluidnc"), json!("marlin")]
    );
    for (a, b) in opened.manufacturings().iter().zip(again.manufacturings()) {
        assert_eq!(a.profile, b.profile, "saved back unchanged");
    }
}

/// S4-C8, steps 2 to 4 of `format-features.md`: a build that does not know the feature opens the
/// golden view-only, shows the pages as stored and refuses to save, so the job is never written as
/// GRBL by it.
#[test]
fn s4_c8_an_older_build_opens_it_read_only_and_cannot_save() {
    let bytes = read_golden();
    let d = unpack(3, &as_older_build_sees_it(&bytes, FEATURE)).unwrap();
    assert_eq!(d.read_only_notice().unwrap().feature, FEATURE);
    let known = unpack(4, &bytes).unwrap();
    for (a, b) in d.manufacturings().iter().zip(known.manufacturings()) {
        assert_eq!(a.profile, b.profile, "shown as stored");
    }
    assert_eq!(
        pack(&d, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: FEATURE.into()
        })
    );
}

/// GRBL and grblHAL pages list nothing of this feature, one page of the three lists it, and the
/// project's `format_version` is the one of every other project.
#[test]
fn s4_c8_only_the_three_use_the_feature_and_format_version_is_unchanged() {
    for format in ["grbl", "grblhal"] {
        let features = features_of(&bytes_of(&[format]));
        assert!(
            features.is_null() || features.get(FEATURE).is_none(),
            "{format}"
        );
    }
    for format in ["smoothie", "fluidnc", "marlin"] {
        assert_eq!(
            features_of(&bytes_of(&[format]))[FEATURE]["v"],
            1,
            "{format}"
        );
    }
    assert_eq!(
        manifest_version(&bytes_of(&["grbl"])),
        manifest_version(&bytes_of(&["marlin"]))
    );
    assert_eq!(
        manifest_version(&read_golden()),
        manifest_version(&bytes_of(&["grbl"]))
    );
}

/// The manifest's `format_version`, the number that is frozen.
fn manifest_version(bytes: &[u8]) -> u64 {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str::<serde_json::Value>(&text).unwrap()["format_version"]
        .as_u64()
        .unwrap()
}
