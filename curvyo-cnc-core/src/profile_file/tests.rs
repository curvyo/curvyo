use super::*;
use crate::builtins::GENERIC_GRBL_ROUTER;

const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";

fn user() -> CncProfile {
    let mut profile = GENERIC_GRBL_ROUTER.profile();
    profile.id = ID.to_owned();
    profile.modified = 1_700_000_000_000;
    profile.values.name = "My router".to_owned();
    profile.values.connection.connector_address = "192.168.1.20:7461".to_owned();
    profile
}

/// The test double of the laser's set reader (the real one is passed in by the editor,
/// `curvyo-editor-wasm/src/session/cnc/tests.rs`): sets of id, name and Lock, no fixtures;
/// an empty name is damage.
#[allow(clippy::needless_pass_by_value, reason = "the shape of `ReadSets`")]
fn read_sets(value: serde_json::Value) -> Option<Vec<FixtureSetRecord>> {
    value
        .as_array()?
        .iter()
        .map(|set| {
            let text = |key: &str| set.get(key).and_then(serde_json::Value::as_str);
            let name = text("name").filter(|name| !name.is_empty())?;
            Some(FixtureSetRecord {
                id: text("id")?.to_owned(),
                name: name.to_owned(),
                locked: set.get("locked")?.as_bool()?,
                fixtures: Vec::new(),
            })
        })
        .collect()
}

/// The test double of the laser's set writer.
fn write_sets(sets: &[FixtureSetRecord]) -> serde_json::Value {
    sets.iter()
        .map(|set| serde_json::json!({"id": set.id, "name": set.name, "locked": set.locked}))
        .collect()
}

fn read_text(file_name: &str, text: &str) -> Result<CncProfile, RecordError> {
    read_record(file_name, text, read_sets)
}

fn write_text(profile: &CncProfile) -> String {
    write_record(profile, write_sets)
}

/// `specs/0161-cnc-output` criterion 22: a CNC record holds fixture sets.
fn sets() -> Vec<FixtureSetRecord> {
    let text =
        r#"[{"id": "00000000-0000-4000-8000-000000000001", "name": "Bed", "locked": false}]"#;
    read_sets(serde_json::from_str(text).unwrap()).unwrap()
}

#[test]
fn a_format_10_record_holds_fixture_sets_and_a_format_9_record_none() {
    let mut profile = user();
    profile.fixture_sets = sets();
    let text = write_text(&profile);
    assert!(text.contains("\"format_version\": 14"), "{text}");
    let read = read_text(&record_file_name(ID), &text).unwrap();
    assert_eq!(read.fixture_sets, profile.fixture_sets);
    assert_eq!(write_text(&read), text);
    assert_eq!(MAX_RECORD_BYTES, 256 * 1024, "the shared limit");
    let mut nine = serde_json::from_str::<serde_json::Value>(&write_text(&user())).unwrap();
    nine["format_version"] = 9.into();
    let fields = nine.as_object_mut().unwrap();
    let _ = fields.remove("fixture_sets");
    let _ = fields.remove("spindle_min_rpm");
    for key in CHANGE_KEYS {
        let _ = fields.remove(key);
    }
    let nine = serde_json::to_string(&nine).unwrap();
    let read = read_text(&record_file_name(ID), &nine).unwrap();
    assert_eq!(read.fixture_sets, []);
    let damaged = text.replace("\"Bed\"", "\"\"");
    assert_eq!(
        read_text(&record_file_name(ID), &damaged),
        Err(RecordError::Damaged),
        "a set without a name"
    );
}

const CHANGE_KEYS: [&str; 6] = [
    "change_height_mm",
    "spin_up_s",
    "probe",
    "probe_plate_mm",
    "probe_feed_mm_min",
    "probe_distance_mm",
];

/// `specs/0161-cnc-output` criterion 82: format 11 holds the change values; a format 10
/// record reads as Probe off, Change height 30 mm (held to the Z travel), Spin-up 3 s.
#[test]
fn c82_a_format_11_record_holds_the_change_values_and_format_10_reads_the_defaults() {
    let mut profile = user();
    profile.values.change.probe = true;
    profile.values.change.plate = crate::units::PlateMm::new(12.5).unwrap();
    let text = write_text(&profile);
    for key in CHANGE_KEYS {
        assert!(text.contains(&format!("\"{key}\"")), "{key}");
    }
    assert_eq!(read_text(&record_file_name(ID), &text).unwrap(), profile);
    let mut ten = serde_json::from_str::<serde_json::Value>(&text).unwrap();
    ten["format_version"] = 10.into();
    ten["z_travel_mm"] = 20.0.into();
    let with_keys = serde_json::to_string(&ten).unwrap();
    assert_eq!(
        read_text(&record_file_name(ID), &with_keys),
        Err(RecordError::Damaged),
        "a change key below format 11"
    );
    let fields = ten.as_object_mut().unwrap();
    let _ = fields.remove("spindle_min_rpm");
    for key in CHANGE_KEYS {
        let _ = fields.remove(key);
    }
    let ten = serde_json::to_string(&ten).unwrap();
    let read = read_text(&record_file_name(ID), &ten).unwrap();
    assert!(!read.values.change.probe);
    assert_eq!(read.values.change.change_height.as_mm(), 20.0);
    assert_eq!(read.values.change.spin_up.get(), 3.0);
    let mut missing = serde_json::from_str::<serde_json::Value>(&text).unwrap();
    let _ = missing.as_object_mut().unwrap().remove("spin_up_s");
    let missing = serde_json::to_string(&missing).unwrap();
    assert_eq!(
        read_text(&record_file_name(ID), &missing),
        Err(RecordError::Damaged)
    );
}

#[test]
fn a_record_writes_format_14_of_kind_cnc_and_reads_back() {
    let mut profile = user();
    profile.values.output_format = OutputFormat::LinuxCnc;
    let text = write_text(&profile);
    assert!(text.contains("\"format_version\": 14"), "{text}");
    assert!(text.contains("\"output_format\": \"linuxcnc\""), "{text}");
    assert!(text.contains("\"kind\": \"cnc\""));
    let read = read_text(&record_file_name(ID), &text).unwrap();
    assert_eq!(read, profile);
    assert_eq!(write_text(&read), text);
}

/// `specs/hhhm-cnc-materials` criterion 10: format 13 holds the spindle minimum; an earlier
/// record reads 0 and refuses the key; a minimum above the maximum is damage; equal is fine.
#[test]
fn c10_format_13_holds_the_spindle_minimum_and_earlier_records_read_0() {
    let mut profile = user();
    profile.values.spindle_min = Rpm::new(2_000).unwrap();
    profile.values.spindle_max = Rpm::new(24_000).unwrap();
    let text = write_text(&profile);
    assert!(text.contains("\"spindle_min_rpm\": 2000"), "{text}");
    let name = record_file_name(ID);
    assert_eq!(read_text(&name, &text).unwrap(), profile);
    let twelve = text.replace("\"format_version\": 14", "\"format_version\": 12");
    assert_eq!(
        read_text(&name, &twelve),
        Err(RecordError::Damaged),
        "the key below 13"
    );
    let without = twelve.replace("  \"spindle_min_rpm\": 2000,\n", "");
    assert_eq!(
        read_text(&name, &without).unwrap().values.spindle_min.get(),
        0
    );
    let missing = text.replace("  \"spindle_min_rpm\": 2000,\n", "");
    assert_eq!(
        read_text(&name, &missing),
        Err(RecordError::Damaged),
        "required from 13"
    );
    let above = text.replace("\"spindle_min_rpm\": 2000", "\"spindle_min_rpm\": 24001");
    assert_eq!(read_text(&name, &above), Err(RecordError::Damaged));
    let equal = text.replace("\"spindle_min_rpm\": 2000", "\"spindle_min_rpm\": 24000");
    assert_eq!(
        read_text(&name, &equal).unwrap().values.spindle_min.get(),
        24_000
    );
}

#[test]
fn s1b_c13_the_answers_make_a_format_15_record_and_round_trip() {
    let mut profile = user();
    let name = record_file_name(ID);
    let plain = write_text(&profile);
    assert!(plain.contains("\"format_version\": 14") && !plain.contains("shape"));
    assert!(profile.shape.set("rigidity", "rigid") && profile.shape.set("drive_z", "ball_screw"));
    let text = write_text(&profile);
    assert!(text.contains("\"format_version\": 15"), "{text}");
    assert!(text.contains("\"shape\": {"));
    let read = read_text(&name, &text).unwrap();
    assert_eq!(read, profile);
    assert_eq!(write_text(&read), text);
    let fourteen = text.replace("\"format_version\": 15", "\"format_version\": 14");
    assert_eq!(read_text(&name, &fourteen), Err(RecordError::Damaged));
}

#[test]
fn s4c_c13_points_make_a_format_17_record_written_only_with_points_and_round_trip() {
    use curvyo_library_core::{MachineMm, ReferencePoint};
    let mut profile = user();
    let name = record_file_name(ID);
    let plain = write_text(&profile);
    assert!(plain.contains("\"format_version\": 14") && !plain.contains("points"));
    profile
        .points
        .add(ReferencePoint {
            name: "Sensor".to_owned(),
            x: MachineMm(-12.5),
            y: MachineMm(-30.0),
            z: Some(MachineMm(-5.0)),
        })
        .unwrap();
    let text = write_text(&profile);
    assert!(text.contains("\"format_version\": 17"), "{text}");
    assert!(text.contains("\"points\": ["));
    let read = read_text(&name, &text).unwrap();
    assert_eq!(read, profile);
    assert_eq!(write_text(&read), text);
    let sixteen = text.replace("\"format_version\": 17", "\"format_version\": 16");
    assert_eq!(read_text(&name, &sixteen), Err(RecordError::Damaged));
    // An older record opens unchanged, with no points.
    assert!(read_text(&name, &plain).unwrap().points.is_empty());
    let bad = text.replace("\"Sensor\"", "\"\"");
    assert_eq!(read_text(&name, &bad), Err(RecordError::Damaged));
}

#[test]
fn another_family_a_damaged_and_a_newer_record_are_skipped() {
    let name = record_file_name(ID);
    let cutter = format!(r#"{{"format_version": 10, "id": "{ID}", "kind": "cutter"}}"#);
    assert_eq!(read_text(&name, &cutter), Err(RecordError::OtherFamily));
    let damaged = write_text(&user()).replace("\"grbl\"", "\"fanuc\"");
    assert_eq!(read_text(&name, &damaged), Err(RecordError::Damaged));
    let newer = write_text(&user()).replace("\"format_version\": 14", "\"format_version\": 23");
    assert_eq!(read_text(&name, &newer), Err(RecordError::Newer));
}

#[test]
fn the_newer_record_wins_a_merge() {
    let local = user();
    let mut incoming = user();
    incoming.modified += 1;
    let (local, incoming) = (write_text(&local), write_text(&incoming));
    assert_eq!(
        merge_cnc_record(ID, &incoming, Some(&local), read_sets),
        RecordMerge::IncomingWins {
            loser: Some(local.clone())
        }
    );
}

#[test]
fn cac8_c41_a_tool_table_copy_makes_a_format_21_record_kept_opaque() {
    let name = record_file_name(ID);
    let plain = write_text(&user());
    assert!(!plain.contains("tool_table"), "{plain}");
    assert!(plain.contains("\"format_version\": 14"), "{plain}");
    assert_eq!(read_text(&name, &plain).unwrap().tool_table, None);

    let table = serde_json::json!({
        "format": 1,
        "tools": [{ "number": 7, "tool_id": "t-7", "name": "Flat 3 mm", "future": [1, 2] }]
    });
    let mut profile = user();
    profile.tool_table = Some(table.clone());
    let text = write_text(&profile);
    assert!(text.contains("\"format_version\": 21"), "{text}");
    let read = read_text(&name, &text).unwrap();
    assert_eq!(read.tool_table, Some(table));
    assert_eq!(write_text(&read), text, "read, write, read is the identity");

    // A 20 record (a travel, no table) reads with no table and stays format 20.
    profile.tool_table = None;
    profile.travel_taken = Some(curvyo_document_core::DocumentSize::from_mm(300.0, 400.0));
    let twenty = write_text(&profile);
    assert!(twenty.contains("\"format_version\": 20"), "{twenty}");
    assert_eq!(read_text(&name, &twenty).unwrap().tool_table, None);
}

#[test]
fn cac8_c41_a_tool_table_below_format_21_or_not_an_object_is_damaged() {
    let name = record_file_name(ID);
    let mut profile = user();
    profile.tool_table = Some(serde_json::json!({ "format": 1, "tools": [] }));
    let text = write_text(&profile);
    let older = text.replacen("\"format_version\": 21", "\"format_version\": 20", 1);
    assert_eq!(read_text(&name, &older), Err(RecordError::Damaged));
    profile.tool_table = Some(serde_json::json!([1]));
    assert_eq!(
        read_text(&name, &write_text(&profile)),
        Err(RecordError::Damaged)
    );
    let newer = text.replacen("\"format_version\": 21", "\"format_version\": 23", 1);
    assert_eq!(read_text(&name, &newer), Err(RecordError::Newer));
}
