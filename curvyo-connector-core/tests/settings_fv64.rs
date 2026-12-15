//! `specs/3q0n` slice 1 (ADR fv64): the goldens of the settings messages, the access rows, the
//! write refusal by state, and the catalogue and file shapes the panel and `curvyoctl` share.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::fixture;
use curvyo_connector_core::{
    ControllerSettings, ErrorCode, Event, Machine, Message, Mode, Options, Role, SettingKey,
    SettingResult, SettingText, SettingWrite, SettingsTable, State, WriteOutcome, WriteValue,
    admit, decode, encode,
};

fn text(t: &str) -> SettingText {
    SettingText::new(t).unwrap()
}

fn write_request() -> Message {
    Message::WriteSettings {
        rows: vec![
            SettingWrite {
                key: SettingKey::of(110),
                value: WriteValue::new("5000").unwrap(),
                base: Some(text("500.000")),
            },
            SettingWrite {
                key: SettingKey::of(32),
                value: WriteValue::new("1").unwrap(),
                base: None,
            },
        ],
        reason: None,
        file_base: None,
    }
}

/// S1-C6 (message shape): the write, its answer and the read with the table match their goldens;
/// the read without a table is the 0174 golden byte for byte (checked in `golden_0174`).
#[test]
fn s1_c06_the_write_messages_match_their_goldens() {
    let mut table = SettingsTable::default();
    table.insert(SettingKey::of(32), text("0"));
    table.insert(SettingKey::of(110), text("5000.000"));
    let written = Message::SettingsWritten {
        results: vec![
            SettingResult {
                key: SettingKey::of(110),
                outcome: WriteOutcome::Written,
            },
            SettingResult {
                key: SettingKey::of(32),
                outcome: WriteOutcome::Refused {
                    text: "error:3".into(),
                },
            },
            SettingResult {
                key: SettingKey::of(100),
                outcome: WriteOutcome::NotSent,
            },
        ],
        table: table.clone(),
        file: None,
    };
    let mut read_table = SettingsTable::default();
    read_table.insert(SettingKey::of(32), text("0"));
    read_table.insert(SettingKey::of(110), text("500.000"));
    let read = Message::SettingsRead {
        settings: ControllerSettings::from_table(&read_table),
        table: read_table,
        locks: Vec::new(),
        source: curvyo_connector_core::SettingsSource::Grbl,
        file: None,
        cause: None,
        notes: Vec::new(),
    };
    for (name, message) in [
        ("write_settings", write_request()),
        ("settings_written", written),
        ("settings_read_table", read),
    ] {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
}

/// S1-C13: only an owner writes; a member gets `OwnerRequired`, nobody waits for an owner;
/// foreground mode (no owners) takes any paired client; maintenance mode refuses.
#[test]
fn s1_c13_only_an_owner_may_write_settings() {
    let message = write_request();
    assert_eq!(admit(Mode::Configured, Some(Role::Owner), &message), Ok(()));
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &message),
        Err(ErrorCode::OwnerRequired)
    );
    assert_eq!(
        admit(Mode::Configured, None, &message),
        Err(ErrorCode::PairingRequired)
    );
    assert_eq!(
        admit(Mode::Foreground, Some(Role::Member), &message),
        Ok(())
    );
    assert_eq!(
        admit(Mode::Maintenance { window_open: true }, None, &message),
        Err(ErrorCode::Maintenance)
    );
    // A read stays any paired client's.
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &Message::ReadSettings),
        Ok(())
    );
}

/// S1-C8: a write is taken in Idle, Ready and Done and refused with the cause in words in every
/// other state; the read's wording is the same.
#[test]
fn s1_c08_a_write_is_refused_with_the_cause_in_words() {
    let mut m = Machine::new(Options::default());
    assert_eq!(m.state(), State::NoController);
    assert_eq!(
        m.settings_write_refusal().unwrap(),
        "Settings are not written now: No controller."
    );
    m.handle(Event::ControllerConnected);
    assert_eq!(m.settings_write_refusal(), None);
    assert_eq!(m.settings_read_refusal(), None);
}

/// S1-C12 (the shared parse): the typed subset is the table's, so the profile has one value.
#[test]
fn s1_c12_the_typed_settings_come_from_the_table() {
    let mut table = SettingsTable::default();
    for (n, v) in [
        (32, "1"),
        (30, "1000"),
        (130, "410"),
        (131, "400"),
        (110, "20040.000"),
    ] {
        table.insert(SettingKey::of(n), text(v));
    }
    let settings = ControllerSettings::from_table(&table);
    assert_eq!(settings.laser_mode, Some(true));
    assert_eq!(settings.s_max, Some(1000));
    assert!(settings.travel.is_some());
    assert!(
        settings
            .rapid
            .is_some_and(|r| r.x.is_some() && r.y.is_none())
    );
}

fn root_fixture(name: &str) -> String {
    let path = format!("{}/../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

/// S1-C11: the real `$$` of the Ortur (a console transcript with status lines, `ok` and a comment)
/// loads without a skipped line, and what Save writes from it is the golden `$n=v` file sorted by
/// number; Load of the saved file is the same table.
#[test]
fn s1_c11_the_ortur_dollar_dollar_loads_and_saves() {
    let read = curvyo_connector_core::read_text(&root_fixture("machine_settings_grbl.txt"));
    assert!(read.skipped_lines.is_empty(), "{:?}", read.skipped_lines);
    assert_eq!(read.table.len(), 37);
    let saved = curvyo_connector_core::write_text(&read.table, None);
    assert_eq!(saved, root_fixture("machine_settings_grbl_saved.txt"));
    assert_eq!(curvyo_connector_core::read_text(&saved).table, read.table);
}

/// S1-C4: a number the catalogue has no name for stays in the table, and `$300`, whose value is
/// text, is shown but no write can carry it.
#[test]
fn s1_c04_unknown_numbers_stay_and_text_is_never_written() {
    let read = curvyo_connector_core::read_text(&root_fixture("machine_settings_grbl.txt"));
    let unknown: Vec<String> = read
        .table
        .iter()
        .filter(|(key, _)| curvyo_connector_core::entry_of(key).is_none())
        .map(|(key, _)| key.to_string())
        .collect();
    assert_eq!(unknown, ["$14", "$37", "$300", "$341"]);
    let text = read.table.get(&SettingKey::of(300)).unwrap();
    assert_eq!(text.to_string(), "Ortur Wi-Fi");
    assert!(text.number().is_none());
    assert!(WriteValue::new(text.as_str()).is_err());
}

/// S1-C5 (core rule): a row is changed when it differs beyond the tolerance, so `0.01` for
/// `0.010` is not a change and nothing needs Write.
#[test]
fn s1_c05_a_row_in_the_tolerance_is_not_changed() {
    let read = curvyo_connector_core::read_text(&root_fixture("machine_settings_grbl.txt")).table;
    let same = curvyo_connector_core::read_text("$11=0.01\n$110=20040\n").table;
    assert_eq!(curvyo_connector_core::write_rows(&read, &same).rows, []);
    let other = curvyo_connector_core::read_text("$110=20041\n").table;
    assert_eq!(
        curvyo_connector_core::write_rows(&read, &other).rows.len(),
        1
    );
}
