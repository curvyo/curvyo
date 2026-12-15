//! `specs/3q0n` slice 14 at the connector (S14-C4): the write of a measured correction is slice
//! 1's `WriteSettings`, and its one `admin.log` line names the kind and the measured length.
//! Waiting is by message, never by sleep.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use common::WAIT;
use common::virtual_pty::connected_with_settings;
use curvyo_connector_core::{
    Message, SettingKey, SettingText, SettingWrite, WriteOutcome, WriteReason, WriteValue,
};
use std::time::Instant;

const SCALE: &[(u16, &str)] = &[(100, "800"), (101, "800"), (102, "800")];

#[test]
fn s14_c04_the_log_line_of_a_measured_correction_has_the_kind_and_the_measured_length() {
    connected_with_settings(true, SCALE, |c, _, state| {
        c.send(&Message::ReadSettings).unwrap();
        let deadline = Instant::now() + WAIT;
        let old: SettingText = loop {
            if let Message::SettingsRead { table, .. } = c.recv_message(deadline).unwrap() {
                break table.get(&SettingKey::of(100)).unwrap().clone();
            }
        };
        c.send(&Message::WriteSettings {
            rows: vec![SettingWrite {
                key: SettingKey::of(100),
                value: WriteValue::new("811.359").unwrap(),
                base: Some(old),
            }],
            reason: Some(WriteReason::calibration_of(98.6)),
            file_base: None,
        })
        .unwrap();
        loop {
            match c.recv_message(deadline).unwrap() {
                Message::SettingsWritten { results, .. } => {
                    assert_eq!(results[0].outcome, WriteOutcome::Written);
                    break;
                }
                Message::Error { .. } => panic!("refused"),
                _ => {}
            }
        }
        let log = std::fs::read_to_string(state.join("admin.log")).unwrap();
        assert!(
            log.lines().any(|l| l.contains("setting-written")
                && l.contains("800.000 -> 811.359 (calibration, measured 98.600 mm)")),
            "{log}"
        );
    });
}

#[test]
fn s14_c04_the_reason_words_and_the_wire_form_do_not_depend_on_a_clock() {
    assert_eq!(WriteReason::Calibration.word(), "calibration");
    assert_eq!(
        WriteReason::calibration_of(0.0004).word(),
        "calibration",
        "a length that rounds to nothing is no measured value"
    );
    assert_eq!(
        WriteReason::calibration_of(250.0).word(),
        "calibration, measured 250.000 mm"
    );
    assert_eq!(
        WriteReason::calibration_of(f64::NAN),
        WriteReason::Calibration
    );
    let json = serde_json::to_string(&WriteReason::calibration_of(98.6)).unwrap();
    assert_eq!(json, r#"{"calibration_measured":{"measured_um":98600}}"#);
    assert_eq!(
        serde_json::to_string(&WriteReason::Calibration).unwrap(),
        r#""calibration""#
    );
}
