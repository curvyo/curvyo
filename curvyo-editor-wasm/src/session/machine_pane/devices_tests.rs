//! `specs/3q0n` slice 5 at the session: the window's arm machine answers JSON, keeps one state
//! per window, and an unreadable input changes nothing (S5-C2, S5-C3, S5-C13).
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::super::Session;

fn send(s: &mut Session, input: &Value, at: f64) -> Value {
    serde_json::from_str(&s.machine_devices_json(&input.to_string(), at)).unwrap()
}

#[test]
fn s5_c02_a_disarmed_session_answers_no_outs_for_a_key_and_a_stick() {
    let mut s = Session::new(98_320);
    send(&mut s, &json!({"kind": "pad_focus", "focused": true}), 0.0);
    let key = send(
        &mut s,
        &json!({"kind": "key", "key": "up", "down": true}),
        1.0,
    );
    assert_eq!(key["outs"], json!([]));
    send(&mut s, &json!({"kind": "seen", "id": {"gamepad": 0}}), 1.0);
    let stick = json!({"kind": "snapshot", "id": {"gamepad": 0}, "axes": [1.0, 0.0, 0.0, 0.0], "buttons": [0.0]});
    assert_eq!(send(&mut s, &stick, 2.0)["outs"], json!([]));
}

#[test]
fn s5_c03_arming_moves_nothing_and_the_view_lists_the_keyboard_first() {
    let mut s = Session::new(98_321);
    send(&mut s, &json!({"kind": "seen", "id": {"gamepad": 0}}), 0.0);
    let stick = json!({"kind": "snapshot", "id": {"gamepad": 0}, "axes": [1.0, 0.0, 0.0, 0.0], "buttons": [0.0]});
    let armed = send(&mut s, &json!({"kind": "arm", "id": {"gamepad": 0}}), 1.0);
    assert_eq!(armed["outs"], json!([]));
    assert_eq!(armed["view"][0]["id"], json!("keyboard"));
    assert_eq!(armed["view"][1]["armed"], json!(true));
    assert_eq!(armed["view"][1]["waiting"], json!(true));
    assert_eq!(send(&mut s, &stick, 2.0)["outs"], json!([]));
}

#[test]
fn s5_c13_an_unreadable_input_changes_nothing_and_a_blur_disarms() {
    let mut s = Session::new(98_322);
    send(&mut s, &json!({"kind": "arm", "id": "keyboard"}), 0.0);
    let bad = serde_json::from_str::<Value>(&s.machine_devices_json("not json", 1.0)).unwrap();
    assert_eq!(bad["outs"], json!([]));
    assert_eq!(bad["view"][0]["armed"], json!(true));
    let blur = send(&mut s, &json!({"kind": "window_blur"}), 2.0);
    assert_eq!(
        blur["outs"],
        json!([{"kind": "disarmed", "id": "keyboard", "cause": "window_blur"}])
    );
    assert_eq!(blur["view"][0]["armed"], json!(false));
}
