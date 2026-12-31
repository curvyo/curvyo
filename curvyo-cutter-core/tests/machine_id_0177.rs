//! The machine on the connector in a cutter record (`specs/0177` MM13, criterion 18): format 15,
//! written only when set, damaged in an older record.
#![allow(clippy::unwrap_used)]

use curvyo_cutter_core::{CRICUT_MAKER_3, CutterProfile, RecordError, read_record, write_record};

const GOLDEN: &str = include_str!("fixtures/record_machine_id.json");
const NAME: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f.json";

fn bound() -> CutterProfile {
    let mut p = CRICUT_MAKER_3.profile();
    NAME.trim_end_matches(".json").clone_into(&mut p.id);
    "Plotter".clone_into(&mut p.values.name);
    "workshop".clone_into(&mut p.values.connection.connector_address);
    p.values.connection.machine_id = Some("5c4b3a29-1807-4f6e-9d5c-4b3a29180703".to_owned());
    p
}

#[test]
fn c18_a_machine_id_is_format_15_and_only_then() {
    assert_eq!(write_record(&bound()), GOLDEN);
    assert!(GOLDEN.starts_with("{\n  \"format_version\": 15,"));
    assert_eq!(read_record(NAME, GOLDEN).unwrap(), bound());
    let older = GOLDEN.replacen("\"format_version\": 15", "\"format_version\": 14", 1);
    assert_eq!(read_record(NAME, &older), Err(RecordError::Damaged));

    let mut unbound = bound();
    unbound.values.connection.machine_id = None;
    let text = write_record(&unbound);
    assert!(text.starts_with("{\n  \"format_version\": 14,"), "{text}");
    assert_eq!(read_record(NAME, &text).unwrap(), unbound);
}
