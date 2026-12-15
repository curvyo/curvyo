//! Feature `image.laser_grey` (ADR dqvc; `specs/cb8k-image-sharpen` criterion 13, `adrs.md` L5): a
//! picture's stack holding a step of kind `laser_grey`, switched on or off. The golden
//! `image_laser_grey_v1.curvyo` (an image with the step on, an image without it) reads back and saves unchanged; a build that does not
//! know the feature opens it read-only; a file without the step lists nothing. The laser
//! extension's reading of the step is tested in `curvyo-laser-core`.
//! `CURVYO_WRITE_FIXTURES=1` rewrites the golden.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::sync::Arc;

use curvyo_document_core::{
    AdjustEntry, AdjustStep, AdjustmentsWrite, Affine, Document, NewImage, NodeId, SaveError, pack,
    unpack,
};

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

const GOLDEN: &str = "image_laser_grey_v1.curvyo";
const FEATURE: &str = "image.laser_grey";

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

fn step(kind: &str, enabled: bool, fields: &[(&str, i64)]) -> AdjustEntry {
    AdjustEntry::Step(AdjustStep {
        kind: kind.into(),
        enabled,
        fields: fields.iter().map(|&(k, v)| (k.to_owned(), v)).collect(),
    })
}

fn laser_grey(enabled: bool) -> AdjustEntry {
    step(
        "laser_grey",
        enabled,
        &[("radius_um", 400), ("contrast_pct", 60)],
    )
}

fn levels() -> AdjustEntry {
    step(
        "levels",
        true,
        &[("black_pct", 5), ("white_pct", 95), ("gamma_centi", 100)],
    )
}

fn image(d: &Document, name: &str, x: f64) -> NodeId {
    d.add_images(&[NewImage {
        bytes: Arc::from(&b"picture bytes"[..]),
        placement: Affine::new(10.0, 0.0, 0.0, 10.0, x, 0.0),
        name: name.to_owned(),
    }])
    .unwrap()[0]
}

fn stack(d: &Document, id: NodeId, steps: Vec<AdjustEntry>) {
    d.edit_image_adjustments(
        id,
        &AdjustmentsWrite {
            steps: Some(steps),
            ..AdjustmentsWrite::default()
        },
    )
    .unwrap();
}

/// An image with Levels and Laser grey on, and an image with Levels only.
fn golden_bytes() -> Vec<u8> {
    let d = Document::new(1);
    let on = image(&d, "laser grey on", 0.0);
    stack(&d, on, vec![laser_grey(true), levels()]);
    let off = image(&d, "levels only", 20.0);
    stack(&d, off, vec![levels()]);
    pack(&d, "0.1.0").unwrap()
}

/// The stacks of every picture, in object order.
fn stacks(d: &Document) -> Vec<Vec<AdjustEntry>> {
    d.object_ids()
        .into_iter()
        .filter_map(|id| d.shown_adjustments(id).ok())
        .map(|shown| shown.adjustments.steps)
        .collect()
}

/// Criterion 13: the golden lists the feature at level Readonly and reads back the step as
/// stored; opening writes no step and a save keeps the stacks.
#[test]
fn the_golden_lists_the_feature_and_reads_back() {
    let bytes = read_or_write(GOLDEN, golden_bytes);
    let features = features_of(&bytes);
    assert_eq!(features[FEATURE]["v"], 1);
    assert_eq!(features[FEATURE]["level"], "readonly");
    let d = unpack(2, &bytes).unwrap();
    assert_eq!(d.own_step_count(), 0, "opening writes no step");
    assert_eq!(
        stacks(&d),
        vec![vec![laser_grey(true), levels()], vec![levels()]]
    );
    let again = unpack(3, &pack(&d, "0.1.0").unwrap()).unwrap();
    assert_eq!(stacks(&again), stacks(&d), "saved back unchanged");
}

/// The older reading: a build that does not know the feature opens the golden read-only, shows
/// the stacks as stored and does not save it.
#[test]
fn an_older_build_opens_the_golden_read_only() {
    let bytes = std::fs::read(fixture_path(GOLDEN)).unwrap();
    let d = unpack(3, &as_older_build_sees_it(&bytes, FEATURE)).unwrap();
    assert_eq!(d.read_only_notice().unwrap().feature, FEATURE);
    assert_eq!(stacks(&d), stacks(&unpack(4, &bytes).unwrap()));
    assert_eq!(
        pack(&d, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: FEATURE.into()
        })
    );
}

/// `used` only while a stack holds the kind, switched on or off: without it the file lists no
/// feature and every build reads it.
#[test]
fn the_feature_is_listed_only_while_a_stack_holds_the_step() {
    let d = Document::new(1);
    let id = image(&d, "picture", 0.0);
    stack(&d, id, vec![levels()]);
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
    stack(&d, id, vec![laser_grey(false)]);
    assert_eq!(
        features_of(&pack(&d, "0.1.0").unwrap())[FEATURE]["level"],
        "readonly"
    );
    stack(&d, id, Vec::new());
    assert!(features_of(&pack(&d, "0.1.0").unwrap()).is_null());
}
