//! Tester for S2b-C13 and S2b-C16 on the wire: `Addons` carries pin values additively (an older
//! reader ignores the key, a push with none is the bytes it was), `SetOutput` keeps its shape, and
//! the config formats stay where they were.
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::Message;
use serde_json::{Value, json};

#[test]
fn s2b_c13_an_addons_push_without_pins_is_the_bytes_it_was() {
    let m: Message = serde_json::from_value(json!({"type": "Addons", "addons": []})).unwrap();
    assert_eq!(
        serde_json::to_value(&m).unwrap(),
        json!({"type": "Addons", "addons": []})
    );
}

#[test]
fn s2b_c13_pins_ride_in_one_added_key_and_an_older_reader_may_drop_it() {
    let text =
        r#"{"type":"Addons","addons":[],"pins":[{"output":3,"value":100},{"output":4,"value":0}]}"#;
    let m: Message = serde_json::from_str(text).unwrap();
    assert_eq!(serde_json::to_string(&m).unwrap(), text);
    // an older reader knows the same message without the key
    let mut v: Value = serde_json::from_str(text).unwrap();
    v.as_object_mut().unwrap().remove("pins");
    let older: Message = serde_json::from_value(v).unwrap();
    assert!(matches!(older, Message::Addons { pins, .. } if pins.is_empty()));
}

#[test]
fn s2b_c13_set_output_keeps_its_shape() {
    let m: Message = serde_json::from_str(r#"{"type":"SetOutput","output":3,"value":40}"#).unwrap();
    assert!(matches!(
        m,
        Message::SetOutput {
            output: 3,
            value: 40
        }
    ));
    assert_eq!(
        serde_json::to_string(&m).unwrap(),
        r#"{"type":"SetOutput","output":3,"value":40}"#
    );
}

#[test]
fn s2b_c16_the_formats_stay() {
    assert_eq!(curvyo_connector_core::CONFIG_FORMAT, 12);
    assert_eq!(machine_formats_core::gcode::FORMAT_NEWEST, 2);
}
