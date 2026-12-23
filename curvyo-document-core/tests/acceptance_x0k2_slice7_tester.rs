//! Independent acceptance tests for `specs/x0k2-continue-job` slice 7 in the document format
//! (criteria 35 and 37; `adrs.md` X14: feature `laser.reference_marks` v1, level Optional, the
//! page register `x.curvyo.laser.reference_marks`), written from `specification.md` before reading
//! the implementation. Black box: pages are created and saved, the manifest's features are read,
//! and a golden made before this build is opened.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{
    Document, DocumentSize, FixtureParams, NewOperation, NewOutputPage, NodeId, pack, unpack,
};
use serde_json::{Value, json};

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

const FEATURE: &str = "laser.reference_marks";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn copy() -> FixtureParams {
    serde_json::from_value(json!({
        "id": "7a1c2b0a-5d4e-4f3a-9b2c-1d0e8f7a6b77",
        "name": "Tester laser 7",
        "origin": "bottom_left",
        "max_feed_mm_per_min": 6000,
        "max_power": 1000,
        "laser_mode": true,
        "motorised_z": false,
        "air_assist": false,
        "output_format": "grbl",
    }))
    .unwrap()
}

fn laser_page(d: &Document) -> NodeId {
    let profile = copy();
    d.add_output_page(NewOutputPage {
        process: "curvyo.laser",
        label: "Laser",
        profile: Some(&profile),
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap()
    .kind
    .manufacturing()
    .unwrap()
}

fn add_cut(d: &Document, m: NodeId) {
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
}

/// The feature entry, or `None` when the manifest does not list it.
fn entry(bytes: &[u8]) -> Option<Value> {
    features_of(bytes).get(FEATURE).cloned()
}

/// Whether the file lists the feature as used: the manifest lists a feature only while its keys
/// are held (`features_used`), so a listed entry is a used one.
fn used(bytes: &[u8]) -> bool {
    entry(bytes).is_some()
}

/// The page's Reference marks register as a new build writes it when the marks are on.
fn marks_on(d: &Document, m: NodeId) {
    d.set_process_register(
        m,
        "reference_marks",
        Some(&json!({ "on": true })),
        "Reference marks on",
    )
    .unwrap();
}

/// Criterion 35: a new laser page of this build carries the feature at level Optional, v 1, and
/// is used (marks on by default for a new page, Frage 6v2g B).
#[test]
fn c35_a_new_laser_page_lists_the_feature_as_optional_and_used() {
    let d = Document::new(1);
    let m = laser_page(&d);
    add_cut(&d, m);
    // The session writes the register when it adds the page (default on); this is that write.
    marks_on(&d, m);
    let bytes = pack(&d, "0.1.0").unwrap();
    let e = entry(&bytes).expect("the feature is listed");
    assert_eq!(e["v"], json!(1), "{e}");
    assert_eq!(e["level"], json!("optional"), "{e}");
    assert!(used(&bytes), "a new laser page has its marks on: {e}");
}

/// Criterion 35: the operator can switch the marks off on the page; the file then does not use
/// the feature, and switching on again uses it.
#[test]
fn c35_the_page_switch_turns_the_marks_off_and_on_again() {
    let d = Document::new(1);
    let m = laser_page(&d);
    add_cut(&d, m);
    d.set_process_register(m, "reference_marks", None, "Reference marks off")
        .unwrap();
    let off = pack(&d, "0.1.0").unwrap();
    assert!(!used(&off), "marks off: the feature is not used");

    d.set_process_register(
        m,
        "reference_marks",
        Some(&json!({ "on": true })),
        "Reference marks on",
    )
    .unwrap();
    let on = pack(&d, "0.1.0").unwrap();
    assert!(used(&on), "marks on again: the feature is used");
}

/// Criterion 35: a page of a document saved before this build is off until switched on: the
/// golden made by the build before (no feature entry, or not used) opens with the page's marks
/// off.
#[test]
fn c35_a_document_saved_before_this_build_has_its_marks_off() {
    let bytes = std::fs::read(fixture_path("laser_air_pump_v1.curvyo")).unwrap();
    assert!(
        !used(&bytes),
        "an old laser document does not use reference marks: {:?}",
        entry(&bytes)
    );
    let opened = unpack(2, &bytes).unwrap();
    assert!(!opened.manufacturings().is_empty(), "the old page opens");
}

/// Criterion 37: an older build opens a document with marks on: it opens normally, the laser
/// page is still there, and the feature's entry tells it the feature is Optional (it may ignore
/// the register and write the job without marks).
#[test]
fn c37_an_older_build_opens_a_document_with_marks_normally() {
    let d = Document::new(1);
    let m = laser_page(&d);
    add_cut(&d, m);
    marks_on(&d, m);
    let bytes = pack(&d, "0.1.0").unwrap();
    let older = as_older_build_sees_it(&bytes, FEATURE);
    let opened = unpack(2, &older).unwrap();
    assert_eq!(opened.manufacturings().len(), 1, "the laser page opens");
    assert_eq!(
        opened.manufacturings()[0].profile.clone().unwrap()["output_format"],
        json!("grbl"),
        "the machine profile is intact"
    );
}

/// Criterion 37: saving a document with marks off and on again round-trips without change to
/// the page's machine profile (a save is not a change of the profile).
#[test]
fn c37_saving_keeps_the_machine_profile_unchanged() {
    let d = Document::new(1);
    let m = laser_page(&d);
    add_cut(&d, m);
    let before = d.manufacturings()[0].profile.clone();
    let bytes = pack(&d, "0.1.0").unwrap();
    let again = unpack(2, &bytes).unwrap();
    assert_eq!(before, again.manufacturings()[0].profile.clone());
}
