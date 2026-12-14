//! `specs/3q0n` slice 4c at the session: the points list's rows, the active mark and the locked
//! row, Go to and Lower Z as legs, "Set a Change height first" and "Outside the travel", and own
//! points that round trip with the profile record (S4c-C1, C6 to C8, C10, C13).
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::super::Session;

const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;

fn laser() -> (Session, String) {
    let mut s = Session::new(98_320);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [5; 16], 1).unwrap();
    (s, id)
}

fn mill() -> (Session, String) {
    let mut s = Session::new(98_321);
    let id = s
        .duplicate_machine("generic-grbl-router", [6; 16], 1)
        .unwrap();
    (s, id)
}

fn read_answer() -> String {
    json!({
        "kind": "read",
        "points": {
            "offsets": {
                "G54": [-100.0, -50.0, -20.0],
                "G55": [-200.0, -80.0, -30.0],
                "G56": [0.0, 0.0, 0.0],
                "G28": [-5.0, -6.0, -2.0],
                "G92": [0.0, 0.0, 0.0]
            },
            "active": "G55",
            "homing": false
        },
        "locks": [{"key": "G54", "by": "Marc", "at": "2026-12-13T10:00:00Z"}]
    })
    .to_string()
}

fn view(s: &Session, id: &str, link: &str, homed: bool) -> Value {
    serde_json::from_str(&s.machine_points_view_json(id, link, homed)).unwrap()
}

fn row<'a>(v: &'a Value, key: &str) -> &'a Value {
    v["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == key)
        .unwrap_or_else(|| panic!("no row {key}"))
}

#[test]
fn s4c_c01_the_rows_the_active_mark_the_unanswered_row_and_the_hidden_temporary_offset() {
    let (mut s, id) = laser();
    assert_eq!(view(&s, &id, MEMBER, false)["available"], false);
    assert_eq!(view(&s, &id, OWNER, false)["read"], false);
    assert!(s.machine_points_take(&id, &read_answer(), 77));
    let v = view(&s, &id, OWNER, false);
    assert_eq!(v["read"], true);
    assert_eq!(v["read_at_ms"], 77);
    assert_eq!(v["homing_off"], true);
    assert_eq!(row(&v, "G55")["active"], true);
    assert_eq!(row(&v, "G54")["active"], false);
    assert_eq!(row(&v, "G54")["coords"], json!([-100.0, -50.0, -20.0]));
    // Not answered: no values, not answered, never guessed.
    assert_eq!(row(&v, "G59")["answered"], false);
    assert_eq!(row(&v, "G59")["coords"], json!([null, null, null]));
    // A zero row that is not active folds.
    assert_eq!(row(&v, "G56")["unset"], true);
    assert_eq!(row(&v, "G55")["unset"], false);
    // G92 shows only while non-zero.
    assert!(
        v["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["key"] != "G92")
    );
    assert_eq!(row(&v, "G28")["group"], "stored");
    assert_eq!(v["z"], false, "a laser without a motorised Z shows no Z");
}

#[test]
fn s4c_c06_a_locked_row_carries_its_words_and_go_to_is_still_computed() {
    let (mut s, id) = laser();
    s.machine_points_take(&id, &read_answer(), 1);
    let v = view(&s, &id, OWNER, false);
    assert_eq!(
        row(&v, "G54")["lock"],
        "Locked at the connector by Marc on 13 Dec 2026"
    );
    assert_eq!(row(&v, "G55")["lock"], Value::Null);
    let go: Value = serde_json::from_str(&s.machine_points_go_json(
        &id,
        r#"{"row":"G54"}"#,
        r#"{"at":[-10.0,-10.0,0.0],"homed":false}"#,
    ))
    .unwrap();
    assert_eq!(go["error"], Value::Null, "{go}");
}

#[test]
fn s4c_c07_c09_a_mill_raises_then_moves_and_a_laser_moves_xy_only() {
    let (mut s, id) = mill();
    s.machine_points_take(&id, &read_answer(), 1);
    let head = r#"{"at":[-10.0,-10.0,-60.0],"homed":false}"#;
    let go: Value =
        serde_json::from_str(&s.machine_points_go_json(&id, r#"{"row":"G56"}"#, head)).unwrap();
    let legs = go["legs"].as_array().unwrap();
    assert_eq!(legs.len(), 2, "{go}");
    assert!(legs[0].get("x").is_none() && legs[0]["z"].is_number());
    assert!(legs[1].get("z").is_none());
    assert_eq!(go["z_up"], true);
    let (mut l, lid) = laser();
    l.machine_points_take(&lid, &read_answer(), 1);
    let go: Value =
        serde_json::from_str(&l.machine_points_go_json(&lid, r#"{"row":"G56"}"#, head)).unwrap();
    assert_eq!(go["legs"].as_array().unwrap().len(), 1);
    assert_eq!(go["z_up"], false);
}

#[test]
fn s4c_c08_lower_z_is_one_z_leg_only_for_an_own_point_with_a_z_and_the_head_there() {
    let (mut s, id) = mill();
    s.machine_points_take(&id, &read_answer(), 1);
    let add = |s: &mut Session, name: &str, z: Option<f64>| {
        s.machine_points_own_add(
            &id,
            &json!({"name": name, "x": -30.0, "y": -40.0, "z": z}).to_string(),
            2,
        )
    };
    assert_eq!(add(&mut s, "Sensor", Some(-25.0)), "{}");
    assert_eq!(add(&mut s, "Flat", None), "{}");
    let lower = |s: &Session, own: usize, at: [f64; 3]| -> Value {
        serde_json::from_str(&s.machine_points_go_json(
            &id,
            &json!({"own": own, "lower": true}).to_string(),
            &json!({"at": at, "homed": false}).to_string(),
        ))
        .unwrap()
    };
    let ok = lower(&s, 0, [-30.0, -40.0, -5.0]);
    assert_eq!(ok["legs"].as_array().unwrap().len(), 1, "{ok}");
    assert_eq!(ok["legs"][0]["z"], -25.0);
    assert_eq!(
        lower(&s, 0, [-31.0, -40.0, -5.0])["error"],
        "The head is not at the point."
    );
    assert_eq!(
        lower(&s, 1, [-30.0, -40.0, -5.0])["error"],
        "This point has no Z."
    );
}

#[test]
fn s4c_c10_a_homed_target_outside_the_travel_is_refused_and_unhomed_it_is_not_checked() {
    let (mut s, id) = laser();
    let table =
        curvyo_connector_core::read_text("$130=400.000\n$131=300.000\n$110=3000.000\n").table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    let answer = json!({ "settings": settings, "table": table }).to_string();
    assert!(s.machine_settings_take_read(&id, &answer, 1));
    s.machine_points_take(&id, &read_answer(), 1);
    s.machine_points_own_add(&id, r#"{"name":"Far","x":-500.0,"y":-10.0}"#, 2);
    let go = |s: &Session, homed: bool| -> Value {
        serde_json::from_str(&s.machine_points_go_json(
            &id,
            r#"{"own":0}"#,
            &json!({"at":[-10.0,-10.0,0.0],"homed":homed}).to_string(),
        ))
        .unwrap()
    };
    assert_eq!(go(&s, true)["error"], "Outside the travel.");
    assert_eq!(go(&s, false)["error"], Value::Null);
}

#[test]
fn s4c_c12_the_view_says_home_first_only_with_homing_on_and_not_homed() {
    let (mut s, id) = laser();
    let answer = json!({"kind":"read","points":{"offsets":{},"homing":true}}).to_string();
    s.machine_points_take(&id, &answer, 1);
    assert_eq!(view(&s, &id, OWNER, false)["home_first"], true);
    assert_eq!(view(&s, &id, OWNER, true)["home_first"], false);
    assert_eq!(view(&s, &id, OWNER, false)["homing_off"], false);
}

#[test]
fn s4c_c13_own_points_add_rename_move_and_delete_round_trip_with_the_record() {
    let (mut s, id) = laser();
    assert_eq!(
        s.machine_points_own_add(&id, r#"{"name":"Corner","x":-1.5,"y":-2.5}"#, 5),
        "{}"
    );
    let v = view(&s, &id, OWNER, false);
    assert_eq!(v["own"][0]["name"], "Corner");
    assert_eq!(v["own"][0]["coords"], json!([-1.5, -2.5, null]));
    assert_eq!(s.machine_points_own_rename(&id, 0, "Home corner", 6), "{}");
    assert_eq!(
        s.machine_points_own_move(&id, 0, r#"{"x":-3.0,"y":-4.0}"#, 7),
        "{}"
    );
    let v = view(&s, &id, OWNER, false);
    assert_eq!(v["own"][0]["name"], "Home corner");
    assert_eq!(v["own"][0]["coords"], json!([-3.0, -4.0, null]));
    // The record holds them and an older reader's record would not: it is format 14 with them.
    let profile = s.manufacturing.machine.profiles.find(&id).unwrap().clone();
    let text = curvyo_laser_core::write_record(&profile);
    assert!(text.contains("\"points\": ["), "{text}");
    // Errors in words, nothing stored.
    assert!(
        s.machine_points_own_rename(&id, 0, "", 8)
            .contains("1 to 64")
    );
    assert!(
        s.machine_points_own_rename(&id, 9, "x", 8)
            .contains("No such point")
    );
    assert_eq!(s.machine_points_own_delete(&id, 0, 9), "{}");
    assert_eq!(view(&s, &id, OWNER, false)["own"], json!([]));
    let profile = s.manufacturing.machine.profiles.find(&id).unwrap().clone();
    assert!(!curvyo_laser_core::write_record(&profile).contains("points"));
}

#[test]
fn s4c_c13_a_built_in_machine_keeps_no_points_and_nothing_is_sent() {
    let (mut s, _) = laser();
    let out = s.machine_points_own_add("generic-laser", r#"{"name":"A","x":1.0,"y":2.0}"#, 1);
    assert!(out.contains("error"), "{out}");
}

#[test]
fn s4c_c06_point_locks_do_not_count_as_settings_locks() {
    let (mut s, id) = laser();
    let table = curvyo_connector_core::read_text("$110=500.000\n$111=500.000\n").table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    let locks = json!([
        {"key": "G54", "by": "Marc"},
        {"key": "active-system", "by": "Marc"},
        {"key": "$110", "by": "Marc"}
    ]);
    let answer = json!({ "settings": settings, "table": table, "locks": locks }).to_string();
    assert!(s.machine_settings_take_read(&id, &answer, 1));
    let view: Value = serde_json::from_str(&s.machine_settings_view_json(&id, OWNER)).unwrap();
    assert_eq!(view["footer"]["locked"], 1, "only the `$` lock counts");
}
