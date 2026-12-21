//! `specs/kf5v` at the session: who has the row and its Z field, the typed texts, the legs and the
//! causes that grey Go to (criteria 1, 2, 4, 8 to 11).
#![allow(clippy::unwrap_used)]

use serde_json::Value;

use super::super::Session;

const ORTUR: &str = include_str!("../../../../tests/fixtures/machine_settings_grbl.txt");
const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;
/// Work (10, 20, -2), machine (-90, -30, -22): the work zero is at machine (-100, -50, -20).
const IDLE: &str = r#"{"type":"Status","state":{"name":"Idle"},"job":null,"position":[10,20,-2],"alarm":null,"homed":true,"machine_position":[-90,-30,-22]}"#;

fn mill() -> (Session, String) {
    let mut s = Session::new(98_411);
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    (s, id)
}

fn laser() -> (Session, String) {
    let mut s = Session::new(98_410);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
    (s, id)
}

fn row(s: &Session, id: &str, link: &str, typed: [&str; 3], status: &str) -> Value {
    let typed = serde_json::to_string(&typed).unwrap();
    serde_json::from_str(&s.machine_goto_json(id, link, &typed, status, "1000")).unwrap()
}

#[test]
fn c01_an_owner_has_the_row_a_member_does_not_and_z_follows_the_machine() {
    let (s, id) = mill();
    assert_eq!(row(&s, &id, OWNER, ["", "", ""], IDLE)["available"], true);
    assert_eq!(row(&s, &id, OWNER, ["", "", ""], IDLE)["z"], true);
    assert_eq!(row(&s, &id, MEMBER, ["", "", ""], IDLE)["available"], false);
    let (l, lid) = laser();
    assert_eq!(row(&l, &lid, OWNER, ["", "", ""], IDLE)["z"], false);
    // A laser without Z never sends a Z leg, whatever the field held.
    let both = row(&l, &lid, OWNER, ["", "", "5"], IDLE);
    assert_eq!(both["legs"], Value::Null);
    assert_eq!(both["cause"], "Nothing typed");
}

#[test]
fn c02_only_the_typed_axes_move_and_nothing_typed_is_a_cause() {
    let (s, id) = mill();
    let xy = row(&s, &id, OWNER, ["50", "", ""], IDLE);
    assert_eq!(xy["legs"].as_array().unwrap().len(), 1);
    assert_eq!(xy["legs"][0]["x"], -50.0);
    assert_eq!(xy["legs"][0].get("y"), None);
    assert_eq!(xy["cause"], Value::Null);
    assert_eq!(
        row(&s, &id, OWNER, ["", "", ""], IDLE)["cause"],
        "Nothing typed"
    );
    assert_eq!(
        row(&s, &id, OWNER, ["10", "20", "-2"], IDLE)["cause"],
        "Already there"
    );
}

#[test]
fn c04_z_up_is_the_first_leg_and_z_down_the_last() {
    let (s, id) = mill();
    let up = row(&s, &id, OWNER, ["50", "30", "5"], IDLE);
    assert_eq!(up["phases"], serde_json::json!(["up", "across"]));
    let down = row(&s, &id, OWNER, ["50", "30", "\u{2212}3"], IDLE);
    assert_eq!(down["phases"], serde_json::json!(["across", "down"]));
    assert_eq!(
        row(&s, &id, OWNER, ["", "", "5"], IDLE)["phases"],
        serde_json::json!(["up"])
    );
}

#[test]
fn c11_text_that_is_not_a_number_is_refused_in_its_field_and_no_position_is_a_cause() {
    let (s, id) = mill();
    let bad = row(&s, &id, OWNER, ["", "abc", ""], IDLE);
    assert_eq!(bad["errors"][1], "Not a number");
    assert_eq!(bad["legs"], Value::Null);
    assert_eq!(
        row(&s, &id, OWNER, ["5", "", ""], "null")["cause"],
        "No position from the machine"
    );
}

#[test]
fn c08_a_state_that_refuses_a_motion_is_the_cause_in_the_connectors_words() {
    let (s, id) = mill();
    let running = IDLE.replace(r#"{"name":"Idle"}"#, r#"{"name":"Running"}"#);
    assert_eq!(
        row(&s, &id, OWNER, ["5", "", ""], &running)["cause"],
        "A job is running"
    );
    let held = IDLE
        .replace(r#"{"name":"Idle"}"#, r#"{"name":"Paused"}"#)
        .replace(r#""homed""#, r#""tool_change":"T2","homed""#);
    assert_eq!(
        row(&s, &id, OWNER, ["5", "", ""], &held)["cause"],
        "A job is running"
    );
    let door = IDLE.replace(r#""homed""#, r#""detail":"Controller state: Door","homed""#);
    assert_eq!(
        row(&s, &id, OWNER, ["5", "", ""], &door)["cause"],
        "Controller state: Door"
    );
}

#[test]
fn c09_c10_the_travel_in_work_coordinates_and_home_first_come_from_the_read_settings() {
    let (mut s, id) = mill();
    let table = curvyo_connector_core::read_text(ORTUR).table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    let answer = serde_json::json!({ "settings": settings, "table": table }).to_string();
    assert!(s.machine_settings_take_read(&id, &answer, 1));
    let out = row(&s, &id, OWNER, ["520", "", ""], IDLE);
    assert_eq!(out["legs"], Value::Null);
    assert_eq!(out["outside"][0], 0);
    assert_eq!(
        out["outside"][1],
        "X 520.000 is outside the travel, \u{2212}310.000 to 100.000 mm"
    );
    assert_eq!(out["cause"], out["outside"][1]);
    let cold = IDLE.replace(r#""homed":true,"#, "");
    assert_eq!(
        row(&s, &id, OWNER, ["5", "", ""], &cold)["cause"],
        "Home first"
    );
}
