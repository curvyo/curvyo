//! `specs/3q0n` slice 12 at the session: the Power step's view, the fire press and the ends, the
//! readings and the curve, the stored results and the scale proposal (S12-C4 to C12).
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::super::Session;

const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;

fn laser() -> (Session, String) {
    let mut s = Session::new(98_306);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
    (s, id)
}

fn view(s: &mut Session, id: &str, ctx: &str) -> Value {
    serde_json::from_str(&s.machine_power_view_json(id, ctx)).unwrap()
}

fn event(s: &mut Session, id: &str, e: &Value, ctx: &str) -> Value {
    serde_json::from_str(&s.machine_power_event(id, &e.to_string(), ctx, 5)).unwrap()
}

fn confirm(s: &mut Session, id: &str) {
    for index in 0..5 {
        event(
            s,
            id,
            &json!({"event": "check", "index": index, "on": true}),
            OWNER,
        );
    }
}

fn fire(s: &mut Session, id: &str, ctx: &str) -> Value {
    event(s, id, &json!({"event": "fire"}), ctx)["actions"].clone()
}

fn ended(s: &mut Session, id: &str, outcome: &Value) {
    event(
        s,
        id,
        &json!({"event": "ended", "answer": {"kind": "ended", "outcome": outcome}}),
        OWNER,
    );
}

#[test]
fn s12_c05_the_step_lists_ten_steps_with_s_from_the_profile_and_fire_waits_for_the_checklist() {
    let (mut s, id) = laser();
    let v = view(&mut s, &id, OWNER);
    assert_eq!(v["available"], true);
    let steps = v["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 10);
    assert_eq!(steps[0]["s"], 100, "10 % of the Generic laser's 1000");
    assert_eq!(steps[9]["s"], 1000);
    assert_eq!(steps[0]["current"], true);
    assert_eq!(v["fire"]["enabled"], false);
    assert_eq!(v["fire"]["cause"], "Not everything confirmed");
    assert_eq!(v["duration"]["text"], "2.0");
    assert_eq!(
        fire(&mut s, &id, OWNER),
        json!([]),
        "nothing fires unconfirmed"
    );
    confirm(&mut s, &id);
    let v = view(&mut s, &id, OWNER);
    assert_eq!(v["fire"]["enabled"], true);
    assert_eq!(v["fire"]["label"], "Fire 10 % for 2.0 s");
}

#[test]
fn s12_c05_a_press_gives_one_fire_action_of_the_current_step_and_never_above_the_maximum() {
    let (mut s, id) = laser();
    confirm(&mut s, &id);
    let actions = fire(&mut s, &id, OWNER);
    assert_eq!(
        actions,
        json!([{"do": "fire", "s": 100, "dwell_ms": 2000, "step": 0}])
    );
    assert_eq!(fire(&mut s, &id, OWNER), json!([]), "one step per press");
    assert_eq!(view(&mut s, &id, OWNER)["firing"], true);
    ended(&mut s, &id, &json!("done"));
    let v = view(&mut s, &id, OWNER);
    assert_eq!(v["unconfirmed"], true);
    assert_eq!(v["fire"]["cause"], "Laser state not confirmed");
    event(
        &mut s,
        &id,
        &json!({"event": "status", "idle": true}),
        OWNER,
    );
    let v = view(&mut s, &id, OWNER);
    assert_eq!(v["unconfirmed"], false);
    assert_eq!(v["steps"][0]["fired"], true);
    assert_eq!(v["steps"][1]["current"], true);
    let next = fire(&mut s, &id, OWNER);
    assert_eq!(next[0]["s"], 200);
}

#[test]
fn s12_c07_the_door_no_status_and_other_states_keep_fire_grey_and_send_nothing() {
    let (mut s, id) = laser();
    confirm(&mut s, &id);
    for (ctx, cause) in [
        (
            r#"{"owner":true,"state":"Idle","door":true}"#,
            "The door is open",
        ),
        (
            r#"{"owner":true,"state":"Idle","no_status":true}"#,
            "No recent status",
        ),
        (r#"{"owner":true,"state":"Running"}"#, "A job is running"),
        (
            r#"{"owner":true,"state":"Alarm"}"#,
            "The machine is in Alarm",
        ),
        (
            r#"{"owner":true,"state":"Idle","cause":"Connection lost"}"#,
            "Connection lost",
        ),
    ] {
        assert_eq!(view(&mut s, &id, ctx)["fire"]["cause"], cause);
        assert_eq!(fire(&mut s, &id, ctx), json!([]), "{cause}");
    }
}

#[test]
fn s12_c07_what_the_connector_answered_to_a_refused_step_is_said_and_fire_stays_open() {
    // The app cannot see a status's age, the pins or `$32`: the connector refuses at the wire and
    // its sentence is the failure line; the laser was never touched, so Fire is not locked.
    let (mut s, id) = laser();
    confirm(&mut s, &id);
    for detail in [
        "Laser mode is off.",
        "No recent status.",
        "The door is open.",
    ] {
        fire(&mut s, &id, OWNER);
        event(
            &mut s,
            &id,
            &json!({"event": "ended", "answer": {"kind": "ended",
                "outcome": {"refused": {"detail": detail}}}}),
            OWNER,
        );
        let v = view(&mut s, &id, OWNER);
        assert_eq!(v["words"], format!("Fire stopped at step 1: {detail}"));
        assert_eq!(v["unconfirmed"], false);
        assert_eq!(v["fire"]["enabled"], true);
    }
}

#[test]
fn s12_c06_every_end_names_its_step_and_a_refusal_leaves_the_laser_as_it_was() {
    let (mut s, id) = laser();
    confirm(&mut s, &id);
    fire(&mut s, &id, OWNER);
    ended(
        &mut s,
        &id,
        &json!({"failed": {"detail": "The door is open"}}),
    );
    let v = view(&mut s, &id, OWNER);
    assert_eq!(v["words"], "Fire stopped at step 1: The door is open.");
    assert_eq!(v["unconfirmed"], true);
    assert_eq!(v["steps"][0]["fired"], false);
    event(
        &mut s,
        &id,
        &json!({"event": "status", "idle": true}),
        OWNER,
    );
    fire(&mut s, &id, OWNER);
    ended(
        &mut s,
        &id,
        &json!({"refused": {"detail": "No recent status."}}),
    );
    let v = view(&mut s, &id, OWNER);
    assert_eq!(v["unconfirmed"], false);
    assert_eq!(v["words"], "Fire stopped at step 1: No recent status.");
}

#[test]
fn s12_c12_an_old_connector_hides_fire_and_a_member_has_nothing() {
    let (mut s, id) = laser();
    confirm(&mut s, &id);
    fire(&mut s, &id, OWNER);
    event(
        &mut s,
        &id,
        &json!({"event": "ended", "answer": {"kind": "unsupported"}}),
        OWNER,
    );
    let v = view(&mut s, &id, OWNER);
    assert_eq!(v["supported"], false);
    assert_eq!(v["fire"]["enabled"], false);
    assert_eq!(fire(&mut s, &id, OWNER), json!([]));
    assert_eq!(view(&mut s, &id, MEMBER)["available"], false);
    assert_eq!(
        s.machine_power_event(&id, r#"{"event":"fire"}"#, MEMBER, 1),
        r#"{"actions":[]}"#
    );
    assert_eq!(
        s.machine_power_event(&id, r#"{"event":"nonsense"}"#, OWNER, 1),
        "{}"
    );
}

#[test]
fn s12_c09_readings_draw_the_curve_and_a_bad_one_is_refused_in_its_field() {
    let (mut s, id) = laser();
    for (step, text) in [(0, "4"), (4, "20"), (9, "40")] {
        event(
            &mut s,
            &id,
            &json!({"event": "reading", "step": step, "text": text}),
            OWNER,
        );
    }
    event(
        &mut s,
        &id,
        &json!({"event": "reading", "step": 2, "text": "-1"}),
        OWNER,
    );
    let v = view(&mut s, &id, OWNER);
    assert_eq!(v["steps"][2]["error"], "A number, 0 or more");
    assert!(v["steps"][3]["error"].is_null(), "an empty step is a gap");
    assert_eq!(v["steps"][4]["watts"], 20.0);
    assert!(v["steps"][2]["watts"].is_null());
    let text = v["linearity"]["text"].as_str().unwrap();
    assert!(text.starts_with("Linearity error "), "{text}");
}

#[test]
fn s12_c04_c11_the_picks_and_the_committed_readings_are_stored_in_the_profile_record() {
    let (mut s, id) = laser();
    event(
        &mut s,
        &id,
        &json!({"event": "pick_floor", "percent": 12.0}),
        OWNER,
    );
    event(
        &mut s,
        &id,
        &json!({"event": "pick_saturation", "percent": 70.0}),
        OWNER,
    );
    event(
        &mut s,
        &id,
        &json!({"event": "reading", "step": 0, "text": "3.5"}),
        OWNER,
    );
    let stored = s
        .manufacturing
        .machine
        .profiles
        .find(&id)
        .unwrap()
        .power_test;
    assert_eq!(stored.floor, Some(12.0));
    assert_eq!(stored.saturation, Some(70.0));
    assert_eq!(stored.curve[0], None, "typing is not committing");
    event(&mut s, &id, &json!({"event": "commit"}), OWNER);
    let stored = s
        .manufacturing
        .machine
        .profiles
        .find(&id)
        .unwrap()
        .power_test;
    assert_eq!(stored.curve[0], Some(3.5));
    let v = view(&mut s, &id, OWNER);
    assert_eq!(v["floor"], 12.0);
    assert_eq!(v["summary"], "Marks from 12 % · curve of 1 readings");
    // An out-of-range pick is not stored.
    event(
        &mut s,
        &id,
        &json!({"event": "pick_floor", "percent": 140.0}),
        OWNER,
    );
    assert_eq!(
        s.manufacturing
            .machine
            .profiles
            .find(&id)
            .unwrap()
            .power_test
            .floor,
        None
    );
}

#[test]
fn s12_c04_a_pick_that_breaks_the_order_is_refused_with_words() {
    let (mut s, id) = laser();
    let pick = |s: &mut Session, name: &str, percent: f64| {
        event(s, &id, &json!({"event": name, "percent": percent}), OWNER);
    };
    let stored = |s: &Session| {
        s.manufacturing
            .machine
            .profiles
            .find(&id)
            .unwrap()
            .power_test
    };
    pick(&mut s, "pick_floor", 40.0);
    pick(&mut s, "pick_saturation", 40.0);
    assert_eq!(stored(&s).saturation, None);
    let words = view(&mut s, &id, OWNER)["words"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(words.starts_with("Not stored"), "{words}");
    pick(&mut s, "pick_saturation", 70.0);
    pick(&mut s, "pick_floor", 80.0);
    assert_eq!(stored(&s).floor, Some(40.0));
    assert_eq!(stored(&s).saturation, Some(70.0));
}

#[test]
fn s12_c10_the_scale_goes_to_the_head_only_on_the_press_and_never_to_the_controller() {
    let (mut s, id) = laser();
    assert!(s.add_machine_head(&id, [4; 16], 2));
    s.set_machine_value(&id, "head.0.power", "40", 3).unwrap();
    for (step, text) in [(0, "4"), (9, "38.24")] {
        event(
            &mut s,
            &id,
            &json!({"event": "reading", "step": step, "text": text}),
            OWNER,
        );
    }
    let v = view(&mut s, &id, OWNER);
    let row = &v["result"]["row"];
    assert_eq!(row["was"], "40.0 W");
    assert_eq!(row["new"], "38.2 W");
    // S14-C4: the source and its accuracy (2 % of the reading)
    assert_eq!(
        row["source"],
        "From the power meter readings, accuracy \u{b1}0.8 W"
    );
    assert_eq!(row["change"], "\u{2212}4.50 %");
    let head_w = |s: &Session| {
        s.manufacturing
            .machine
            .profiles
            .find(&id)
            .unwrap()
            .values
            .heads[0]
            .optical_power
            .unwrap()
            .watts()
    };
    assert!(
        (head_w(&s) - 40.0).abs() < 1e-9,
        "a proposal changes nothing"
    );
    let actions = event(&mut s, &id, &json!({"event": "use_scale"}), OWNER)["actions"].clone();
    assert_eq!(actions, json!([]), "nothing is sent to the controller");
    assert!((head_w(&s) - 38.2).abs() < 1e-9);
    // Fewer than two readings, or none at the full S, gives no proposal.
    let (mut s2, id2) = laser();
    assert!(s2.add_machine_head(&id2, [4; 16], 2));
    s2.set_machine_value(&id2, "head.0.power", "40", 3).unwrap();
    event(
        &mut s2,
        &id2,
        &json!({"event": "reading", "step": 9, "text": "38"}),
        OWNER,
    );
    assert_eq!(view(&mut s2, &id2, OWNER)["result"]["kind"], "empty");
}

#[test]
fn s12_c05_leaving_the_step_clears_the_checklist_and_stops_a_step_that_fires() {
    let (mut s, id) = laser();
    confirm(&mut s, &id);
    fire(&mut s, &id, OWNER);
    let left = event(&mut s, &id, &json!({"event": "back"}), OWNER)["actions"].clone();
    assert_eq!(left, json!([{"do": "stop"}]));
    let v = view(&mut s, &id, OWNER);
    assert!(
        v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["on"] == false)
    );
}
