//! Tests of closing round 4 of slice 1b: what the Set up steps and the fields of a moved machine
//! show of the connector's write (`ux-notes.md` 2.4).
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::tests::{CONNECTOR, cnc, message, rec, spindle_config, take, take_header, view};

fn change_view(s: &super::Session, id: &str) -> Value {
    serde_json::from_str(&s.machine_change_view_json(id)).unwrap()
}

fn sensor() -> String {
    json!({"scenario": "sensor", "safe_z": -5.0, "at": [-288.0, -15.0], "top": -45.0}).to_string()
}

/// S1b-C14 (a): the Set up steps of a machine whose connector holds another setup are locked with
/// the rows' words; a member is no owner of the tab, so only the block and a newer config lock.
#[test]
fn s1b_c14_the_steps_carry_the_lock_of_the_rows() {
    let (mut s, id) = cnc();
    assert!(change_view(&s, &id)["lock"].is_null());
    let _ = s.set_machine_value(&id, "program_header", "G21", 2);
    let config = spindle_config(&s, &id, &["G90"]);
    take(&mut s, &id, Some(&config), true);
    assert_eq!(
        change_view(&s, &id)["lock"],
        format!("{CONNECTOR} holds another setup")
    );
    assert!(
        s.machine_change_store(&id, &sensor(), 3)
            .contains("holds another setup"),
        "a locked machine stores nothing"
    );
    // a config this Curvyo cannot read
    let (mut s, id) = cnc();
    let mut newer = spindle_config(&s, &id, &[]);
    newer["format"] = json!(99);
    take(&mut s, &id, Some(&newer), true);
    assert_eq!(change_view(&s, &id)["lock"], "Needs a newer Curvyo to edit");
}

/// S1b-C14 (a): the description goes out as one write; the steps tell it while it is on its way
/// and when the connector refuses it or another owner was first.
#[test]
fn s1b_c14_the_steps_tell_their_write() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], true));
    assert!(change_view(&s, &id)["write"].is_null());
    assert_eq!(s.machine_change_store(&id, &sensor(), 2), "");
    assert_eq!(change_view(&s, &id)["write"]["state"], "writing");
    assert_eq!(change_view(&s, &id)["write"]["key"], "tool_change");
    let out: Value = serde_json::from_str(&s.machine_config_outgoing_json()).unwrap();
    assert_eq!(out["base"], "b1");
    let refusal = rec(
        "invalid",
        &json!({ "message": "spindle.change.safe_z_mm: too high" }),
    );
    s.machine_config_answer(&id, &refusal, 3);
    let write = change_view(&s, &id)["write"].clone();
    assert_eq!(write["state"], "invalid");
    assert_eq!(write["text"], "spindle.change.safe_z_mm: too high");
    // the same description again, then another owner was first
    assert_eq!(s.machine_change_store(&id, &sensor(), 4), "");
    let _ = s.machine_config_outgoing_json();
    let current = spindle_config(&s, &id, &["G90"]);
    let changed = rec(
        "changed",
        &json!({ "config": serde_json::from_str::<Value>(&message(Some(&current), Some("b9"))).unwrap() }),
    );
    s.machine_config_answer(&id, &changed, 5);
    assert_eq!(change_view(&s, &id)["write"]["state"], "changed");
}

/// S1b-C14 (c): a field waits for the push of a stored write as for the write itself, so the
/// typed text is not put back to the old one between the answer and the push.
#[test]
fn s1b_c14_a_field_waits_for_the_push_of_a_stored_write() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], true));
    let _ = s.set_machine_value(&id, "program_header", "G21", 2);
    let out: Value = serde_json::from_str(&s.machine_config_outgoing_json()).unwrap();
    let held = message(Some(&out["config"]), Some("b2"));
    let stored = rec(
        "stored",
        &json!({ "config": serde_json::from_str::<Value>(&held).unwrap() }),
    );
    s.machine_config_answer(&id, &stored, 3);
    let write: Value = serde_json::from_str(&s.machine_config_write_json(&id)).unwrap();
    assert_eq!(write["state"], "writing", "the push has not arrived");
    assert_eq!(write["key"], "program_header");
    s.connector_config_take(&id, &held, true, CONNECTOR, 4);
    assert_eq!(s.machine_config_write_json(&id), "null");
    assert_eq!(view(&s, &id)["standing"], "moved");
}

/// UX must (closing round 5): a failed write carries the time of the answer, so the 3 s alert of
/// "Changed by another owner" and "Not saved: Connection lost" is measured from it and not from
/// the moment a view mounts.
#[test]
fn s1b_c14_a_timed_failure_carries_the_time_of_its_answer() {
    let (mut s, id) = cnc();
    assert!(!take_header(&mut s, &id, &[], true));
    let _ = s.set_machine_value(&id, "program_header", "G21", 2);
    let _ = s.machine_config_outgoing_json();
    let current = spindle_config(&s, &id, &["G90"]);
    let changed = rec(
        "changed",
        &json!({ "config": serde_json::from_str::<Value>(&message(Some(&current), Some("b9"))).unwrap() }),
    );
    s.machine_config_answer(&id, &changed, 7_000);
    let write: Value = serde_json::from_str(&s.machine_config_write_json(&id)).unwrap();
    assert_eq!(write["state"], "changed");
    assert_eq!(write["at_ms"], 7_000);
    // a write that the lost connection ends
    let _ = s.set_machine_value(&id, "program_header", "G22", 8);
    let _ = s.machine_config_outgoing_json();
    s.connector_config_lost(&id, 9_500);
    let write: Value = serde_json::from_str(&s.machine_config_write_json(&id)).unwrap();
    assert_eq!(write["state"], "lost");
    assert_eq!(write["at_ms"], 9_500);
}
