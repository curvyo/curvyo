//! Tester acceptance cases for `specs/cb8k-image-sharpen` in `curvyo-document-core` (criteria 13
//! and 28, `docs/guides/format-features.md`), written from the criteria before the implementation
//! was read: the two features at level Readonly and version 1, listed only while used (on an image
//! or on a linked clone with its own adjustments, switched on or off), `format_version` frozen,
//! the two checked-in goldens, the older build opening them view only and the reading of a file
//! whose manifest lacks the key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use curvyo_document_core::{
    AdjustEntry, AdjustStep, AdjustmentsWrite, Affine, Document, NewImage, NodeId, SaveError, pack,
    unpack,
};
use serde_json::Value;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

const STEP: &str = "image.laser_grey";
const PRESET: &str = "image.preset_laser_auto";

fn golden(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .unwrap()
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
        &[("black_pct", 0), ("white_pct", 100), ("gamma_centi", 100)],
    )
}

fn picture(d: &Document, x: f64) -> NodeId {
    d.add_images(&[NewImage {
        bytes: Arc::from(&b"tester picture"[..]),
        placement: Affine::new(10.0, 0.0, 0.0, 10.0, x, 0.0),
        name: "Picture".to_owned(),
    }])
    .unwrap()[0]
}

fn write(d: &Document, id: NodeId, preset: Option<&str>, steps: Option<Vec<AdjustEntry>>) {
    d.edit_image_adjustments(
        id,
        &AdjustmentsWrite {
            preset: preset.map(str::to_owned),
            steps,
            ..AdjustmentsWrite::default()
        },
    )
    .unwrap();
}

fn listed(d: &Document) -> Value {
    features_of(&pack(d, "0.1.0").unwrap())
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

/// `bytes` with `feature` removed from the manifest: a file as a writer without the key wrote it.
#[expect(clippy::disallowed_methods, reason = "vtqk: test input")]
fn without_key(bytes: &[u8], feature: &str) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let name = file.name().unwrap().to_string();
        let mut content = Vec::new();
        file.read_to_end(&mut content).unwrap();
        if name == "manifest.json" {
            let mut m: Value = serde_json::from_slice(&content).unwrap();
            m["features"].as_object_mut().unwrap().remove(feature);
            content = serde_json::to_vec(&m).unwrap();
        }
        out.start_file(name.as_str(), SimpleFileOptions::default())
            .unwrap();
        out.write_all(&content).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn stacks(d: &Document) -> Vec<(Option<String>, Vec<AdjustEntry>)> {
    d.object_ids()
        .into_iter()
        .filter_map(|id| d.shown_adjustments(id).ok())
        .map(|s| (s.adjustments.preset.clone(), s.adjustments.steps))
        .collect()
}

// ---- criterion 13: image.laser_grey --------------------------------------------------------

#[test]
fn c13_laser_grey_is_listed_at_readonly_only_while_a_stack_holds_the_step() {
    let d = Document::new(1);
    let id = picture(&d, 0.0);
    assert!(listed(&d).is_null(), "a new picture lists nothing");
    write(&d, id, None, Some(vec![levels()]));
    assert!(listed(&d).is_null(), "another step lists nothing");
    for enabled in [true, false] {
        write(&d, id, None, Some(vec![levels(), laser_grey(enabled)]));
        let f = listed(&d);
        assert_eq!(f[STEP]["v"], 1, "enabled {enabled}");
        assert_eq!(f[STEP]["level"], "readonly", "enabled {enabled}");
        assert!(f[PRESET].is_null(), "the step is not the preset");
    }
    write(&d, id, None, Some(Vec::new()));
    assert!(listed(&d).is_null(), "removed again");
}

#[test]
fn c13_a_derived_preset_step_lists_nothing_but_the_preset_feature_when_laser_auto() {
    let d = Document::new(1);
    let id = picture(&d, 0.0);
    write(&d, id, Some("photo"), None);
    assert!(
        listed(&d).is_null(),
        "a derived Laser grey is not stored and lists nothing"
    );
}

#[test]
fn c13_a_clone_with_its_own_adjustments_counts_and_a_following_clone_does_not() {
    let d = Document::new(1);
    let original = picture(&d, 0.0);
    let clone = d.linked_clone(&[original], &[]).unwrap()[0];
    assert!(d.own_adjustments(clone).unwrap());
    write(&d, clone, None, Some(vec![laser_grey(true)]));
    assert_eq!(listed(&d)[STEP]["level"], "readonly");
    write(&d, clone, Some("laser_auto"), None);
    assert_eq!(listed(&d)[PRESET]["level"], "readonly");
    assert!(d.follow_original_adjustments(clone).unwrap());
    assert!(
        listed(&d).is_null(),
        "following the original: its (empty) registers count"
    );
}

// ---- criterion 28: image.preset_laser_auto -------------------------------------------------

#[test]
fn c28_laser_auto_is_listed_at_readonly_only_while_a_picture_has_the_preset() {
    let d = Document::new(1);
    let id = picture(&d, 0.0);
    for other in [
        "expert",
        "photo",
        "graphics",
        "black_white",
        "line_art",
        "dot_raster",
        "newspaper",
    ] {
        write(&d, id, Some(other), None);
        assert!(listed(&d).is_null(), "{other}");
    }
    write(&d, id, Some("laser_auto"), None);
    let f = listed(&d);
    assert_eq!(f[PRESET]["v"], 1);
    assert_eq!(f[PRESET]["level"], "readonly");
    assert!(f[STEP].is_null());
    // The toggle adds nothing beyond the existing Remove background step.
    write(
        &d,
        id,
        None,
        Some(vec![step(
            "remove_background",
            true,
            &[("softness_pct", 5), ("threshold_pct", 50)],
        )]),
    );
    let f = listed(&d);
    assert!(f.as_object().unwrap().keys().all(|k| k == PRESET), "{f}");
    write(&d, id, Some("expert"), None);
    assert!(
        !listed(&d)
            .as_object()
            .is_some_and(|m| m.contains_key(PRESET))
    );
}

// ---- both: format_version, goldens, older builds -------------------------------------------

#[test]
fn format_version_is_not_changed_by_either_feature() {
    let plain = Document::new(1);
    picture(&plain, 0.0);
    let base = manifest(&pack(&plain, "0.1.0").unwrap())["format_version"].clone();
    let d = Document::new(1);
    let id = picture(&d, 0.0);
    write(&d, id, Some("laser_auto"), Some(vec![laser_grey(true)]));
    let m = manifest(&pack(&d, "0.1.0").unwrap());
    assert_eq!(m["format_version"], base);
    assert!(m["features"][STEP].is_object() && m["features"][PRESET].is_object());
    for name in [
        "image_laser_grey_v1.curvyo",
        "image_preset_laser_auto_v1.curvyo",
    ] {
        assert_eq!(manifest(&golden(name))["format_version"], base, "{name}");
    }
}

#[test]
fn the_goldens_list_their_feature_and_open_read_only_in_a_build_without_it() {
    for (name, feature, check) in [
        ("image_laser_grey_v1.curvyo", STEP, "laser_grey"),
        ("image_preset_laser_auto_v1.curvyo", PRESET, "laser_auto"),
    ] {
        let bytes = golden(name);
        let f = features_of(&bytes);
        assert_eq!(f[feature]["v"], 1, "{name}");
        assert_eq!(f[feature]["level"], "readonly", "{name}");
        let d = unpack(2, &bytes).unwrap();
        assert!(
            d.read_only_notice().is_none(),
            "this build writes the feature"
        );
        let shown = format!("{:?}", stacks(&d));
        assert!(
            shown.contains(check),
            "{name} reads back its {check}: {shown}"
        );
        assert!(pack(&d, "0.1.0").is_ok(), "this build saves it");
        // A build that does not know the feature (the entry's version raised): view only.
        let old = unpack(3, &as_older_build_sees_it(&bytes, feature)).unwrap();
        assert_eq!(old.read_only_notice().unwrap().feature, feature, "{name}");
        assert_eq!(
            stacks(&old),
            stacks(&d),
            "{name}: the stacks are shown as stored"
        );
        assert_eq!(
            pack(&old, "0.1.0"),
            Err(SaveError::ReadOnlyNewer {
                feature: feature.into()
            }),
            "{name}: not saved"
        );
    }
}

#[test]
fn a_file_whose_manifest_lacks_the_key_still_opens_with_its_stack() {
    for (name, feature) in [
        ("image_laser_grey_v1.curvyo", STEP),
        ("image_preset_laser_auto_v1.curvyo", PRESET),
    ] {
        let bytes = golden(name);
        let stripped = without_key(&bytes, feature);
        assert!(features_of(&stripped).get(feature).is_none());
        let d = unpack(4, &stripped).expect("a reading without the key opens it");
        assert_eq!(stacks(&d), stacks(&unpack(5, &bytes).unwrap()), "{name}");
        // Saving writes the key again: the content decides, not the old manifest.
        assert_eq!(
            features_of(&pack(&d, "0.1.0").unwrap())[feature]["level"],
            "readonly"
        );
    }
}
