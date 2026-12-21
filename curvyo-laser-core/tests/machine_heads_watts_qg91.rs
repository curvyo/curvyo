//! `specs/qg91-machine-heads` slices 2 and 3 in the records: material record 6 with the watts a
//! set was saved for (criteria 16, 24, 25), the laser record 11 and the page copy with a head's
//! spot size (criteria 26, 30, 31), and the remembered watts in `op_settings` (criteria 15, 24).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

use std::path::PathBuf;

use curvyo_laser_core::library::{
    MaterialRead, RecordFileError, Stamp, load_record, read_record as read_material,
    write_record as write_material,
};
use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::settings::{
    CellIndex, PickKind, SetKind, SettingsDamage, SettingsRead, StoredSettings, read_settings,
};
use curvyo_laser_core::{
    DefaultNumbers, MachineProfile, OpticalPower, ProfileCopy, RecordError, SpotSize, read_copy,
    read_record, record_file_name, write_copy, write_record,
};
use serde_json::json;

const MATERIAL_ID: &str = "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c";
const DIODE: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";

fn fixture(dir: &str, name: &str) -> String {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "tests/fixtures", dir, name]
        .iter()
        .collect();
    std::fs::read_to_string(path).unwrap()
}

fn material_file() -> String {
    format!("{MATERIAL_ID}.json")
}

fn watts(tenths: u32) -> OpticalPower {
    OpticalPower::from_tenths(tenths).unwrap()
}

/// Criteria 16, 24: format 6 keeps the watts on a set and a pick set and writes back byte for
/// byte; a set without them keeps none.
#[test]
fn material_format_6_round_trips_the_watts_of_a_set_and_a_pick_set() {
    let text = fixture("materials", "format6_set_for_w.json");
    let material = read_material(&material_file(), &text).unwrap();
    assert_eq!(
        material.set_for(DIODE, SetKind::Cut).unwrap().set_for_w,
        Some(watts(200))
    );
    assert_eq!(
        material.set_for(DIODE, SetKind::Engrave).unwrap().set_for_w,
        None
    );
    assert_eq!(
        material
            .pick_set(DIODE, SetKind::Cut, PickKind::Fastest)
            .unwrap()
            .set_for_w,
        Some(watts(105))
    );
    assert_eq!(write_material(&material), text);
}

/// Criterion 24: a format 5 record reads unchanged with no watts; the key in a format 5 record
/// is damage; a bad number is damage; format 7 is newer and skipped (never overwritten).
#[test]
fn older_records_read_without_watts_and_the_key_needs_format_6() {
    let five = fixture("materials", "format5_picks.json");
    let material = read_material(&material_file(), &five).unwrap();
    assert!(
        material
            .lasers
            .iter()
            .flat_map(|l| l.sets.values().chain(l.picks.values()))
            .all(|set| set.set_for_w.is_none())
    );
    let six = fixture("materials", "format6_set_for_w.json");
    let early = six.replacen("\"format_version\": 6,", "\"format_version\": 5,", 1);
    assert!(matches!(
        read_material(&material_file(), &early),
        Err(RecordFileError::Damaged(_))
    ));
    for bad in ["0.0", "1000.1", "20.05", "\"20 W\""] {
        let text = six.replacen("\"set_for_w\": 20.0", &format!("\"set_for_w\": {bad}"), 1);
        assert!(
            read_material(&material_file(), &text).is_err(),
            "{bad} must not read"
        );
    }
    let newer = six.replacen("\"format_version\": 6,", "\"format_version\": 7,", 1);
    assert!(matches!(
        load_record(&material_file(), &newer),
        MaterialRead::Newer { .. }
    ));
}

/// Criterion 16: a judged cell keeps the page head's watts; a typed set keeps none; Unmark keeps
/// the watts with the numbers (Proposal).
#[test]
fn judging_keeps_the_heads_watts_and_typing_keeps_none() {
    let text = fixture("materials", "format6_set_for_w.json");
    let mut material = read_material(&material_file(), &text).unwrap();
    let tested = material.tests[0].id;
    let stamp = Stamp {
        entry_id: "a1b2c3d4-0000-4000-8000-000000000001",
        now: 1_762_948_806_000,
    };
    material
        .judge(
            tested,
            CellIndex { column: 0, row: 0 },
            PickKind::Best,
            Some(watts(400)),
            stamp,
        )
        .unwrap();
    let kind = material.tests[0].recipe.kind();
    assert_eq!(
        material.set_for(DIODE, kind).unwrap().set_for_w,
        Some(watts(400))
    );
    let stamp = Stamp {
        entry_id: "a1b2c3d4-0000-4000-8000-000000000002",
        now: 1_762_948_807_000,
    };
    material.unmark(tested, PickKind::Best, stamp).unwrap();
    assert_eq!(
        material.set_for(DIODE, kind).unwrap().set_for_w,
        Some(watts(400))
    );
    let numbers = material.set_for(DIODE, kind).unwrap().numbers;
    let mut changed = numbers;
    changed.settings.passes = curvyo_laser_core::settings::Passes::new(3).unwrap();
    let machine = material.lasers[0].machine.clone();
    let stamp = Stamp {
        entry_id: "a1b2c3d4-0000-4000-8000-000000000003",
        now: 1_762_948_808_000,
    };
    material.type_set(&machine, kind, changed, stamp).unwrap();
    assert_eq!(material.set_for(DIODE, kind).unwrap().set_for_w, None);
}

/// Criteria 26, 31: record 11 keeps a head's spot and writes back byte for byte; format 10
/// reads unchanged with no spot; the key in format 10 is damage; format 12 is newer.
#[test]
fn laser_record_11_round_trips_a_heads_spot() {
    let text = fixture("machine_profiles", "format11_spot.json");
    let name = record_file_name("6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f");
    let profile = read_record(&name, &text).unwrap();
    let spots: Vec<Option<u16>> = profile
        .values
        .heads
        .iter()
        .map(|h| h.spot.map(SpotSize::hundredths))
        .collect();
    assert_eq!(spots, [Some(15), None, Some(8)]);
    assert_eq!(write_record(&profile), text);

    let ten = fixture("machine_profiles", "format10_heads.json");
    let old = read_record(&name, &ten).unwrap();
    assert!(old.values.heads.iter().all(|h| h.spot.is_none()));
    let early = text.replacen("\"format_version\": 11", "\"format_version\": 10", 1);
    assert_eq!(read_record(&name, &early), Err(RecordError::Damaged));
    for bad in ["0.0", "2.01", "0.085", "\"0.08 mm\""] {
        let damaged = text.replacen("\"spot_mm\": 0.08", &format!("\"spot_mm\": {bad}"), 1);
        assert_eq!(
            read_record(&name, &damaged),
            Err(RecordError::Damaged),
            "{bad}"
        );
    }
    let newer = text.replacen("\"format_version\": 11", "\"format_version\": 17", 1);
    assert_eq!(read_record(&name, &newer), Err(RecordError::Newer));
}

/// Criterion 30: the spot is part of the copy's `heads`; a bad stored spot reads empty and is
/// counted; "Differs from profile" sees a spot change.
#[test]
fn the_copy_carries_the_spot_and_a_spot_change_differs() {
    let text = fixture("machine_profiles", "format11_spot.json");
    let name = record_file_name("6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f");
    let mut profile: MachineProfile = read_record(&name, &text).unwrap();
    let copy = ProfileCopy::of(&profile);
    let mut map = write_copy(&copy);
    assert_eq!(map["heads"][2]["spot_mm"], json!(0.08));
    assert_eq!(read_copy(Some(&map), None).copy, copy);
    let page = profile.work_area;
    assert!(!curvyo_laser_core::differs(&copy, page, &profile));
    profile.values.heads[2].spot = SpotSize::from_hundredths(10);
    assert!(curvyo_laser_core::differs(&copy, page, &profile));
    let mut heads = map["heads"].clone();
    heads[2]["spot_mm"] = json!("fine");
    map.insert("heads".to_owned(), heads);
    let read = read_copy(Some(&map), None);
    assert_eq!(read.copy.values.heads[2].spot, None);
    assert_eq!(read.heads_damaged, 1);
}

/// Criteria 15, 24: `set_for_w` round-trips in `op_settings`; absent reads none; a value that is
/// no watts is damage (strict, as every other key of the register).
#[test]
fn op_settings_remember_their_watts() {
    let defaults = DefaultNumbers::BUILT_IN;
    let kind = OperationKind::Cut;
    let SettingsRead::Stored(own) = read_settings(None, kind, defaults) else {
        panic!("absent reads as own numbers");
    };
    assert_eq!(own.set_for_w, None);
    let mut stored: StoredSettings = own;
    stored.set_for_w = Some(watts(100));
    let value = stored.to_value();
    assert_eq!(value["set_for_w"], json!(10.0));
    assert_eq!(
        read_settings(Some(&value), kind, defaults),
        SettingsRead::Stored(stored)
    );
    for bad in [json!(0.0), json!(10.05), json!("10 W"), json!(1000.1)] {
        let mut damaged = value.clone();
        damaged["set_for_w"] = bad;
        assert_eq!(
            read_settings(Some(&damaged), kind, defaults),
            SettingsRead::Damaged(SettingsDamage::BadWatts)
        );
    }
}

/// Criterion 29: a new grid's Interval axis spans half to twice the head's spot; without a spot
/// the defaults are as today.
#[test]
fn a_new_grids_interval_axis_follows_the_spot() {
    use curvyo_laser_core::grids::{Param, RecipeDefaults, Side, TestRecipe};
    let with = |spot: Option<u16>| RecipeDefaults {
        max_feed: curvyo_laser_core::FeedRate::new(6000).unwrap(),
        set: None,
        spot: spot.and_then(SpotSize::from_hundredths),
    };
    let axis = |defaults: &RecipeDefaults| {
        let recipe = TestRecipe::new(defaults)
            .with_kind(SetKind::Engrave, defaults)
            .with_axis_param(Side::Rows, Param::Interval, defaults);
        let rows = recipe.axis(Side::Rows);
        (rows.min().steps(), rows.max().steps())
    };
    assert_eq!(axis(&with(Some(8))), (4, 16));
    assert_eq!(axis(&with(None)), (5, 25), "as today");
}
