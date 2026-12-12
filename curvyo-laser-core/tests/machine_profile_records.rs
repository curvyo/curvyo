//! The machine profile record goldens of `tests/fixtures/machine_profiles/`: record format 8 with
//! the focus pulse reads and writes back byte for byte, format 7 with the default pair
//! (`specs/0150`, tested in `operation_defaults_0150.rs`) and format 6 with air assist and the
//! output format read (the pulse's defaults) and write as format 8, format 5 with named fixture
//! sets reads (air assist off, GRBL) and writes as format 8, every damage case is damaged,
//! a newer record is newer, and every record of formats 1 to 4 is skipped as older
//! (`specs/0113-fixture-sets-and-pins` criteria 10, 39 to 41; ADR 0060 §1 to §4, §9;
//! `specs/0029-laser-job-preview-and-output` criteria 25, 32, 39; ADR 0065 §3, §6).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

use std::path::PathBuf;

use curvyo_document_core::JobRole;
use curvyo_laser_core::{
    FocusPulse, MAX_RECORD_BYTES, MAX_RECORD_FIXTURES, MAX_RECORD_JOBS, MAX_RECORD_SETS,
    MAX_RECORD_SLOTS, MAX_RECORD_TARGETS, MachineProfiles, OutputFormat, PulseMs, PulsePermille,
    RecordError, read_record, record_file_name, write_record,
};

const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

fn golden(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/machine_profiles")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

fn read(name: &str) -> Result<curvyo_laser_core::MachineProfile, RecordError> {
    read_record(&record_file_name(ID), &golden(name))
}

/// The three focus pulse keys of record format 8 at their defaults (`specs/0118` adrs P7).
const FOCUS_KEYS: &str = "  \"focus_pulse\": false,\n  \"focus_pulse_power_permille\": 10,\n  \"focus_pulse_length_ms\": 300,\n";

/// The format 8 text a format 5, 6 or 7 golden writes: the version, the two keys of ADR 0065 §3
/// (off and GRBL) and the built-in default pair (`specs/0150`) when absent, and the focus pulse's
/// defaults before `connection`.
fn as_format_8(old: &str) -> String {
    let at = old.find("  \"connection\"").unwrap();
    let (head, tail) = old.split_at(at);
    let output = if head.contains("\"air_assist\"") {
        ""
    } else {
        "  \"air_assist\": false,\n  \"output_format\": \"grbl\",\n"
    };
    let pair = if head.contains("\"default_power_pct\"") {
        ""
    } else {
        "  \"default_power_pct\": 10.0,\n  \"default_speed_mm_min\": 1000,\n"
    };
    let head = head
        .replacen("\"format_version\": 5", "\"format_version\": 11", 1)
        .replacen("\"format_version\": 6", "\"format_version\": 11", 1)
        .replacen("\"format_version\": 7", "\"format_version\": 11", 1);
    format!("{head}{output}{pair}{FOCUS_KEYS}{HEADS_KEY}{tail}")
}

/// The `heads` key record format 10 writes after the motion keys and before `connection`.
const HEADS_KEY: &str = "  \"heads\": [],\n";

/// The format 10 text of a record text of format 8 or 9 (no heads).
fn as_format_10(old: &str) -> String {
    let at = old.find("  \"connection\"").unwrap();
    let (head, tail) = old.split_at(at);
    let head = head
        .replacen("\"format_version\": 8", "\"format_version\": 11", 1)
        .replacen("\"format_version\": 9", "\"format_version\": 11", 1);
    format!("{head}{HEADS_KEY}{tail}")
}

#[test]
fn format_6_air_assist_and_output_format_read_and_write_as_format_8() {
    let text = golden("format6_air_assist.json");
    let profile = read("format6_air_assist.json").unwrap();
    assert!(profile.values.air_assist);
    assert_eq!(profile.values.output_format, OutputFormat::Grbl);
    assert_eq!(profile.values.focus_pulse, FocusPulse::default());
    assert_eq!(
        write_record(&profile),
        as_format_8(&text),
        "any write upgrades to 8"
    );
    let five = read("format5_fixture_sets.json").unwrap();
    assert!(!five.values.air_assist, "format 5 reads air assist off");
    assert_eq!(five.values.output_format, OutputFormat::Grbl);
    assert_eq!(
        write_record(&five),
        as_format_8(&golden("format5_fixture_sets.json")),
        "any write upgrades to 8"
    );
}

#[test]
fn either_new_key_in_format_5_and_an_unknown_output_format_damage_the_record() {
    for case in [
        "format5_air_assist_key.json",
        "format5_output_format_key.json",
        "format6_unknown_output_format.json",
        "format6_focus_pulse_key.json",
    ] {
        assert_eq!(read(case), Err(RecordError::Damaged), "{case}");
    }
}

#[test]
fn format_8_with_the_focus_pulse_reads_and_writes_back_byte_for_byte() {
    let text = golden("format8_focus_pulse.json");
    let profile = read("format8_focus_pulse.json").unwrap();
    assert_eq!(
        profile.values.focus_pulse,
        FocusPulse {
            on: true,
            power: PulsePermille::new(25).unwrap(),
            length: PulseMs::new(500).unwrap(),
        }
    );
    assert_eq!(write_record(&profile), as_format_10(&text));
}

#[test]
fn format_5_sets_read_in_order_and_write_back_byte_for_byte() {
    let text = golden("format5_fixture_sets.json");
    let profile = read("format5_fixture_sets.json").unwrap();
    let names: Vec<&str> = profile
        .fixture_sets
        .iter()
        .map(|set| set.name.as_str())
        .collect();
    assert_eq!(names, ["Bed", "Coaster jig", "Empty"]);
    assert!(profile.fixture_sets[2].fixtures.is_empty(), "an empty set");
    let bed = &profile.fixture_sets[0].fixtures;
    assert_eq!(bed[1].slots.len(), 2);
    assert_eq!(bed[1].jobs[0].targets.len(), 3);
    let screw = &bed[2];
    assert_eq!(screw.params["columns"], 4);
    assert_eq!(screw.params["mark_mm"], 3.0);
    let roles: Vec<Option<JobRole>> = screw.jobs.iter().map(|job| job.role).collect();
    assert_eq!(
        roles,
        [None, Some(JobRole::CentreMark), Some(JobRole::Diameters)],
        "the 0103 job stays beside the role jobs"
    );
    let pin = &profile.fixture_sets[1].fixtures[0];
    assert_eq!(pin.kind, "curvyo.laser/pin");
    assert_eq!(pin.params["diameter_mm"], 6.0);
    assert_eq!(pin.jobs[1].role, Some(JobRole::Diameters));
    assert!(profile.values.motorised_z);
    assert_eq!(write_record(&profile), as_format_8(&text));
    assert!(!text.contains("on_page") && !text.contains("output") && !text.contains("active"));
    // 2026-11-16 (ADR 0060 §1 amended): ids everywhere, a locked set and a locked fixture.
    assert!(profile.fixture_sets[1].locked && !profile.fixture_sets[0].locked);
    assert!(bed[1].locked && !bed[0].locked);
    assert!(profile.fixture_sets.iter().all(|set| !set.id.is_empty()));
    assert!(
        profile
            .fixture_sets
            .iter()
            .flat_map(|set| &set.fixtures)
            .all(|f| !f.id.is_empty() && f.jobs.iter().all(|j| !j.id.is_empty()))
    );
}

#[test]
fn the_maximal_sets_read_and_fit_the_record_limit() {
    let text = golden("format5_max_sets.json");
    assert!(text.len() > 128 * 1024 && text.len() <= MAX_RECORD_BYTES);
    let profile = read("format5_max_sets.json").unwrap();
    let fixtures = || profile.fixture_sets.iter().flat_map(|set| &set.fixtures);
    let slots: usize = fixtures().map(|f| f.slots.len()).sum();
    let jobs: usize = fixtures().map(|f| f.jobs.len()).sum();
    let targets: usize = fixtures()
        .flat_map(|f| &f.jobs)
        .map(|j| j.targets.len())
        .sum();
    assert_eq!(
        (
            profile.fixture_sets.len(),
            fixtures().count(),
            slots,
            jobs,
            targets
        ),
        (
            MAX_RECORD_SETS,
            MAX_RECORD_FIXTURES,
            MAX_RECORD_SLOTS,
            MAX_RECORD_JOBS,
            MAX_RECORD_TARGETS
        )
    );
    assert_eq!(write_record(&profile), as_format_8(&text));
    let one_more = text.replacen(
        "\"targets\": [\n",
        "\"targets\": [\n            \"clamp\",\n",
        1,
    );
    assert_ne!(one_more, text);
    assert_eq!(
        read_record(&record_file_name(ID), &one_more),
        Err(RecordError::Damaged),
        "401 targets"
    );
}

#[test]
fn a_damaged_role_pin_id_or_a_fixtures_or_active_key_damages_the_record() {
    for case in [
        "format5_damaged_role.json",
        "format5_damaged_pin.json",
        "format5_fixtures_key.json",
        // 2026-11-16 (ADR 0060 §1, §9 amended): a repeated id, a missing id, an `active` key.
        "format5_duplicate_id.json",
        "format5_missing_id.json",
        "format5_active_key.json",
    ] {
        assert_eq!(read(case), Err(RecordError::Damaged), "{case}");
    }
    let text = golden("format5_fixture_sets.json");
    for (from, to, why) in [
        (
            "\"pin.circle\"",
            "\"pin.marks\"",
            "a role job with other ticks",
        ),
        (
            "\"role\": \"diameters\"",
            "\"role\": \"edges\"",
            "an unknown role",
        ),
        ("\"name\": \"Empty\"", "\"name\": \"\"", "an empty set name"),
        ("\"columns\": 2", "\"columns\": 0", "a count of 0"),
        ("\"columns\": 4", "\"columns\": 401", "a count above 50"),
        ("\"slot:1\"", "\"slot:2\"", "a slot out of range"),
    ] {
        let damaged = text.replacen(from, to, 1);
        assert_ne!(damaged, text, "{why}");
        assert_eq!(
            read_record(&record_file_name(ID), &damaged),
            Err(RecordError::Damaged),
            "{why}"
        );
    }
    let turned = text.replacen(
        "            1.0,\n            0.0,\n            0.0,\n            1.0,\n            200.0,",
        "            0.0,\n            1.0,\n            -1.0,\n            0.0,\n            200.0,",
        1,
    );
    assert_ne!(turned, text);
    assert_eq!(
        read_record(&record_file_name(ID), &turned),
        Err(RecordError::Damaged),
        "a pin that turns"
    );
}

#[test]
fn every_record_of_formats_1_to_4_is_skipped_as_older() {
    for case in [
        "format1_full_record.json",
        "format2_fixtures.json",
        "format2_damaged_fixture.json",
        "format2_damaged_screw.json",
        "format2_damaged_matrix.json",
        "format2_unknown_kind.json",
        "format2_over_limit.json",
        "format2_jobs_key.json",
        "format3_fixture_jobs.json",
        "format3_max_set.json",
        "format3_damaged_token.json",
        "format3_output_key.json",
        "format3_motorised_z_key.json",
        "format4_motorised_z.json",
    ] {
        assert_eq!(read(case), Err(RecordError::Older), "{case}");
    }
    let library =
        MachineProfiles::load(&[(record_file_name(ID), golden("format4_motorised_z.json"))]);
    assert_eq!(
        library.load_notices(),
        ["1 profile has an older format. It was left as it is."]
    );
    assert!(library.is_skipped(ID) && library.find(ID).is_none());
}

#[test]
fn every_damage_case_is_damaged_and_a_newer_record_is_newer() {
    for case in [
        "damaged_not_json.json",
        "damaged_wrong_type.json",
        "damaged_out_of_range.json",
        "damaged_unknown_key.json",
        "damaged_id_mismatch.json",
    ] {
        assert_eq!(read(case), Err(RecordError::Damaged), "{case}");
    }
    let big = format!(
        "{}{}",
        golden("generic_laser_copy.json"),
        " ".repeat(MAX_RECORD_BYTES)
    );
    assert_eq!(
        read_record(&record_file_name(ID), &big),
        Err(RecordError::Damaged)
    );
    assert_eq!(read("newer_format.json"), Err(RecordError::Newer));
    let without = golden("generic_laser_copy.json").replace("  \"motorised_z\": false,\n", "");
    let name = "0f0e0d0c-0b0a-4908-8706-050403020100.json";
    assert_eq!(read_record(name, &without), Err(RecordError::Damaged));
    let no_sets = golden("generic_laser_copy.json").replace(",\n  \"fixture_sets\": []", "");
    assert_eq!(read_record(name, &no_sets), Err(RecordError::Damaged));
}

#[test]
fn a_duplicated_built_in_reads_as_a_user_profile() {
    let text = golden("generic_laser_copy.json");
    let name = "0f0e0d0c-0b0a-4908-8706-050403020100.json";
    let profile = read_record(name, &text).unwrap();
    assert_eq!(profile.values.name, "Generic laser copy");
    assert!(!profile.is_builtin());
    assert_eq!(
        write_record(&profile),
        as_format_8(&text),
        "format 7 writes as format 8 with the pulse's defaults"
    );
}

/// ADR 0097 §4 (amends ADR 0038 decision 3): `kind` is read first. A profile of another known
/// family, at any version, is skipped without a notice and never written; an unknown kind reads
/// as newer.
#[test]
fn another_family_is_skipped_silently_and_an_unknown_kind_is_newer() {
    assert_eq!(read("damaged_kind.json"), Err(RecordError::OtherFamily));
    let laser = golden("generic_laser_copy.json");
    let id = "0f0e0d0c-0b0a-4908-8706-050403020100";
    let name = record_file_name(id);
    let cutter = laser
        .replacen("\"kind\": \"laser\"", "\"kind\": \"cutter\"", 1)
        .replacen("\"format_version\": 7", "\"format_version\": 11", 1);
    assert_eq!(read_record(&name, &cutter), Err(RecordError::OtherFamily));
    let plasma = laser.replacen("\"kind\": \"laser\"", "\"kind\": \"plasma\"", 1);
    assert_eq!(read_record(&name, &plasma), Err(RecordError::Newer));
    let library = MachineProfiles::load(&[(name, cutter)]);
    assert_eq!(library.load_notices(), Vec::<String>::new());
    assert!(library.is_skipped(id) && library.find(id).is_none());
}

/// `specs/0174` J17: record format 9 holds Rapid and Acceleration with the fields a read set; it
/// reads and writes back byte for byte; format 8 reads all of them absent; a motion key in an
/// older record, or an unknown or repeated name in the list, is damage.
#[test]
fn format_9_with_the_motion_fields_reads_and_writes_back_byte_for_byte() {
    use curvyo_laser_core::{Acceleration, FeedRate, ReadField};
    let text = golden("format9_motion.json");
    let profile = read("format9_motion.json").unwrap();
    assert_eq!(profile.values.rapid_x, FeedRate::new(20040));
    assert_eq!(profile.values.acceleration_y, Acceleration::new(1800));
    assert!(profile.read_from_machine.contains(&ReadField::MaxPower));
    assert!(!profile.read_from_machine.contains(&ReadField::WorkArea));
    assert_eq!(write_record(&profile), as_format_10(&text));
    assert!(profile.entered_over_read.contains(&ReadField::WorkArea));
    let eight = read("format8_focus_pulse.json").unwrap();
    assert_eq!(eight.values.rapid_x, None);
    assert_eq!(eight.values.acceleration_x, None);
    assert!(eight.read_from_machine.is_empty());
    let name = record_file_name(ID);
    let as_8 = text.replacen("\"format_version\": 9", "\"format_version\": 8", 1);
    assert_eq!(read_record(&name, &as_8), Err(RecordError::Damaged));
    for bad in [
        text.replacen("\"max_power\"", "\"speed\"", 1),
        text.replacen("\"rapid_y\"", "\"rapid_x\"", 1),
        text.replacen("\"rapid_x_mm_min\": 20040", "\"rapid_x_mm_min\": 0", 1),
        text.replacen(
            "\"acceleration_x_mm_s2\": 2000",
            "\"acceleration_x_mm_s2\": 9",
            1,
        ),
    ] {
        assert_eq!(read_record(&name, &bad), Err(RecordError::Damaged));
    }
}

/// `specs/qg91-machine-heads` criteria 3, 10, 11: record format 10 holds the heads in order, the
/// golden reads and writes back byte for byte, the first head is the default, formats 5 to 9 read
/// none and the key in one of them, or a damaged head, damages the record.
#[test]
fn format_10_with_three_heads_reads_and_writes_back_byte_for_byte() {
    use curvyo_laser_core::OpticalPower;
    let text = golden("format10_heads.json");
    let profile = read("format10_heads.json").unwrap();
    let heads = &profile.values.heads;
    let names: Vec<&str> = heads.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(names, ["LU3-40A 40 W", "LU3-40A 20 W", "Laser 10 W"]);
    assert_eq!(heads[0].optical_power, OpticalPower::from_tenths(400));
    assert_eq!(
        heads[0].max_feed.map(curvyo_laser_core::FeedRate::get),
        Some(18_000)
    );
    assert_eq!(heads[2].max_feed, None, "an empty feed is the machine's");
    assert_eq!(
        profile.values.active_head(None).unwrap().name,
        "LU3-40A 40 W"
    );
    assert_eq!(
        write_record(&profile),
        text.replacen("\"format_version\": 10", "\"format_version\": 11", 1),
        "written back as format 11, otherwise byte for byte"
    );

    let old = read("format9_motion.json").unwrap();
    assert!(old.values.heads.is_empty(), "format 9 reads no heads");

    let name = record_file_name(ID);
    let nine = text.replacen("\"format_version\": 10", "\"format_version\": 9", 1);
    assert_eq!(read_record(&name, &nine), Err(RecordError::Damaged));
    let without = text.replacen(
        &text[text.find("  \"heads\"").unwrap()..text.find("  \"connection\"").unwrap()],
        "",
        1,
    );
    assert_eq!(read_record(&name, &without), Err(RecordError::Damaged));
    for (from, to) in [
        ("\"name\": \"Laser 10 W\"", "\"name\": \"  \""),
        ("\"optical_power_w\": 40.0", "\"optical_power_w\": \"40 W\""),
        ("\"optical_power_w\": 40.0", "\"optical_power_w\": 0.0"),
        ("\"optical_power_w\": 40.0", "\"optical_power_w\": 1000.1"),
        (
            "\"max_feed_mm_per_min\": 18000",
            "\"max_feed_mm_per_min\": 0",
        ),
        (
            "c1a00000-0000-4000-8000-000000000002",
            "c1a00000-0000-4000-8000-000000000001",
        ),
        ("c1a00000-0000-4000-8000-000000000003", "not an id"),
        (
            "\"name\": \"Laser 10 W\"",
            "\"name\": \"Laser 10 W\", \"spot_mm\": 0.1",
        ),
    ] {
        let bad = text.replacen(from, to, 1);
        assert_eq!(read_record(&name, &bad), Err(RecordError::Damaged), "{to}");
    }
}

/// Criterion 2: at most 16 heads; a 17th in a record is damage.
#[test]
fn a_record_with_seventeen_heads_is_damaged() {
    let mut profile = read("format10_heads.json").unwrap();
    profile.values.heads.clear();
    for n in 0..17_u8 {
        profile.values.heads.push(curvyo_laser_core::Head {
            id: curvyo_laser_core::new_record_id([n + 1; 16]),
            name: format!("Head {n}"),
            optical_power: None,
            max_feed: None,
            spot: None,
        });
    }
    let text = write_record(&profile);
    assert_eq!(
        read_record(&record_file_name(ID), &text),
        Err(RecordError::Damaged)
    );
    profile.values.heads.pop();
    let text = write_record(&profile);
    assert_eq!(read_record(&record_file_name(ID), &text), Ok(profile));
}
