//! Tester's acceptance tests for `specs/bkdk-canonical-machine-interface` slice 1b, step 2 at the
//! wire level (ADR e7py: additive minors, goldens; ADR x7wr decision 4; `adrs.md` C16). Written
//! from the specification before the implementation was read. Black-box: JSON in, `Message` out.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_connector_core::{ErrorCode, Message};
use serde_json::{Value, json};

fn parse(v: Value) -> Message {
    let text = v.to_string();
    serde_json::from_value(v).unwrap_or_else(|e| panic!("does not decode: {text} ({e})"))
}

fn back(m: &Message) -> Value {
    serde_json::to_value(m).unwrap()
}

/// S1b-C2..C5 messages, C16: the four wire types exist and decode; the owner's `SetMachineConfig`
/// carries no machine key (`x7wr` decision 4: a connector serves one machine).
#[test]
fn c16_the_config_messages_decode_and_round_trip_without_a_machine_key() {
    let cases = [
        json!({"type": "GetMachineConfig"}),
        json!({"type": "SetMachineConfig", "config": {"format": 1}, "base": null}),
        json!({"type": "SetMachineConfig", "config": {"format": 1}, "base": "ab".repeat(32)}),
        json!({"type": "MachineConfig", "config": {"format": 1}, "base": "ab".repeat(32)}),
    ];
    for case in cases {
        let message = parse(case.clone());
        let again = back(&message);
        assert_eq!(again["type"], case["type"], "{case}");
        assert!(again.get("machine").is_none(), "{again}");
        if case.get("config").is_some() {
            assert_eq!(again["config"], case["config"], "{again}");
        }
    }
}

/// C16: a connector with no config answers `MachineConfig` with neither field (config absent
/// when the connector holds none; the base is `null` then).
#[test]
fn c3_an_empty_answer_decodes_and_carries_no_config() {
    let message = parse(json!({"type": "MachineConfig"}));
    let again = back(&message);
    assert_eq!(again["type"], "MachineConfig");
    assert!(again.get("config").is_none_or(Value::is_null), "{again}");
    assert!(again.get("base").is_none_or(Value::is_null), "{again}");
}

/// S1b-C5, C6, C4, C3: the new error codes exist with their wire names, and each code is listed
/// once in `ErrorCode::ALL` (the golden of the new code, ADR e7py: an addition, no renaming).
#[test]
fn c16_the_new_error_codes_have_their_wire_names_once() {
    let names: Vec<String> = ErrorCode::ALL
        .iter()
        .map(|c| serde_json::to_string(c).unwrap())
        .collect();
    for wanted in [
        "ConfigChanged",
        "InvalidConfig",
        "OwnerRequired",
        "UnknownType",
    ] {
        let quoted = format!("\"{wanted}\"");
        assert_eq!(
            names.iter().filter(|n| **n == quoted).count(),
            1,
            "{wanted} must be listed exactly once in {names:?}"
        );
    }
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "a code is listed twice");
}

/// S1b-C7: a connector that does not know a config message answers `UnknownType`, so an older
/// connector is recognised by the app. The message type is read from the golden of the
/// existing `UnknownType` answer.
#[test]
fn c7_the_unknown_type_answer_is_the_existing_error_code() {
    let answer = parse(json!({"type": "Error", "code": "UnknownType", "message": "x"}));
    assert_eq!(back(&answer)["code"], "UnknownType");
}

/// ADR e7py: `Message` has no `deny_unknown_fields`, so an older peer ignores the new optional
/// fields. The config bodies are raw JSON on the wire: a config of a newer format or with an
/// unknown field still decodes as a message (the refusal is the connector's, not the codec's).
#[test]
fn c6_a_config_of_a_newer_format_or_with_an_unknown_field_decodes_as_a_message() {
    let newer = parse(json!({"type": "SetMachineConfig", "config": {"format": 2}, "base": null}));
    assert_eq!(back(&newer)["config"]["format"], 2);
    let unknown = parse(json!({
        "type": "SetMachineConfig",
        "config": {"format": 1, "spindle": {"changer": {"drawbar_wrd": 1}}},
        "base": null
    }));
    assert_eq!(
        back(&unknown)["config"]["spindle"]["changer"]["drawbar_wrd"],
        1
    );
}
