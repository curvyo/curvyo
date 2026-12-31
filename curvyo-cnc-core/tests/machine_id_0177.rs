//! The machine on the connector in a CNC record (`specs/0177` MM13, criterion 18): format 22,
//! written only when set, damaged in an older record.
#![allow(clippy::unwrap_used, clippy::unnecessary_wraps)]

use curvyo_cnc_core::{CncProfile, GENERIC_GRBL_ROUTER, RecordError, read_record, write_record};
use curvyo_document_core::FixtureSetRecord;

const GOLDEN: &str = include_str!("fixtures/cnc_record_machine_id.json");
const NAME: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f.json";

fn sets(_: &[FixtureSetRecord]) -> serde_json::Value {
    serde_json::json!([])
}

fn no_sets(_: serde_json::Value) -> Option<Vec<FixtureSetRecord>> {
    Some(Vec::new())
}

fn bound() -> CncProfile {
    let mut p = GENERIC_GRBL_ROUTER.profile();
    NAME.trim_end_matches(".json").clone_into(&mut p.id);
    "Router".clone_into(&mut p.values.name);
    "workshop".clone_into(&mut p.values.connection.connector_address);
    p.values.connection.machine_id = Some("7e2d5f10-3a6b-4c8d-8e9f-0a1b2c3d4e02".to_owned());
    p
}

#[test]
fn c18_a_machine_id_is_format_22_and_only_then() {
    assert_eq!(write_record(&bound(), sets), GOLDEN);
    assert!(GOLDEN.starts_with("{\n  \"format_version\": 22,"));
    assert_eq!(read_record(NAME, GOLDEN, no_sets).unwrap(), bound());
    let older = GOLDEN.replacen("\"format_version\": 22", "\"format_version\": 21", 1);
    assert_eq!(
        read_record(NAME, &older, no_sets),
        Err(RecordError::Damaged)
    );

    let mut unbound = bound();
    unbound.values.connection.machine_id = None;
    let text = write_record(&unbound, sets);
    assert!(text.starts_with("{\n  \"format_version\": 14,"), "{text}");
    assert_eq!(read_record(NAME, &text, no_sets).unwrap(), unbound);
}
