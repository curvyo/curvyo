//! The wire of the machine's tool table (`specs/cac8-machine-follows-the-controller` slice 4,
//! C21, C23, C28; ADR nht4): golden messages, who may send what, a newer table as a message and
//! an older connector's answer. The wire is additive: no existing golden changes.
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

fn table() -> serde_json::Value {
    json!({"format": 1, "tools": [{"number": 5, "name": "Flat 3 mm", "tool_id": "t-1",
        "length_mm": 25.0, "feed_mm_min": 800.0, "plunge_mm_min": 300.0, "spindle_rpm": 12000,
        "step_down_mm": 1.5}]})
}

#[test]
fn c21_get_tool_table_golden() {
    golden("get_tool_table", &Message::GetToolTable);
}

#[test]
fn c23_set_tool_table_goldens_first_store_has_a_null_base() {
    golden(
        "set_tool_table_first",
        &Message::SetToolTable {
            table: table(),
            base: None,
        },
    );
    golden(
        "set_tool_table",
        &Message::SetToolTable {
            table: table(),
            base: Some(BASE.to_owned()),
        },
    );
}

#[test]
fn c21_tool_table_goldens_none_and_stored() {
    golden(
        "tool_table_none",
        &Message::ToolTable {
            table: None,
            base: None,
        },
    );
    golden(
        "tool_table",
        &Message::ToolTable {
            table: Some(table()),
            base: Some(BASE.to_owned()),
        },
    );
}

#[test]
fn c28_a_newer_table_in_a_set_is_a_message_not_a_malformed_frame() {
    let text = r#"{"type":"SetToolTable","table":{"format":9,"x":[1]},"base":null}"#;
    let Message::SetToolTable { table, base } = decode(text).unwrap() else {
        panic!("not a SetToolTable");
    };
    assert_eq!(table, json!({"format": 9, "x": [1]}));
    assert_eq!(base, None);
    assert!(matches!(
        decode(r#"{"type":"SetToolTable","table":{}}"#).unwrap(),
        Message::SetToolTable { base: None, .. }
    ));
}

#[test]
fn c23_any_paired_client_may_get_and_only_an_owner_may_set() {
    let get = Message::GetToolTable;
    let set = Message::SetToolTable {
        table: table(),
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
    assert_eq!(admit(Mode::Foreground, Some(Role::Member), &set), Ok(()));
    let maintenance = Mode::Maintenance { window_open: true };
    assert_eq!(
        admit(maintenance, Some(Role::Owner), &get),
        Err(ErrorCode::Maintenance)
    );
}

#[test]
fn c21_a_type_an_older_connector_lacks_is_unknown_type() {
    for text in [
        r#"{"type":"GetToolTableX"}"#,
        r#"{"type":"ToolTables","table":null}"#,
    ] {
        let error = decode(text).unwrap_err();
        assert!(matches!(error, CodecError::UnknownType(_)), "{error:?}");
    }
}

#[test]
fn c28_the_config_goldens_are_unchanged() {
    // Additive: the machine config's frames still encode to the stored bytes.
    let none = Message::MachineConfig {
        config: None,
        base: None,
    };
    assert_eq!(
        encode(&none).unwrap(),
        fixture("messages/machine_config_none.json")
    );
}

#[test]
fn c28_the_golden_table_is_one_the_rules_accept() {
    let read = curvyo_connector_core::tool_table::read(&table()).unwrap();
    assert_eq!(read.tools.len(), 1);
}
