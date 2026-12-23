//! `specs/x0k2-continue-job` slice 3 (ux-notes 11, architect review 2026-12-23): the legs of a
//! Measure press come from the stored tool-change description, the way the written change moves:
//! rise to the safe Z, follow the route, go to the position; nothing without the head's place.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::super::Session;

const HEAD: &str = r#"{"at":[-10.0,-10.0,-2.0],"homed":true}"#;

fn mill_with(draft: &Value) -> (Session, String) {
    let mut s = Session::new(98_330);
    let id = s
        .duplicate_machine("generic-grbl-router", [7; 16], 1)
        .unwrap();
    assert_eq!(s.machine_change_store(&id, &draft.to_string(), 2), "");
    (s, id)
}

fn legs(s: &Session, id: &str, want: &str, head: &str) -> Value {
    let request = json!({ "scenario": want }).to_string();
    serde_json::from_str(&s.machine_measure_legs_json(id, &request, head)).unwrap()
}

fn sensor() -> Value {
    json!({"scenario": "sensor", "safe_z": -5.0, "at": [-288.0, -15.0], "top": -45.0, "feed": 40.0, "max": 30.0})
}

#[test]
fn a_sensor_measure_rises_to_the_safe_z_then_goes_over_the_sensor() {
    let (s, id) = mill_with(&sensor());
    let out = legs(&s, &id, "sensor", HEAD);
    assert_eq!(out["error"], Value::Null, "{out}");
    let legs = out["legs"].as_array().unwrap();
    assert_eq!(legs.len(), 2, "{out}");
    assert_eq!(legs[0]["z"], -5.0);
    assert!(legs[0].get("x").is_none());
    assert_eq!(
        (legs[1]["x"].clone(), legs[1]["y"].clone()),
        (json!(-288.0), json!(-15.0))
    );
    assert!(legs.iter().all(|l| l["feed"].as_f64().unwrap() > 0.0));
    assert_eq!(out["max_travel"], 30.0);
    assert_eq!(out["probe_feed"], 40.0);
    assert_eq!(out["thickness"], Value::Null);
}

#[test]
fn the_route_of_the_description_is_followed_before_the_position() {
    let (mut s, id) = mill_with(&sensor());
    let mut setup = s.cnc_profile(&id).unwrap().values.change_setup.unwrap();
    setup.route = vec![curvyo_cnc_core::MachineXy::new(-100.0, -200.0).unwrap()];
    let text = curvyo_cnc_core::write_setup(&setup).to_string();
    s.edit_machine_record(&id, "tool_change", &text, 3).unwrap();
    let out = legs(&s, &id, "sensor", HEAD);
    let legs = out["legs"].as_array().unwrap();
    assert_eq!(legs.len(), 3, "{out}");
    assert_eq!(legs[1]["x"], -100.0);
    assert_eq!(legs[2]["x"], -288.0);
}

#[test]
fn a_plate_carries_its_thickness_and_the_active_system_of_the_read_points() {
    let draft =
        json!({"scenario": "plate", "safe_z": -5.0, "at": [-200.0, -20.0], "thickness": 12.5});
    let (mut s, id) = mill_with(&draft);
    let read = json!({"kind": "read", "points": {"offsets": {"G55": [0.0, 0.0, 0.0]}, "active": "G55", "homing": true}, "locks": []});
    assert!(s.machine_points_take(&id, &read.to_string(), 5));
    let out = legs(&s, &id, "plate", HEAD);
    assert_eq!(out["thickness"], 12.5, "{out}");
    assert_eq!(out["system"], "G55");
    // Before a read the system is G54, which the connector refuses to write when another is active.
    let (s2, id2) = mill_with(&draft);
    assert_eq!(legs(&s2, &id2, "plate", HEAD)["system"], "G54");
}

#[test]
fn a_plate_on_the_stock_has_no_legs_and_the_head_stays() {
    let draft = json!({"scenario": "plate_on_stock", "safe_z": -5.0, "thickness": 10.0});
    let (s, id) = mill_with(&draft);
    let out = legs(&s, &id, "plate", HEAD);
    assert_eq!(out["error"], Value::Null, "{out}");
    assert_eq!(out["legs"], json!([]));
    assert_eq!(out["thickness"], 10.0);
}

#[test]
fn nothing_goes_without_the_head_a_matching_position_or_a_legal_path() {
    let (s, id) = mill_with(&sensor());
    let unknown = legs(&s, &id, "sensor", r#"{"homed":true}"#);
    assert_eq!(unknown["error"], "The head's position is not known yet");
    // A sensor job on a machine described with a plate has no sensor position: no guess.
    let plate =
        json!({"scenario": "plate", "safe_z": -5.0, "at": [-200.0, -20.0], "thickness": 12.5});
    let (p, pid) = mill_with(&plate);
    assert_eq!(
        legs(&p, &pid, "sensor", HEAD)["error"],
        "No sensor position is stored"
    );
    let (m, mid) = mill_with(&json!({"scenario": "manual", "safe_z": -5.0}));
    assert_eq!(
        legs(&m, &mid, "plate", HEAD)["error"],
        "No tool-change position is stored"
    );
    // Homing on and not homed: "Home first", with the connector's rule.
    let read = json!({"kind": "read", "points": {"offsets": {"G54": [0.0, 0.0, 0.0]}, "active": "G54", "homing": true}, "locks": []});
    let (mut h, hid) = mill_with(&sensor());
    h.machine_points_take(&hid, &read.to_string(), 5);
    let cold = legs(
        &h,
        &hid,
        "sensor",
        r#"{"at":[-10.0,-10.0,-2.0],"homed":false}"#,
    );
    assert_eq!(cold["error"], "Home first");
    // No description at all.
    let mut bare = Session::new(98_331);
    let bid = bare
        .duplicate_machine("generic-grbl-router", [8; 16], 1)
        .unwrap();
    assert_eq!(
        legs(&bare, &bid, "sensor", HEAD)["error"],
        "No tool-change description is stored"
    );
}
