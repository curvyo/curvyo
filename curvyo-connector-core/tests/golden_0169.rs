//! `specs/0169` criteria 3, 14, 19, 22 (part 1): the goldens of `Shutdown`, `ShuttingDown`,
//! `HomeRequired` and the three new `connector.toml` keys, and the log level's order.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::fixture;
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, ErrorCode, LogLevel, Message, decode,
    encode, refusal,
};

#[test]
fn shutdown_and_shutting_down_match_their_goldens_and_decode_back() {
    let cases = [
        (
            "shutdown",
            Message::Shutdown {
                stop_running: false,
            },
        ),
        (
            "shutdown_stop_running",
            Message::Shutdown { stop_running: true },
        ),
        ("shutting_down", Message::ShuttingDown),
    ];
    for (name, message) in cases {
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "{name}");
        assert_eq!(decode(&golden).unwrap(), message, "{name}");
    }
}

#[test]
fn a_shutdown_without_its_flag_is_malformed_not_unknown() {
    let error = decode(r#"{"type":"Shutdown"}"#).unwrap_err();
    assert!(matches!(
        error,
        curvyo_connector_core::CodecError::Malformed(_)
    ));
}

#[test]
fn home_required_has_its_golden_and_the_words_of_the_spec() {
    let message = Message::Error {
        code: ErrorCode::HomeRequired,
        message: "Home the machine first".into(),
    };
    assert_eq!(
        encode(&message).unwrap(),
        fixture("errors/home_required.json")
    );
    // The access table words are not used for it: the machine answers with its own sentence.
    assert_ne!(refusal(ErrorCode::HomeRequired), message);
}

#[test]
fn the_new_keys_match_their_golden_and_every_default_is_left_out() {
    let config = ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "workshop-laser".into(),
            require_home: true,
            fixed: false,
            controller: ControllerConfig::GrblSerial {
                port: "/dev/serial/by-id/usb-1a86_USB_Serial-if00-port0".into(),
                baud: 115_200,
                spindle: false,
                homing_timeout_s: 600,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
        }],
        format: 1,
        name: "workshop-laser".into(),
        owner: Some("Marc's workshop".into()),
        listen: Some("127.0.0.1:7447".into()),
        log_level: LogLevel::Debug,
        advertise: true,
    };
    let golden = fixture("config/connector_grbl_0169.json");
    assert_eq!(serde_json::to_string(&config).unwrap(), golden);
    let back: ConnectorConfig = serde_json::from_str(&golden).unwrap();
    assert_eq!(back, config);
    assert_eq!(back.validate(), Ok(()));

    // At their defaults the keys are not written, so every older golden stays byte-identical.
    let plain = ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "m".to_owned(),
            require_home: false,
            fixed: false,
            controller: ControllerConfig::GrblSerial {
                port: "/dev/ttyUSB0".into(),
                baud: 115_200,
                spindle: false,
                homing_timeout_s: 120,
            },
            addons: Vec::new(),
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
        }],
        log_level: LogLevel::Info,
        advertise: true,
        ..config
    };
    let text = serde_json::to_string(&plain).unwrap();
    for key in ["require_home", "log_level", "homing_timeout_s"] {
        assert!(!text.contains(key), "{text}");
    }
}

#[test]
fn the_log_level_shows_what_is_at_or_above_it() {
    use LogLevel::{Debug, Error, Info, Warn};
    assert!(Info.shows(Info) && Info.shows(Warn) && Info.shows(Error));
    assert!(!Info.shows(Debug));
    assert!(Debug.shows(Debug) && Debug.shows(Info));
    assert!(Error.shows(Error) && !Error.shows(Warn) && !Error.shows(Info));
    assert!(Warn.shows(Warn) && Warn.shows(Error) && !Warn.shows(Info));
    assert_eq!(LogLevel::default(), Info);
}
