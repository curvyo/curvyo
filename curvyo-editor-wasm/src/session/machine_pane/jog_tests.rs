//! `specs/3q0n` slice 4 at the session: who has the Jog tab, the Z column, the typed values and
//! the refusal of a Z jog on a laser with no motorised Z (S4-C3, S4-C5, S4-C9).
#![allow(clippy::unwrap_used)]

use serde_json::Value;

use super::super::Session;

const ORTUR: &str = include_str!("../../../../tests/fixtures/machine_settings_grbl.txt");
const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;

fn laser() -> (Session, String) {
    let mut s = Session::new(98_310);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
    (s, id)
}

fn mill() -> (Session, String) {
    let mut s = Session::new(98_311);
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    (s, id)
}

fn view(s: &Session, id: &str, link: &str) -> Value {
    serde_json::from_str(&s.machine_jog_view_json(id, link)).unwrap()
}

fn read(s: &mut Session, id: &str, text: &str) {
    let table = curvyo_connector_core::read_text(text).table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    let answer = serde_json::json!({ "settings": settings, "table": table }).to_string();
    assert!(s.machine_settings_take_read(id, &answer, 1));
}

fn typed(s: &Session, id: &str, step: &str, speed: &str) -> Value {
    serde_json::from_str(&s.machine_jog_typed_json(id, step, speed)).unwrap()
}

fn request(s: &Session, id: &str, axis: &str, step: &str, speed: &str) -> Value {
    serde_json::from_str(&s.machine_jog_request_json(id, axis, step, speed)).unwrap()
}

#[test]
fn s4_c03_a_member_has_no_jog_tab_and_an_owner_has_it_on_a_laser_and_a_mill() {
    let (s, id) = laser();
    assert_eq!(view(&s, &id, OWNER)["available"], true);
    assert_eq!(view(&s, &id, OWNER)["family"], "laser");
    assert_eq!(view(&s, &id, MEMBER)["available"], false);
    let (m, mid) = mill();
    assert_eq!(view(&m, &mid, OWNER)["available"], true);
    assert_eq!(view(&m, &mid, OWNER)["family"], "cnc");
    assert_eq!(view(&m, &mid, OWNER)["cnc"], true);
    assert_eq!(view(&s, &id, OWNER)["cnc"], false);
    assert_eq!(view(&m, &mid, OWNER)["z_column"], true);
    assert_eq!(view(&s, "no-such-profile", OWNER)["available"], false);
}

#[test]
fn s4_c09_the_z_column_of_a_laser_needs_motorised_z_and_a_z_jog_without_it_is_refused() {
    let (mut s, id) = laser();
    assert_eq!(view(&s, &id, OWNER)["z_column"], false);
    let refused = request(&s, &id, "Z", "1", "300");
    assert_eq!(refused["ok"], Value::Null);
    assert_eq!(refused["error"], "This machine has no motorised Z");
    // X and Y still go.
    assert_eq!(request(&s, &id, "X", "1", "300")["ok"]["distance"], 1.0);
    s.set_machine_value(&id, "motorised_z", "on", 2).unwrap();
    assert_eq!(view(&s, &id, OWNER)["z_column"], true);
    assert_eq!(request(&s, &id, "Z", "1", "300")["ok"]["feed"], 300.0);
}

#[test]
fn s4_c05_the_typed_values_are_clamped_to_the_read_settings_and_said_in_words() {
    let (mut s, id) = laser();
    // Before a read nothing clamps and no line shows.
    let before = typed(&s, &id, "50", "99999");
    assert_eq!(before["lines"], serde_json::json!([]));
    read(&mut s, &id, ORTUR);
    let after = typed(&s, &id, "5000", "999999");
    let lines = after["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0]
            .as_str()
            .unwrap()
            .starts_with("Speed clamped to $11")
    );
    assert!(lines[0].as_str().unwrap().ends_with(" mm/min"));
    assert!(
        lines[1]
            .as_str()
            .unwrap()
            .starts_with("Step clamped to $13")
    );
    let sent = request(&s, &id, "X", "5000", "999999");
    let feed = sent["ok"]["feed"].as_f64().unwrap();
    let distance = sent["ok"]["distance"].as_f64().unwrap();
    assert!(feed < 999_999.0 && distance < 5_000.0, "{sent}");
    assert_eq!(sent["ok"]["clamps"].as_array().unwrap().len(), 2);
}

#[test]
fn s5_c15_a_rapid_press_is_ten_steps_at_the_read_rate_with_the_usual_refusals() {
    let (mut s, id) = laser();
    let rapid = |s: &Session, axis: &str, step: &str, speed: &str| -> Value {
        serde_json::from_str(&s.machine_jog_rapid_request_json(&id, axis, step, speed)).unwrap()
    };
    // Settings not read: ten-fold step, the typed speed.
    let before = rapid(&s, "X", "1", "300");
    assert_eq!(before["ok"]["distance"], 10.0);
    assert_eq!(before["ok"]["feed"], 300.0);
    read(&mut s, &id, ORTUR);
    let normal = request(&s, &id, "X", "1", "300");
    let fast = rapid(&s, "X", "1", "300");
    assert_eq!(fast["ok"]["distance"], 10.0);
    assert!(fast["ok"]["feed"].as_f64().unwrap() > normal["ok"]["feed"].as_f64().unwrap());
    // The refusals are the normal ones: a bad field, a Z jog with no motorised Z.
    assert_eq!(rapid(&s, "X", "abc", "300")["ok"], Value::Null);
    assert_eq!(
        rapid(&s, "Z", "1", "300")["error"],
        "This machine has no motorised Z"
    );
}

#[test]
fn s4_c05_a_value_that_is_not_a_positive_number_is_refused_in_its_field_and_nothing_is_sent() {
    let (s, id) = laser();
    for (step, speed, step_error, speed_error) in [
        ("0", "300", Some("A positive number"), None),
        ("abc", "300", Some("A positive number"), None),
        ("1", "-5", None, Some("A positive number")),
        ("", "", Some("A positive number"), Some("A positive number")),
    ] {
        let t = typed(&s, &id, step, speed);
        assert_eq!(t["step_error"], step_error.map_or(Value::Null, Value::from));
        assert_eq!(
            t["speed_error"],
            speed_error.map_or(Value::Null, Value::from)
        );
        let r = request(&s, &id, "X", step, speed);
        assert_eq!(r["ok"], Value::Null, "{step} {speed}");
        assert!(r["error"].is_string());
    }
}
