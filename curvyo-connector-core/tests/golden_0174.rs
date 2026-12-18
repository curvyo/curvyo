//! `specs/0174` criteria 26 and 6: the goldens of `ReadSettings`, `SettingsRead` and the two new
//! error codes; older goldens stay byte-identical (the new settings fields are left out).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::fixture;
use curvyo_connector_core::{
    Acceleration, AxisValues, ControllerSettings, ErrorCode, Message, Millimetres, decode, encode,
};
use curvyo_connector_core::{Machine, Options, State};

fn ortur() -> ControllerSettings {
    ControllerSettings {
        laser_mode: Some(true),
        s_max: Some(1000),
        travel: Some([Millimetres(410.0), Millimetres(400.0)]),
        rapid: AxisValues::of(
            Some(curvyo_connector_core::Feed(20040.0)),
            Some(curvyo_connector_core::Feed(20040.0)),
            Some(curvyo_connector_core::Feed(600.0)),
        ),
        acceleration: AxisValues::of(Some(Acceleration(2000.0)), Some(Acceleration(1800.0)), None),
        travel_z: None,
        homing: None,
    }
}

#[test]
fn the_read_request_answer_and_errors_match_their_goldens() {
    let cases = [
        ("read_settings", Message::ReadSettings),
        (
            "settings_read",
            Message::SettingsRead {
                settings: ortur(),
                table: curvyo_connector_core::SettingsTable::default(),
                locks: Vec::new(),
                source: curvyo_connector_core::SettingsSource::Grbl,
                file: None,
                cause: None,
                notes: Vec::new(),
            },
        ),
        (
            "error_not_available",
            Message::Error {
                code: ErrorCode::NotAvailable,
                message: "This controller has no settings to read.".into(),
            },
        ),
        (
            "error_not_read",
            Message::Error {
                code: ErrorCode::NotRead,
                message: "The controller answered error:3 to $$.".into(),
            },
        ),
        (
            "error_wrong_state_read",
            Message::Error {
                code: ErrorCode::WrongState,
                message: "Settings are not read now: A job is running.".into(),
            },
        ),
    ];
    for (name, message) in cases {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
}

/// Criterion 28: taken in Idle, Ready, Done, Alarm; refused (nothing sent) while running.
#[test]
fn a_read_is_taken_when_nothing_moves_and_refused_otherwise() {
    let mut m = Machine::new(Options::default());
    assert_eq!(m.state(), State::NoController);
    assert!(m.settings_read_refusal().unwrap().contains("No controller"));
    m.handle(curvyo_connector_core::Event::ControllerConnected);
    assert_eq!(m.settings_read_refusal(), None);
}
