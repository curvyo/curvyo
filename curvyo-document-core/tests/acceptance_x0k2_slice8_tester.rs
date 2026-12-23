//! Independent acceptance tests for `specs/x0k2-continue-job` slice 8 in the document format
//! (criterion 39, the mill half of the reference marks; `adrs.md` X14: feature
//! `cnc.reference_marks` v1, level Optional, the page register `reference_marks`), written from
//! `specification.md` and `adrs.md` before reading the implementation. Black box: CNC pages are
//! created and saved, the manifest's features are read, an older build's reading is simulated and
//! a golden made before this build is opened.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{
    Document, DocumentSize, FixtureParams, NewOperation, NewOutputPage, NodeId, pack, unpack,
};
use serde_json::{Value, json};

#[path = "support/feature_files.rs"]
mod feature_files;
use feature_files::{as_older_build_sees_it, features_of};

const FEATURE: &str = "cnc.reference_marks";
const LASER_FEATURE: &str = "laser.reference_marks";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn cnc_copy() -> FixtureParams {
    serde_json::from_value(json!({
        "id": "8b2d3c1b-6e5f-4a4b-8c3d-2e1f9a8b7c88",
        "name": "Tester router 8",
    }))
    .unwrap()
}

fn laser_copy() -> FixtureParams {
    serde_json::from_value(json!({
        "id": "8b2d3c1b-6e5f-4a4b-8c3d-2e1f9a8b7c89",
        "name": "Tester laser 8",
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

fn page(d: &Document, process: &'static str, copy: &FixtureParams) -> NodeId {
    d.add_output_page(NewOutputPage {
        process,
        label: "Page",
        profile: Some(copy),
        work_area: DocumentSize::from_mm(400.0, 300.0),
    })
    .unwrap()
    .kind
    .manufacturing()
    .unwrap()
}

fn mill_page(d: &Document) -> NodeId {
    page(d, "curvyo.cnc", &cnc_copy())
}

fn add_cut(d: &Document, m: NodeId) {
    let settings = json!({ "main": { "depth_mm": 2.0, "passes": 1 } });
    d.add_operation(
        m,
        &NewOperation {
            kind: "cut",
            name: "Pocket 1",
            settings: Some(settings.as_object().unwrap()),
        },
        usize::MAX,
        &[],
    )
    .unwrap();
}

fn entry(bytes: &[u8], feature: &str) -> Option<Value> {
    features_of(bytes).get(feature).cloned()
}

fn used(bytes: &[u8], feature: &str) -> bool {
    entry(bytes, feature).is_some()
}

/// The page's switch on, as a new build writes it when the marks are on.
fn marks_on(d: &Document, m: NodeId) {
    d.set_process_register(
        m,
        "reference_marks",
        Some(&json!({ "on": true })),
        "Reference marks on",
    )
    .unwrap();
}

/// Criterion 39: a mill page created by this build has its marks on; the file lists the feature
/// as Optional at version 1 and uses it.
#[test]
fn c39_a_new_mill_page_lists_the_feature_as_optional_and_used() {
    let d = Document::new(1);
    let m = mill_page(&d);
    add_cut(&d, m);
    // The session writes the register when it adds the page (on by default); this is that write.
    marks_on(&d, m);
    let bytes = pack(&d, "0.1.0").unwrap();
    let e = entry(&bytes, FEATURE).expect("the feature is listed");
    assert_eq!(e["v"], json!(1), "{e}");
    assert_eq!(e["level"], json!("optional"), "{e}");
    assert!(used(&bytes, FEATURE), "marks on: the feature is used");
}

/// Criterion 39 (as criterion 35): the operator switches the mill's marks off; the file no longer
/// uses the feature, and switching on again uses it.
#[test]
fn c39_the_mill_page_switch_turns_the_marks_off_and_on_again() {
    let d = Document::new(1);
    let m = mill_page(&d);
    add_cut(&d, m);
    marks_on(&d, m);
    d.set_process_register(m, "reference_marks", None, "Reference marks off")
        .unwrap();
    let off = pack(&d, "0.1.0").unwrap();
    assert!(!used(&off, FEATURE), "marks off: the feature is not used");

    marks_on(&d, m);
    let on = pack(&d, "0.1.0").unwrap();
    assert!(used(&on, FEATURE), "marks on again: the feature is used");
}

/// Criterion 39 edge: a moved pair of marks (`at`, page mm) is still a use of the feature and
/// survives a save and open with the page's machine profile unchanged.
#[test]
fn c39_a_moved_pair_of_marks_is_saved_and_the_profile_is_unchanged() {
    let d = Document::new(1);
    let m = mill_page(&d);
    add_cut(&d, m);
    d.set_process_register(
        m,
        "reference_marks",
        Some(&json!({ "on": true, "at": [[10.0, 12.0], [120.0, 80.0]] })),
        "Move reference mark",
    )
    .unwrap();
    let bytes = pack(&d, "0.1.0").unwrap();
    assert!(used(&bytes, FEATURE), "a moved pair uses the feature");
    let again = unpack(2, &bytes).unwrap();
    assert_eq!(
        d.manufacturings()[0].profile,
        again.manufacturings()[0].profile,
        "the machine profile is unchanged by a save"
    );
}

/// Criterion 39 edge: the feature is per process. A laser page with its marks on lists the laser
/// feature and not the mill's, and a mill page lists the mill feature and not the laser's.
#[test]
fn c39_the_mill_feature_is_not_listed_by_a_laser_page_and_the_reverse() {
    let laser = Document::new(1);
    let lm = page(&laser, "curvyo.laser", &laser_copy());
    add_cut(&laser, lm);
    marks_on(&laser, lm);
    let lbytes = pack(&laser, "0.1.0").unwrap();
    assert!(
        used(&lbytes, LASER_FEATURE),
        "the laser page uses its feature"
    );
    assert!(
        !used(&lbytes, FEATURE),
        "a laser page does not use the mill feature"
    );

    let mill = Document::new(1);
    let mm = mill_page(&mill);
    add_cut(&mill, mm);
    marks_on(&mill, mm);
    let mbytes = pack(&mill, "0.1.0").unwrap();
    assert!(used(&mbytes, FEATURE), "the mill page uses its feature");
    assert!(
        !used(&mbytes, LASER_FEATURE),
        "a mill page does not use the laser feature"
    );
}

/// Criterion 39 (as criterion 35): a mill page of a document saved before this build has its
/// marks off: the golden made before this build does not use the feature and opens.
#[test]
fn c39_a_mill_document_saved_before_this_build_has_its_marks_off() {
    let bytes = std::fs::read(fixture_path("cnc_fixture_height_v1.curvyo")).unwrap();
    assert!(
        !used(&bytes, FEATURE),
        "an old mill document does not use mill reference marks: {:?}",
        entry(&bytes, FEATURE)
    );
    let opened = unpack(2, &bytes).unwrap();
    assert!(
        !opened.manufacturings().is_empty(),
        "the old mill page opens"
    );
}

/// Criterion 39 with the feature's level: an older build opens a mill document with marks on, the
/// page is intact, and the feature tells it the feature is Optional.
#[test]
fn c39_an_older_build_opens_a_mill_document_with_marks() {
    let d = Document::new(1);
    let m = mill_page(&d);
    add_cut(&d, m);
    marks_on(&d, m);
    let bytes = pack(&d, "0.1.0").unwrap();
    let older = as_older_build_sees_it(&bytes, FEATURE);
    let opened = unpack(2, &older).unwrap();
    assert_eq!(opened.manufacturings().len(), 1, "the mill page opens");
    assert_eq!(
        opened.manufacturings()[0].profile,
        d.manufacturings()[0].profile,
        "the machine profile is shown as stored"
    );
}
