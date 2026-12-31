//! The machine on the connector in a laser record (`specs/0177` MM13, criterion 18): format 19,
//! written only when set, damaged in an older record.
#![allow(clippy::unwrap_used)]

use curvyo_laser_core::{MachineProfile, RecordError, read_record, record_file_name, write_record};

const GOLDEN: &str = include_str!("fixtures/machine_profiles/format19_machine_id.json");
const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

fn bound() -> MachineProfile {
    let mut p = MachineProfile::generic_laser();
    ID.clone_into(&mut p.id);
    "Ortur LM3".clone_into(&mut p.values.name);
    "workshop".clone_into(&mut p.connection.connector_address);
    p.connection.machine_id = Some("0b9a4c1e-8f4d-4e1b-9c55-2f6d7a3b1c01".to_owned());
    p
}

#[test]
fn c18_a_machine_id_is_format_19_and_only_then() {
    let name = record_file_name(ID);
    assert_eq!(write_record(&bound()), GOLDEN);
    assert!(GOLDEN.starts_with("{\n  \"format_version\": 19,"));
    assert_eq!(read_record(&name, GOLDEN).unwrap(), bound());
    let older = GOLDEN.replacen("\"format_version\": 19", "\"format_version\": 18", 1);
    assert_eq!(read_record(&name, &older), Err(RecordError::Damaged));

    let mut unbound = bound();
    unbound.connection.machine_id = None;
    let text = write_record(&unbound);
    assert!(text.starts_with("{\n  \"format_version\": 11,"), "{text}");
    assert_eq!(read_record(&name, &text).unwrap(), unbound);
}

/// Format 18 is `specs/0140`'s frame power: a profile with both is written with both, as 19.
#[test]
fn c18_a_machine_id_beside_a_frame_power_keeps_both() {
    let name = record_file_name(ID);
    let mut both = bound();
    both.frame_power = curvyo_laser_core::FramePermille::new(10).unwrap();
    let text = write_record(&both);
    assert!(text.starts_with("{\n  \"format_version\": 19,"), "{text}");
    assert_eq!(read_record(&name, &text).unwrap(), both);

    both.connection.machine_id = None;
    let text = write_record(&both);
    assert!(text.starts_with("{\n  \"format_version\": 18,"), "{text}");
    assert_eq!(read_record(&name, &text).unwrap(), both);
}
