//! Acceptance tests of slice 1b step 1 (specs/bkdk-canonical-machine-interface, S1b-C1; ADR x7wr decisions 1, 2, 7).
//! Written from the specification before the implementation was read: the config type of the formats crate,
//! its format number, its goldens, the format rules and the forbidden fields.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use machine_formats_core::gcode::MachineConfig;
use serde_json::Value;

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/config")
        .join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("golden {} must exist: {e}", path.display()))
}

/// Every key of a JSON tree, at any depth, lower-cased.
fn all_keys(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                out.push(k.to_lowercase());
                all_keys(v, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|v| all_keys(v, out)),
        _ => {}
    }
}

/// The byte form of a golden: pretty JSON plus one newline (the form the plan names for the writer).
fn write_bytes(config: &MachineConfig) -> String {
    let mut s = serde_json::to_string_pretty(config).expect("a config serialises");
    s.push('\n');
    s
}

// S1b-C1: the config has a format number, 1 at the start.
#[test]
fn s1b_c1_a_config_of_format_1_reads_and_carries_format_1() {
    let config: MachineConfig =
        serde_json::from_str(&fixture("config_v1.json")).expect("the full format-1 golden reads");
    let value: Value = serde_json::to_value(&config).expect("writes to JSON");
    assert_eq!(
        value["format"], 1,
        "the format number of a format-1 config is 1"
    );
}

// S1b-C1: the golden per format exists and read back writes the same bytes.
#[test]
fn s1b_c1_full_golden_reads_back_to_the_same_bytes() {
    let text = fixture("config_v1.json");
    let config: MachineConfig = serde_json::from_str(&text).expect("reads");
    assert_eq!(
        write_bytes(&config),
        text,
        "read then write gives the same bytes"
    );
}

#[test]
fn s1b_c1_laser_golden_reads_back_to_the_same_bytes() {
    let text = fixture("config_v1_laser_marker.json");
    let config: MachineConfig = serde_json::from_str(&text).expect("reads");
    assert_eq!(write_bytes(&config), text);
}

#[test]
fn s1b_c1_empty_golden_reads_back_to_the_same_bytes() {
    let text = fixture("config_v1_empty.json");
    let config: MachineConfig = serde_json::from_str(&text).expect("reads");
    assert_eq!(write_bytes(&config), text);
}

// S1b-C1: exactly two optional sections, spindle and laser; nothing else at the top.
#[test]
fn s1b_c1_the_top_level_holds_format_and_at_most_spindle_and_laser() {
    for name in [
        "config_v1.json",
        "config_v1_laser_marker.json",
        "config_v1_empty.json",
    ] {
        let value: Value = serde_json::from_str(&fixture(name)).expect("valid JSON");
        let keys: Vec<&str> = value
            .as_object()
            .expect("a config is a JSON object")
            .keys()
            .map(String::as_str)
            .collect();
        for k in &keys {
            assert!(
                ["format", "spindle", "laser"].contains(k),
                "{name}: top-level key `{k}` is not format, spindle or laser"
            );
        }
        assert!(
            keys.contains(&"format"),
            "{name}: the format number is written"
        );
    }
}

#[test]
fn s1b_c1_the_laser_golden_has_no_spindle_section_and_the_full_golden_has_both() {
    let laser: Value = serde_json::from_str(&fixture("config_v1_laser_marker.json")).unwrap();
    assert!(
        laser.get("laser").is_some(),
        "the laser golden has a laser section"
    );
    assert!(
        laser.get("spindle").is_none(),
        "an absent section is left out, not null"
    );

    let full: Value = serde_json::from_str(&fixture("config_v1.json")).unwrap();
    assert!(
        full.get("laser").is_some() && full.get("spindle").is_some(),
        "the full golden holds both sections"
    );
}

#[test]
fn s1b_c1_the_empty_golden_holds_no_section() {
    let empty: Value = serde_json::from_str(&fixture("config_v1_empty.json")).unwrap();
    assert!(empty.get("spindle").is_none());
    assert!(empty.get("laser").is_none());
    let config: MachineConfig = serde_json::from_str(&fixture("config_v1_empty.json")).unwrap();
    assert_eq!(serde_json::to_value(&config).unwrap()["format"], 1);
}

// S1b-C1: it holds no laser maximum power, no S maximum, no output map, no home first, no peck re-entry.
#[test]
fn s1b_c1_no_field_of_a_later_slice_or_an_excluded_setting_is_in_format_1() {
    // `air.analog.output` (the E number of today's air choice) and `max_probe_travel_mm` are
    // legitimate fields; the excluded ones are named by their full words.
    let forbidden = [
        "max_power",
        "maximum_power",
        "smax",
        "s_max",
        "s_maximum",
        "outputs",
        "output_map",
        "logical",
        "home_first",
        "peck",
        "reentry",
        "re_entry",
    ];
    for name in [
        "config_v1.json",
        "config_v1_laser_marker.json",
        "config_v1_empty.json",
    ] {
        let value: Value = serde_json::from_str(&fixture(name)).unwrap();
        let mut keys = Vec::new();
        all_keys(&value, &mut keys);
        for k in &keys {
            for f in forbidden {
                assert!(
                    !k.contains(f),
                    "{name}: key `{k}` looks like a field S1b-C1 excludes (`{f}`)"
                );
            }
        }
    }
}

// S1b-C1: an unknown field inside a known format is refused with its name and never dropped.
#[test]
fn s1b_c1_an_unknown_top_level_field_is_refused_with_its_name() {
    let mut value: Value = serde_json::from_str(&fixture("config_v1_laser_marker.json")).unwrap();
    value["zzqq_unknown"] = Value::from(7);
    let err = serde_json::from_value::<MachineConfig>(value)
        .expect_err("an unknown field must not be dropped silently");
    assert!(
        err.to_string().contains("zzqq_unknown"),
        "the error names the field: {err}"
    );
}

#[test]
fn s1b_c1_an_unknown_field_inside_a_section_is_refused_with_its_name() {
    let mut value: Value = serde_json::from_str(&fixture("config_v1_laser_marker.json")).unwrap();
    value["laser"]["zzqq_unknown"] = Value::from("x");
    let err = serde_json::from_value::<MachineConfig>(value)
        .expect_err("an unknown field in a section must be refused");
    assert!(
        err.to_string().contains("zzqq_unknown"),
        "the error names the field: {err}"
    );
}

// S1b-C1 with ADR x7wr decision 2: a config of a newer format is refused with the words of the ADR.
#[test]
fn s1b_c1_a_newer_format_is_refused_with_the_newer_version_words() {
    let mut value: Value = serde_json::from_str(&fixture("config_v1_laser_marker.json")).unwrap();
    value["format"] = Value::from(3);
    let err = serde_json::from_value::<MachineConfig>(value)
        .expect_err("format 3 is newer than this crate reads");
    let text = err.to_string();
    assert!(
        text.contains("newer version"),
        "worded as a newer version: {text}"
    );
    assert!(
        text.contains("1 to 1"),
        "names the formats read (1 to 1 while 1 is the only one): {text}"
    );
    assert!(text.contains('3'), "names the format it refused: {text}");
}

// Edge: a format number that is not a number is refused, not read as 1.
#[test]
fn edge_a_format_that_is_not_a_number_is_refused() {
    let mut value: Value = serde_json::from_str(&fixture("config_v1_laser_marker.json")).unwrap();
    value["format"] = Value::from("one");
    assert!(serde_json::from_value::<MachineConfig>(value).is_err());
}

// Edge: a config without format is not a config.
#[test]
fn edge_a_config_without_a_format_number_is_refused() {
    let mut value: Value = serde_json::from_str(&fixture("config_v1_laser_marker.json")).unwrap();
    value.as_object_mut().unwrap().remove("format");
    assert!(serde_json::from_value::<MachineConfig>(value).is_err());
}

// Edge: a doubtful header line is stored as typed (S1b-C4 says never refused; the type is lossless).
#[test]
fn edge_doubtful_text_inside_a_config_round_trips_as_typed() {
    let text = fixture("config_v1_laser_marker.json");
    let mut value: Value = serde_json::from_str(&text).unwrap();
    // A doubtful line put into every string array of the laser section is written back unchanged.
    let doubtful = "G20 G91 G18 G19 G93 {unknown} Grüße ~";
    let laser = value["laser"].as_object_mut().unwrap();
    for (_, v) in laser.iter_mut() {
        if let Some(arr) = v.as_array_mut() {
            arr.push(Value::from(doubtful));
        }
    }
    let config: MachineConfig = serde_json::from_value(value.clone())
        .expect("a doubtful line is never refused by the type");
    let back: Value = serde_json::to_value(&config).unwrap();
    assert_eq!(back, value, "the doubtful text reads back exactly as typed");
}

// Edge: a non-finite number is refused as malformed (JSON carries none; ADR x7wr decision 4).
#[test]
fn edge_a_non_finite_number_is_refused_as_malformed() {
    let text =
        fixture("config_v1_laser_marker.json").replacen("\"format\": 1", "\"format\": NaN", 1);
    assert!(serde_json::from_str::<MachineConfig>(&text).is_err());
}

// Edge: a config that uses no field of a newer format is written at the lowest format that holds it.
#[test]
fn edge_a_format_1_config_is_written_as_format_1_and_never_higher() {
    for name in [
        "config_v1.json",
        "config_v1_laser_marker.json",
        "config_v1_empty.json",
    ] {
        let config: MachineConfig = serde_json::from_str(&fixture(name)).unwrap();
        let value: Value = serde_json::to_value(&config).unwrap();
        assert_eq!(value["format"], 1, "{name} is written at format 1");
    }
}

// Edge: format 0 is no format and is refused, never read as 1.
#[test]
fn edge_format_zero_is_refused() {
    let mut value: Value = serde_json::from_str(&fixture("config_v1_laser_marker.json")).unwrap();
    value["format"] = Value::from(0);
    assert!(serde_json::from_value::<MachineConfig>(value).is_err());
}

// Plan step 1 (ProbeDistance is a unit of 1 to 1 000 mm): the boundaries are read, the outside refused.
#[test]
fn edge_probe_distance_is_read_at_its_range_bounds_and_refused_outside() {
    let base: Value = serde_json::from_str(&fixture("config_v1.json")).unwrap();
    let with_distance = |mm: f64| {
        let mut v = base.clone();
        v["spindle"]["probe"]["distance_mm"] = Value::from(mm);
        v
    };
    for ok in [1.0, 1000.0] {
        assert!(
            serde_json::from_value::<MachineConfig>(with_distance(ok)).is_ok(),
            "{ok} mm is inside the range"
        );
    }
    for bad in [0.0, 0.5, 1000.5, 2000.0, -3.0] {
        assert!(
            serde_json::from_value::<MachineConfig>(with_distance(bad)).is_err(),
            "{bad} mm is outside the range"
        );
    }
}

// Edge: a position written as a bare number is read as mm (the unit reads as a number, plan step 1).
#[test]
fn edge_units_read_and_write_as_plain_numbers() {
    let text = fixture("config_v1.json");
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["spindle"]["change"]["safe_z_mm"], Value::from(-5.0));
    assert!(
        value["spindle"]["change"]["change_at_mm"].is_array(),
        "a point is a two-number array"
    );
}
