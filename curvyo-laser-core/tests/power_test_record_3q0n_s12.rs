//! `specs/3q0n` S12-C4 and C11: the power test results are fields of the laser profile record
//! (format 15), written only when set, never on the page copy, round trip, and an older record
//! opens unchanged.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_laser_core::{
    MachineProfile, PowerTest, ProfileCopy, RecordError, read_record, record_file_name, write_copy,
    write_record,
};

const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
/// The golden file, compiled in: this crate reads no file, also not in its tests.
const GOLDEN: &str = include_str!("fixtures/machine_profiles/format15_power_test.json");

fn profile() -> MachineProfile {
    let mut profile = MachineProfile::generic_laser();
    ID.clone_into(&mut profile.id);
    "Ortur LM3".clone_into(&mut profile.values.name);
    profile
}

fn with_results() -> MachineProfile {
    let mut p = profile();
    p.power_test = PowerTest {
        floor: Some(12.0),
        saturation: Some(70.0),
        curve: [
            Some(3.0),
            Some(6.5),
            None,
            Some(15.0),
            Some(19.5),
            Some(24.0),
            Some(28.0),
            Some(32.5),
            Some(36.5),
            Some(40.0),
        ],
    };
    p
}

#[test]
fn s12_c11_the_golden_record_round_trips() {
    let golden = GOLDEN;
    assert_eq!(golden, write_record(&with_results()));
    let read = read_record(&record_file_name(ID), golden).unwrap();
    assert_eq!(read, with_results());
    assert_eq!(write_record(&read), golden, "read, write is the identity");
    assert!(golden.starts_with("{\n  \"format_version\": 15,"));
    assert!(golden.contains("\"power_curve\": [") && golden.contains("null"));
}

#[test]
fn s12_c04_a_record_without_results_keeps_its_older_format_and_text() {
    let text = write_record(&profile());
    assert!(text.starts_with("{\n  \"format_version\": 11,"), "{text}");
    assert!(!text.contains("power_floor") && !text.contains("power_curve"));
    let read = read_record(&record_file_name(ID), &text).unwrap();
    assert!(read.power_test.is_empty());
    // A format 14 record with points but no results is not raised either.
    let mut points = profile();
    points
        .points
        .add(curvyo_library_core::ReferencePoint {
            name: "Corner".to_owned(),
            x: curvyo_library_core::MachineMm(1.0),
            y: curvyo_library_core::MachineMm(2.0),
            z: None,
        })
        .unwrap();
    assert!(write_record(&points).starts_with("{\n  \"format_version\": 14,"));
}

#[test]
fn s12_c04_c11_a_result_in_an_older_record_or_out_of_range_is_damaged() {
    let name = record_file_name(ID);
    let text = write_record(&with_results());
    let older = text.replacen("\"format_version\": 15", "\"format_version\": 14", 1);
    assert_eq!(read_record(&name, &older), Err(RecordError::Damaged));
    let high = text.replacen("\"power_floor\": 12.0", "\"power_floor\": 120.0", 1);
    assert_ne!(high, text);
    assert_eq!(read_record(&name, &high), Err(RecordError::Damaged));
    let negative = text.replacen("6.5", "-6.5", 1);
    assert_eq!(read_record(&name, &negative), Err(RecordError::Damaged));
    let floor_above = text.replacen("\"power_floor\": 12.0", "\"power_floor\": 70.0", 1);
    assert_ne!(floor_above, text);
    assert_eq!(read_record(&name, &floor_above), Err(RecordError::Damaged));
    let short = text.replacen("    null,\n", "", 1);
    assert_ne!(short, text);
    assert_eq!(read_record(&name, &short), Err(RecordError::Damaged));
}

#[test]
fn s12_c04_the_results_are_not_in_the_page_copy() {
    let with = ProfileCopy::of(&with_results());
    let without = ProfileCopy::of(&profile());
    assert_eq!(write_copy(&with), write_copy(&without));
}
