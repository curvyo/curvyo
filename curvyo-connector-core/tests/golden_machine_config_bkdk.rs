//! The wire of the machine config (`specs/bkdk-canonical-machine-interface` S1b-C2, S1b-C3,
//! S1b-C5, S1b-C7; ADR x7wr decision 4, ADR e7py): golden messages for the additive minors, the
//! new error code, who may send what, and an older connector's answer to a type it does not know.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::fixture;
use curvyo_connector_core::{CodecError, ErrorCode, Message, Mode, Role, admit, decode, encode};
use serde_json::json;

fn golden(name: &str, message: &Message) {
    let path = format!(
        "{}/tests/fixtures/messages/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let encoded = encode(message).unwrap();
    if std::env::var_os("CURVYO_WRITE_GOLDEN").is_some() {
        std::fs::write(&path, &encoded).unwrap();
    }
    assert_eq!(encoded, fixture(&format!("messages/{name}.json")), "{name}");
    assert_eq!(&decode(&encoded).unwrap(), message, "{name} round trip");
}

const BASE: &str = "3f79bb7b435b05321651daefd374cdc681dc06faa65e374e38f01b2c9d0e3a2c";

fn config() -> serde_json::Value {
    json!({"format": 1, "spindle": {"dialect": "mill-grbl", "header": ["G21"]}})
}

#[test]
fn s1b_c03_get_machine_config_golden() {
    golden("get_machine_config", &Message::GetMachineConfig);
}

#[test]
fn s1b_c02_set_machine_config_goldens_first_store_has_a_null_base() {
    golden(
        "set_machine_config_first",
        &Message::SetMachineConfig {
            config: config(),
            base: None,
        },
    );
    golden(
        "set_machine_config",
        &Message::SetMachineConfig {
            config: config(),
            base: Some(BASE.to_owned()),
        },
    );
}

#[test]
fn s1b_c02_machine_config_goldens_none_and_stored() {
    golden(
        "machine_config_none",
        &Message::MachineConfig {
            config: None,
            base: None,
        },
    );
    golden(
        "machine_config",
        &Message::MachineConfig {
            config: Some(config()),
            base: Some(BASE.to_owned()),
        },
    );
}

#[test]
fn s1b_c05_config_changed_is_the_30th_code_and_has_its_own_golden() {
    assert_eq!(ErrorCode::ALL.len(), 33);
    assert_eq!(
        serde_json::to_string(&ErrorCode::ALL[29..30]).unwrap(),
        fixture("errors/codes_bkdk.json")
    );
    golden(
        "error_config_changed",
        &Message::Error {
            code: ErrorCode::ConfigChanged,
            message: "Changed by another owner".to_owned(),
        },
    );
}

#[test]
fn s1b_c02_a_newer_config_in_a_set_is_a_message_not_a_malformed_frame() {
    let text = r#"{"type":"SetMachineConfig","config":{"format":9,"x":[1]},"base":null}"#;
    let Message::SetMachineConfig { config, base } = decode(text).unwrap() else {
        panic!("not a SetMachineConfig");
    };
    assert_eq!(config, json!({"format": 9, "x": [1]}));
    assert_eq!(base, None);
    // A frame with no `base` key is a first store too.
    assert!(matches!(
        decode(r#"{"type":"SetMachineConfig","config":{}}"#).unwrap(),
        Message::SetMachineConfig { base: None, .. }
    ));
}

#[test]
fn s1b_c03_any_paired_client_may_get_and_only_an_owner_may_set() {
    let get = Message::GetMachineConfig;
    let set = Message::SetMachineConfig {
        config: config(),
        base: None,
    };
    for role in [Role::Owner, Role::Member] {
        assert_eq!(
            admit(Mode::Configured, Some(role), &get),
            Ok(()),
            "{role:?}"
        );
    }
    assert_eq!(admit(Mode::Configured, Some(Role::Owner), &set), Ok(()));
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &set),
        Err(ErrorCode::OwnerRequired)
    );
    assert_eq!(
        admit(Mode::Configured, None, &get),
        Err(ErrorCode::PairingRequired)
    );
    assert_eq!(
        admit(Mode::Configured, None, &set),
        Err(ErrorCode::PairingRequired)
    );
    // Foreground mode has no owners and no members: whoever is logged in may set.
    assert_eq!(admit(Mode::Foreground, Some(Role::Member), &set), Ok(()));
    // Maintenance mode takes neither.
    let maintenance = Mode::Maintenance { window_open: true };
    assert_eq!(
        admit(maintenance, Some(Role::Owner), &get),
        Err(ErrorCode::Maintenance)
    );
}

#[test]
fn s1b_c07_a_connector_that_does_not_know_the_type_answers_unknown_type() {
    // The codec of a connector without these messages: its list of types lacks them, so its
    // answer is `UnknownType` (the same path an older connector took for `SubmitChangePlan`).
    // Here: the types of this connector that an older one lacks are exactly the three new ones,
    // and a type nobody knows gets the answer an older connector would give for them.
    for text in [
        r#"{"type":"GetMachineConfigX"}"#,
        r#"{"type":"SetMachineConfig2","config":{},"base":null}"#,
    ] {
        let error = decode(text).unwrap_err();
        assert!(matches!(error, CodecError::UnknownType(_)), "{error:?}");
        let Message::Error { code, .. } = error.to_error_message() else {
            panic!();
        };
        assert_eq!(code, ErrorCode::UnknownType);
    }
}
