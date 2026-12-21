use super::*;
use crate::record_envelope::record_file_name;

const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

/// The two default keys as a format 8 record writes them for the built-in pair.
const PAIR: &str = "  \"default_power_pct\": 10.0,\n  \"default_speed_mm_min\": 1000,\n";
/// The three focus pulse keys a format 8 record writes for the defaults.
const HEADS_KEY: &str = "  \"heads\": [],\n";
const FOCUS_KEYS: &str = "  \"focus_pulse\": false,\n  \"focus_pulse_power_permille\": 10,\n  \"focus_pulse_length_ms\": 300,\n";

#[test]
fn a_new_profile_writes_format_11_with_empty_sets_and_reads_back() {
    let mut profile = MachineProfile::generic_laser();
    ID.clone_into(&mut profile.id);
    let text = write_record(&profile);
    assert!(text.starts_with("{\n  \"format_version\": 11,"));
    assert!(text.contains(&format!(
        "  \"motorised_z\": false,\n  \"air_assist\": false,\n  \"output_format\": \"grbl\",\n{PAIR}{FOCUS_KEYS}  \"heads\": [],\n  \"connection\""
    )));
    assert!(text.ends_with("  },\n  \"fixture_sets\": []\n}\n"));
    assert_eq!(read_record(&record_file_name(ID), &text), Ok(profile));
}

#[test]
fn formats_1_to_4_are_older_and_above_11_newer() {
    let mut profile = MachineProfile::generic_laser();
    ID.clone_into(&mut profile.id);
    let text = write_record(&profile);
    let name = record_file_name(ID);
    for version in 1..=4 {
        let older = text.replacen(
            "\"format_version\": 11",
            &format!("\"format_version\": {version}"),
            1,
        );
        assert_eq!(read_record(&name, &older), Err(RecordError::Older));
    }
    let newer = text.replacen("\"format_version\": 11", "\"format_version\": 17", 1);
    assert_eq!(read_record(&name, &newer), Err(RecordError::Newer));
    let zero = text.replacen("\"format_version\": 11", "\"format_version\": 0", 1);
    assert_eq!(read_record(&name, &zero), Err(RecordError::Damaged));
}

#[test]
fn format_5_reads_air_assist_off_and_grbl_and_refuses_either_new_key() {
    let mut profile = MachineProfile::generic_laser();
    ID.clone_into(&mut profile.id);
    profile.values.air_assist = true;
    let text = write_record(&profile)
        .replacen(PAIR, "", 1)
        .replacen(HEADS_KEY, "", 1)
        .replacen(FOCUS_KEYS, "", 1);
    let name = record_file_name(ID);
    let five = text
        .replacen("\"format_version\": 11", "\"format_version\": 5", 1)
        .replacen(
            "  \"air_assist\": true,\n  \"output_format\": \"grbl\",\n",
            "",
            1,
        );
    let read = read_record(&name, &five).unwrap();
    assert!(!read.values.air_assist);
    assert_eq!(read.values.output_format, OutputFormat::Grbl);
    let six = text.replacen("\"format_version\": 11", "\"format_version\": 6", 1);
    for key in [
        "  \"air_assist\": true,\n",
        "  \"output_format\": \"grbl\",\n",
    ] {
        let with_key = six
            .replacen("\"format_version\": 6", "\"format_version\": 5", 1)
            .replacen(key, "", 1);
        assert_eq!(
            read_record(&name, &with_key),
            Err(RecordError::Damaged),
            "{key}"
        );
        let without = six.replacen(key, "", 1);
        assert_eq!(
            read_record(&name, &without),
            Err(RecordError::Damaged),
            "{key}"
        );
    }
    let marlin = six.replacen("\"grbl\"", "\"marlin\"", 1);
    assert_eq!(read_record(&name, &marlin), Err(RecordError::Damaged));
    assert_eq!(read_record(&name, &six).unwrap().values, profile.values);
}

#[test]
fn format_8_round_trips_the_focus_pulse_and_older_formats_read_its_defaults() {
    let mut profile = MachineProfile::generic_laser();
    ID.clone_into(&mut profile.id);
    profile.values.focus_pulse = FocusPulse {
        on: true,
        power: PulsePermille::new(25).unwrap(),
        length: PulseMs::new(500).unwrap(),
    };
    let text = write_record(&profile);
    let name = record_file_name(ID);
    assert!(text.contains(
        "  \"focus_pulse\": true,\n  \"focus_pulse_power_permille\": 25,\n  \"focus_pulse_length_ms\": 500,\n"
    ));
    assert_eq!(read_record(&name, &text), Ok(profile.clone()));
    let keys = "  \"focus_pulse\": true,\n  \"focus_pulse_power_permille\": 25,\n  \"focus_pulse_length_ms\": 500,\n";
    let seven = text
        .replacen("\"format_version\": 11", "\"format_version\": 7", 1)
        .replacen(HEADS_KEY, "", 1)
        .replacen(keys, "", 1);
    assert_eq!(
        read_record(&name, &seven).unwrap().values.focus_pulse,
        FocusPulse::default()
    );
    for key in keys.split_inclusive('\n') {
        let missing = text.replacen(key, "", 1);
        assert_eq!(
            read_record(&name, &missing),
            Err(RecordError::Damaged),
            "{key}"
        );
        let stray = text
            .replacen("\"format_version\": 11", "\"format_version\": 7", 1)
            .replacen(keys, key, 1);
        assert_eq!(
            read_record(&name, &stray),
            Err(RecordError::Damaged),
            "{key}"
        );
    }
    for (from, to) in [
        (
            "\"focus_pulse_power_permille\": 25",
            "\"focus_pulse_power_permille\": 0",
        ),
        (
            "\"focus_pulse_power_permille\": 25",
            "\"focus_pulse_power_permille\": 51",
        ),
        (
            "\"focus_pulse_length_ms\": 500",
            "\"focus_pulse_length_ms\": 49",
        ),
        (
            "\"focus_pulse_length_ms\": 500",
            "\"focus_pulse_length_ms\": 2001",
        ),
        ("\"focus_pulse\": true", "\"focus_pulse\": \"on\""),
    ] {
        let bad = text.replacen(from, to, 1);
        assert_eq!(read_record(&name, &bad), Err(RecordError::Damaged), "{to}");
    }
}

#[test]
fn s1b_c13_the_answers_make_a_format_12_record_and_round_trip() {
    use curvyo_library_core::{Answer, Drive};
    let mut profile = MachineProfile::generic_laser();
    ID.clone_into(&mut profile.id);
    let name = record_file_name(ID);
    assert!(write_record(&profile).starts_with("{\n  \"format_version\": 11,"));
    assert!(!write_record(&profile).contains("shape"));
    assert!(profile.shape.set("drive_x", "belt") && profile.shape.set("kinematics", "unknown"));
    let text = write_record(&profile);
    assert!(text.starts_with("{\n  \"format_version\": 12,"));
    assert!(text.contains("\"shape\": {\n    \"drive_x\": \"belt\","));
    let read = read_record(&name, &text).unwrap();
    assert_eq!(read, profile);
    assert_eq!(read.shape.drive_x, Some(Answer::Known(Drive::Belt)));
    assert_eq!(write_record(&read), text, "read, write is the identity");
    let eleven = text.replacen("\"format_version\": 12", "\"format_version\": 11", 1);
    assert_eq!(read_record(&name, &eleven), Err(RecordError::Damaged));
    let bad = text.replacen("\"belt\"", "\"magic\"", 1);
    assert_eq!(read_record(&name, &bad), Err(RecordError::Damaged));
}

#[test]
fn s4c_c13_points_make_a_format_14_record_written_only_with_points_and_round_trip() {
    use curvyo_library_core::{MachineMm, ReferencePoint};
    let mut profile = MachineProfile::generic_laser();
    ID.clone_into(&mut profile.id);
    let name = record_file_name(ID);
    let plain = write_record(&profile);
    assert!(plain.starts_with("{\n  \"format_version\": 11,") && !plain.contains("points"));
    profile
        .points
        .add(ReferencePoint {
            name: "Corner".to_owned(),
            x: MachineMm(-10.0),
            y: MachineMm(-20.0),
            z: None,
        })
        .unwrap();
    let text = write_record(&profile);
    assert!(text.starts_with("{\n  \"format_version\": 14,"), "{text}");
    assert!(text.contains("\"points\": ["));
    assert!(!text.contains("\"z\""), "a point without Z writes no Z");
    let read = read_record(&name, &text).unwrap();
    assert_eq!(read, profile);
    assert_eq!(write_record(&read), text, "read, write is the identity");
    let thirteen = text.replacen("\"format_version\": 14", "\"format_version\": 13", 1);
    assert_eq!(read_record(&name, &thirteen), Err(RecordError::Damaged));
    assert!(read_record(&name, &plain).unwrap().points.is_empty());
}

#[test]
fn the_choice_file_round_trips() {
    let text = write_choice(ID);
    assert_eq!(
        text,
        format!("{{\n  \"format_version\": 1,\n  \"last_picked\": \"{ID}\"\n}}\n")
    );
    assert_eq!(read_choice(&text).as_deref(), Some(ID));
    assert_eq!(read_choice("{"), None);
    assert_eq!(
        read_choice(r#"{"format_version": 2, "last_picked": "x"}"#),
        None
    );
}
