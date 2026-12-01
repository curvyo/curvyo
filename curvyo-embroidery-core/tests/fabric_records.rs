//! The fabric record goldens of `specs/0160-embroidery` criterion 101 (`tests/fixtures/fabrics/`):
//! an own fabric with every field reads and writes back byte for byte, a damaged one is skipped
//! with its reason, one of a newer format as newer; a laser or cutter material in `materials/` is
//! another family's, and merges follow the newest `modified` (criterion 100).

#![allow(clippy::unwrap_used, missing_docs)]

use curvyo_embroidery_core::{
    CentiMm, FabricError, Stabiliser, merge_fabric_record, read_fabric_record, write_fabric_record,
};
use curvyo_library_core::RecordMerge;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const ID: &str = "3f2a9c1e-7b4d-4e8a-9c0b-5d6e7f8a9b0c";
const OWN: &str = include_str!("fixtures/fabrics/own_every_field.json");
const DAMAGED: &str = include_str!("fixtures/fabrics/damaged_out_of_range.json");
const NEWER: &str = include_str!("fixtures/fabrics/newer.json");

fn file() -> String {
    format!("{ID}.json")
}

#[test]
fn c101_an_own_fabric_with_every_field_reads_and_writes_back() {
    let fabric = read_fabric_record(&file(), OWN).unwrap();
    assert_eq!(fabric.name, "Stretch velvet");
    let v = fabric.values;
    assert_eq!(
        (v.fill_density, v.satin_density, v.pull_comp),
        (CentiMm(35), CentiMm(30), CentiMm(25))
    );
    assert!(v.fill_underlay && v.topping);
    assert!(v.satin_underlay.centre_walk && v.satin_underlay.contour && !v.satin_underlay.zigzag);
    assert_eq!(v.stabiliser, Stabiliser::WashAway);
    assert_eq!(write_fabric_record(&fabric), OWN);
}

#[test]
fn c101_damage_is_named_and_a_newer_format_is_newer() {
    assert_eq!(
        read_fabric_record(&file(), DAMAGED),
        Err(FabricError::Damaged(
            "Pull compensation is 0 to 2.00 mm.".to_owned()
        ))
    );
    assert_eq!(read_fabric_record(&file(), NEWER), Err(FabricError::Newer));
    let unknown = OWN.replace("\"topping\"", "\"glitter\": 1,\n  \"topping\"");
    assert_eq!(
        read_fabric_record(&file(), &unknown),
        Err(FabricError::Damaged("Unknown key \"glitter\".".to_owned()))
    );
    let long = OWN.replace("Stretch velvet", &"x".repeat(61));
    assert!(matches!(
        read_fabric_record(&file(), &long),
        Err(FabricError::Damaged(_))
    ));
    let big = OWN.replace("Stretch velvet", &"x".repeat(65 * 1024));
    assert_eq!(
        read_fabric_record(&file(), &big),
        Err(FabricError::Damaged("The file is over 64 KiB.".to_owned()))
    );
}

/// `0159` L1, L4: a laser or cutter material, an unknown kind or no kind is never a fabric.
#[test]
fn c101_another_familys_record_is_skipped_silently() {
    for kind in ["\"laser\"", "\"cutter\"", "\"plasma\""] {
        let other = OWN.replace("\"embroidery\"", kind);
        assert_eq!(
            read_fabric_record(&file(), &other),
            Err(FabricError::OtherFamily),
            "{kind}"
        );
    }
    let big_laser = OWN
        .replace("\"embroidery\"", "\"laser\"")
        .replace("Stretch velvet", &"x".repeat(100 * 1024));
    assert_eq!(
        read_fabric_record(&file(), &big_laser),
        Err(FabricError::OtherFamily)
    );
    assert_eq!(
        read_fabric_record(&file(), r#"{"format_version": 3}"#),
        Err(FabricError::OtherFamily)
    );
}

#[test]
fn c100_the_newer_modified_wins_a_merge() {
    let newer = OWN.replace("1764489600000", "1764489600001");
    assert_eq!(
        merge_fabric_record(ID, &newer, Some(OWN)),
        RecordMerge::IncomingWins {
            loser: Some(OWN.to_owned())
        }
    );
    assert!(matches!(
        merge_fabric_record(ID, DAMAGED, Some(OWN)),
        RecordMerge::SkipIncoming { .. }
    ));
}
