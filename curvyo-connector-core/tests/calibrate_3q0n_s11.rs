//! `specs/3q0n` slice 11 in the connector's core: the additive `reason` of `WriteSettings` (the
//! bytes of every other write are unchanged) and the owner rule that holds for it too.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_connector_core::{
    ErrorCode, Message, Mode, Role, SettingKey, SettingText, SettingWrite, WriteReason, WriteValue,
    admit, decode, encode,
};

fn row() -> SettingWrite {
    SettingWrite {
        key: SettingKey::of(100),
        value: WriteValue::new("811.359").unwrap(),
        base: Some(SettingText::new("800.000").unwrap()),
    }
}

fn request(reason: Option<WriteReason>) -> Message {
    Message::WriteSettings {
        rows: vec![row()],
        reason,
        file_base: None,
    }
}

/// S11-C8: a write without a reason has no `reason` key at all; the calibration's has one.
#[test]
fn s11_c08_the_reason_is_additive_on_the_wire() {
    let plain = encode(&request(None)).unwrap();
    assert!(!plain.contains("reason"), "{plain}");
    let calibration = encode(&request(Some(WriteReason::Calibration))).unwrap();
    assert!(calibration.contains(r#""reason":"calibration""#));
    // An older sender's message (no key) reads as none; the new one reads back.
    let old = r#"{"type":"WriteSettings","rows":[]}"#;
    assert_eq!(
        decode(old).unwrap(),
        Message::WriteSettings {
            rows: Vec::new(),
            reason: None,
            file_base: None
        }
    );
    assert_eq!(
        decode(&calibration).unwrap(),
        request(Some(WriteReason::Calibration))
    );
}

/// S11-C8 and C11: a member's calibration write gets `OwnerRequired`, as every write does.
#[test]
fn s11_c08_c11_a_member_is_refused_a_calibration_write() {
    let message = request(Some(WriteReason::Calibration));
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &message),
        Err(ErrorCode::OwnerRequired)
    );
    assert_eq!(admit(Mode::Configured, Some(Role::Owner), &message), Ok(()));
}
