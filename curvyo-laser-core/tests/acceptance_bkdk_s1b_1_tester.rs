//! Acceptance tests of slice 1b step 1 in the laser core (specs/bkdk-canonical-machine-interface, S1b-C1;
//! ADR x7wr decision 7): the `laser` section of the machine config and its lossless pair to and from the
//! laser profile values. Written from the specification before the implementation was read.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::field_reassign_with_default
)]

use curvyo_laser_core::{OutputFormat, ProfileValues, config_from_profile, profile_with_config};
use curvyo_library_core::ProgramLines;
use machine_formats_core::gcode::MachineConfig;
use serde_json::Value;

/// The config of `values` as the connector stores it: written as JSON and read back.
fn through_json(values: &ProfileValues) -> MachineConfig {
    let config = config_from_profile(values);
    let text = serde_json::to_string(&config).expect("a config serialises");
    serde_json::from_str(&text).expect("the written config reads back")
}

fn round_trip(values: &ProfileValues) -> ProfileValues {
    profile_with_config(values, &through_json(values))
}

fn record_values(file: &str) -> ProfileValues {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/machine_profiles")
        .join(file);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("fixture {} must exist: {e}", path.display()));
    // The record reader wants the file named by the record's id (as the laser's own tests do).
    let id = serde_json::from_str::<Value>(&text).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    curvyo_laser_core::read_record(&format!("{id}.json"), &text)
        .unwrap_or_else(|e| panic!("fixture {file} reads: {e:?}"))
        .values
}

// S1b-C1: the laser pair is lossless over the defaults of a laser profile.
#[test]
fn s1b_c1_the_laser_pair_is_lossless_for_default_values() {
    let values = ProfileValues::default();
    assert_eq!(round_trip(&values), values);
}

// S1b-C1: lossless for every output format the laser profile holds.
#[test]
fn s1b_c1_the_laser_pair_is_lossless_for_every_output_format() {
    for format in OutputFormat::ALL {
        let mut values = ProfileValues::default();
        values.output_format = *format;
        assert_eq!(round_trip(&values), values, "format {format:?} round-trips");
    }
}

// S1b-C1: laser header and footer lines are kept as typed, including odd text.
#[test]
fn s1b_c1_laser_program_lines_round_trip_exactly_as_typed() {
    let mut values = ProfileValues::default();
    values.program = ProgramLines {
        header: vec![
            "G21".to_owned(),
            "M4".to_owned(),
            "G20 G91 G18 G19 G93".to_owned(),
            "{s_max} {unknown}".to_owned(),
            "Grüße ~".to_owned(),
        ],
        footer: vec!["M5".to_owned(), String::new()],
    };
    assert_eq!(round_trip(&values), values);
}

// S1b-C1: the air choice is part of the section: a profile with an air pump and one without read
// as different configs, and each round-trips to itself.
#[test]
fn s1b_c1_the_air_choice_is_held_and_round_trips() {
    let plain = record_values("format11_spot.json");
    let pump = record_values("format11_spot_air_pump.json");
    assert_eq!(
        round_trip(&plain),
        plain,
        "a profile without an air pump round-trips"
    );
    assert_eq!(
        round_trip(&pump),
        pump,
        "a profile with an air pump round-trips"
    );
    let plain_json = serde_json::to_value(config_from_profile(&plain)).unwrap();
    let pump_json = serde_json::to_value(config_from_profile(&pump)).unwrap();
    assert_ne!(
        plain_json, pump_json,
        "the air choice shows in the laser section"
    );
}

// S1b-C1: the laser fixtures of the record (program lines, the full record) round-trip.
#[test]
fn s1b_c1_laser_record_fixtures_round_trip_through_the_config() {
    for file in [
        "format11_spot.json",
        "format11_spot_air_pump.json",
        "format13_program_lines.json",
    ] {
        let values = record_values(file);
        assert_eq!(round_trip(&values), values, "{file} round-trips");
    }
}

// S1b-C1: a laser profile's config holds the laser section and no spindle section.
#[test]
fn s1b_c1_a_laser_config_holds_no_spindle_section() {
    let value: Value =
        serde_json::to_value(config_from_profile(&ProfileValues::default())).unwrap();
    assert!(value.get("laser").is_some(), "the laser section is written");
    assert!(
        value.get("spindle").is_none(),
        "no spindle section for a laser profile"
    );
    assert_eq!(value["format"], 1);
}

// Edge: a config with only a spindle section does not overwrite the laser values.
#[test]
fn edge_a_spindle_only_config_leaves_the_laser_values_unchanged() {
    let golden =
        include_str!("../../curvyo-connector-core/tests/fixtures/machine_config/config_v1.json");
    let mut value: Value = serde_json::from_str(golden).expect("the full golden is JSON");
    value.as_object_mut().unwrap().remove("laser");
    let spindle_only: MachineConfig =
        serde_json::from_value(value).expect("a spindle-only config reads");
    let mut values = ProfileValues::default();
    values.program = ProgramLines {
        header: vec!["M4".to_owned()],
        footer: vec!["M5".to_owned()],
    };
    let before = values.clone();
    assert_eq!(profile_with_config(&values, &spindle_only), before);
}

// Edge: the pair is idempotent: a second round trip changes nothing.
#[test]
fn edge_the_laser_pair_is_idempotent() {
    let values = record_values("format13_program_lines.json");
    let once = round_trip(&values);
    assert_eq!(round_trip(&once), once);
}
