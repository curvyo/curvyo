//! Feature `image.preset_laser_auto` (ADR dqvc; `specs/cb8k-image-sharpen` criterion 28,
//! `adrs.md` L5): a picture whose Preset is Laser (auto). The golden
//! `image_preset_laser_auto_v1.curvyo` (an image on Laser (auto) with its Remove background step
//! on, an image on Photo) reads back and saves unchanged; a build that does not know the feature
//! opens it read-only; a file without the preset lists nothing. The laser extension's reading of
//! the preset is tested in `curvyo-laser-core`. `CURVYO_WRITE_FIXTURES=1` rewrites the golden.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::sync::Arc;

use curvyo_document_core::{
    AdjustEntry, AdjustStep, AdjustmentsWrite, Affine, Document, ImageAdjustments, NewImage,
    NodeId, SaveError, pack, unpack,
};

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

const GOLDEN: &str = "image_preset_laser_auto_v1.curvyo";
const FEATURE: &str = "image.preset_laser_auto";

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

/// The toggle's step (criterion 21): Remove background with its defaults, switched on.
fn remove_background() -> AdjustEntry {
    AdjustEntry::Step(AdjustStep {
        kind: "remove_background".into(),
        enabled: true,
        fields: [
            ("softness_pct".to_owned(), 5),
            ("threshold_pct".to_owned(), 50),
        ]
        .into(),
    })
}

fn image(d: &Document, name: &str, x: f64) -> NodeId {
    d.add_images(&[NewImage {
        bytes: Arc::from(&b"picture bytes"[..]),
        placement: Affine::new(10.0, 0.0, 0.0, 10.0, x, 0.0),
        name: name.to_owned(),
    }])
    .unwrap()[0]
}

fn preset(d: &Document, id: NodeId, preset: &str, steps: Vec<AdjustEntry>) {
    d.edit_image_adjustments(
        id,
        &AdjustmentsWrite {
            preset: Some(preset.to_owned()),
            steps: Some(steps),
            ..AdjustmentsWrite::default()
        },
    )
    .unwrap();
}

/// An image on Laser (auto) with the toggle's step, and an image on Photo.
fn golden_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let auto = image(&d, "laser auto", 0.0);
    preset(&d, auto, "laser_auto", vec![remove_background()]);
    let photo = image(&d, "photo", 20.0);
    preset(&d, photo, "photo", Vec::new());
    pack(&d, "0.1.0").unwrap()
}

/// The adjustments of every picture, in object order.
fn adjustments(d: &Document) -> Vec<ImageAdjustments> {
    d.object_ids()
        .into_iter()
        .filter_map(|id| d.shown_adjustments(id).ok())
        .map(|shown| shown.adjustments)
        .collect()
}

/// Criterion 28: the golden lists the feature at level Readonly and reads back the preset and
/// the stack as stored; opening writes no step and a save keeps them.
#[test]
fn the_golden_lists_the_feature_and_reads_back() {
    let bytes = read_or_write(GOLDEN, golden_bytes);
    let features = features_of(&bytes);
    assert_eq!(features[FEATURE]["v"], 1);
    assert_eq!(features[FEATURE]["level"], "readonly");
    let d = unpack(2, &bytes).unwrap();
    assert_eq!(d.own_step_count(), 0, "opening writes no step");
    let read = adjustments(&d);
    assert_eq!(read[0].preset.as_deref(), Some("laser_auto"));
    assert_eq!(read[0].steps, vec![remove_background()]);
    assert_eq!(read[1].preset.as_deref(), Some("photo"));
    let again = unpack(3, &pack(&d, "0.1.0").unwrap()).unwrap();
    assert_eq!(adjustments(&again), read, "saved back unchanged");
}

/// The older reading: a build that does not know the feature opens the golden read-only, shows
/// the registers as stored and does not save it.
#[test]
fn an_older_build_opens_the_golden_read_only() {
    let bytes = std::fs::read(fixture_path(GOLDEN)).unwrap();
    let d = unpack(3, &as_older_build_sees_it(&bytes, FEATURE)).unwrap();
    assert_eq!(d.read_only_notice().unwrap().feature, FEATURE);
    assert_eq!(adjustments(&d), adjustments(&unpack(4, &bytes).unwrap()));
    assert_eq!(
        pack(&d, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: FEATURE.into()
        })
    );
}

/// `used` only while some picture has the preset; the toggle's step adds nothing of its own.
#[test]
fn the_feature_is_listed_only_while_a_picture_has_the_preset() {
    let d = Document::new(1);
    let id = image(&d, "picture", 0.0);
    preset(&d, id, "photo", vec![remove_background()]);
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
    preset(&d, id, "laser_auto", vec![remove_background()]);
    assert_eq!(
        features_of(&pack(&d, "0.1.0").unwrap())[FEATURE]["level"],
        "readonly"
    );
    preset(&d, id, "expert", Vec::new());
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
}
