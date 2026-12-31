//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 4 in the laser
//! core: S4-C8 (the Output format values, the record round trip, an older record never reads a new
//! value as GRBL) and S4-C9 (the machine database's three laser keys, never a silent GRBL).
//! Written from specification.md before the implementation was read.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use curvyo_laser_core::{OutputFormat, output_format_of};
use curvyo_laser_core::{RecordError, read_record, write_record};

const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

fn record(version: u32, format: &str) -> String {
    format!(
        r#"{{
  "format_version": {version},
  "id": "{ID}",
  "kind": "laser",
  "modified": 0,
  "name": "Generic laser",
  "work_area_mm": {{"width": 400.0, "height": 300.0}},
  "origin": "bottom_left",
  "max_feed_mm_per_min": 6000,
  "max_power": 1000,
  "laser_mode": true,
  "motorised_z": false,
  "air_assist": false,
  "output_format": "{format}",
  "default_power_pct": 10.0,
  "default_speed_mm_min": 1000,
  "focus_pulse": false,
  "focus_pulse_power_permille": 10,
  "focus_pulse_length_ms": 300,
  "heads": [],
  "connection": {{"connector_address": "", "controller_port": "", "baud_rate": 115200}},
  "fixture_sets": []
}}"#
    )
}

#[test]
fn s4_c8_the_pick_lists_five_formats_in_the_order_of_the_spec() {
    let spelled: Vec<_> = OutputFormat::ALL.iter().map(|f| f.as_str()).collect();
    assert_eq!(
        spelled,
        ["grbl", "grblhal", "smoothie", "fluidnc", "marlin"]
    );
    for f in OutputFormat::ALL {
        assert_eq!(OutputFormat::parse(f.as_str()), Some(*f));
    }
    assert_eq!(OutputFormat::parse("ruida"), None);
    assert_eq!(OutputFormat::parse("Marlin"), None);
}

#[test]
fn s4_c8_each_new_value_round_trips_through_the_library_record() {
    for (name, want) in [
        ("smoothie", OutputFormat::Smoothie),
        ("fluidnc", OutputFormat::FluidNc),
        ("marlin", OutputFormat::Marlin),
    ] {
        let file = format!("{ID}.json");
        let profile = read_record(&file, &record(17, name)).unwrap();
        assert_eq!(profile.values.output_format, want, "{name}");
        let written = write_record(&profile);
        assert!(
            written.contains(&format!("\"output_format\": \"{name}\"")),
            "{written}"
        );
        let again = read_record(&file, &written).unwrap();
        assert_eq!(again.values.output_format, want, "{name} again");
        assert_eq!(write_record(&again), written, "{name} stable");
    }
}

#[test]
fn s4_c8_an_older_record_format_never_reads_a_new_value_as_grbl() {
    let file = format!("{ID}.json");
    for name in ["smoothie", "fluidnc", "marlin"] {
        let r = read_record(&file, &record(16, name));
        assert_eq!(r.err(), Some(RecordError::Damaged), "{name} in format 16");
    }
    // a value no build knows stays damaged at 17
    assert_eq!(
        read_record(&file, &record(17, "ruida")).err(),
        Some(RecordError::Damaged)
    );
    // grbl and grblhal keep reading at 16
    assert_eq!(
        read_record(&file, &record(16, "grblhal"))
            .unwrap()
            .values
            .output_format,
        OutputFormat::GrblHal
    );
}

#[test]
fn s4_c8_a_newer_record_than_this_build_is_newer_not_read() {
    let file = format!("{ID}.json");
    assert_eq!(
        read_record(&file, &record(19, "marlin")).err(),
        Some(RecordError::Newer)
    );
}

#[test]
fn s4_c9_the_database_controller_keys_map_to_their_own_format_and_never_to_grbl() {
    for (key, want) in [
        ("grbl", Some(OutputFormat::Grbl)),
        ("grblhal", Some(OutputFormat::GrblHal)),
        ("smoothieware", Some(OutputFormat::Smoothie)),
        ("fluidnc", Some(OutputFormat::FluidNc)),
        ("marlin", Some(OutputFormat::Marlin)),
        ("ruida", None),
        ("ezcad", None),
        ("mach3", None),
        ("GRBL", None),
        ("", None),
    ] {
        assert_eq!(output_format_of(key), want, "{key:?}");
    }
}
