//! `specs/3q0n` slice 11 at the session: the Calibrate step's view, the Mark's legs, the proposal
//! and its own press, the discards and the one source of steps per mm (S11-C1 to C10).
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::{SettingResult, WriteOutcome};
use serde_json::{Value, json};

use super::super::Session;
use super::test_run_tests::{LOST, OWNER, actions, answer, gentle, mill, mill_with};

const MEMBER: &str = r#"{"owner":false,"state":"Idle","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const BUSY: &str = r#"{"owner":true,"state":"Running","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
/// Not homed: the position is known to the connector but not trusted against the travel.
const UNHOMED: &str = r#"{"owner":true,"state":"Idle","homed":false,"at":[-100.0,-100.0,-30.0]}"#;

fn view(s: &Session, id: &str, ctx: &str) -> Value {
    serde_json::from_str(&s.machine_calibrate_view_json(id, ctx)).unwrap()
}

fn event(s: &mut Session, id: &str, e: &Value, ctx: &str, now: i64) -> Value {
    serde_json::from_str(&s.machine_calibrate_event(id, &e.to_string(), ctx, now)).unwrap()
}

fn measured(s: &mut Session, id: &str, text: &str, now: i64) {
    event(
        s,
        id,
        &json!({"event": "measured", "text": text}),
        OWNER,
        now,
    );
}

/// The controller's `$100` is 80.000 (the Ortur fixture): 98.6 of 100 gives 81.136.
const NEW_100: &str = "81.136";

#[test]
fn s11_c03_the_step_is_the_owners_with_x_y_and_z_on_a_mill_and_the_defaults() {
    let (mut s, id) = mill();
    let v = view(&s, &id, OWNER);
    assert_eq!(v["axes"], json!(["X", "Y", "Z"]));
    assert_eq!(v["commanded"]["text"], "100.000");
    assert_eq!(v["travel_line"], "X travel 410 mm (`$130`)");
    event(
        &mut s,
        &id,
        &json!({"event": "axis", "axis": "Z"}),
        OWNER,
        1,
    );
    let z = view(&s, &id, OWNER);
    assert_eq!(z["axis"], "Z");
    assert_eq!(z["commanded"]["text"], "10.000");
    // A member has no step and its calls change nothing.
    assert_eq!(view(&s, &id, MEMBER)["available"], false);
    assert_eq!(
        s.machine_calibrate_event(&id, r#"{"event":"mark"}"#, MEMBER, 1),
        "{}"
    );
    // A length above the axis's travel is refused with the number.
    event(
        &mut s,
        &id,
        &json!({"event": "commanded", "text": "500"}),
        OWNER,
        2,
    );
    let z = view(&s, &id, OWNER);
    assert_eq!(z["commanded"]["error"], "At most the Z travel, 60 mm");
}

#[test]
fn s11_c03_a_laser_has_x_and_y_only() {
    let mut s = Session::new(98_306);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
    let v = view(&s, &id, OWNER);
    assert_eq!(v["axes"], json!(["X", "Y"]));
    let lines: Vec<&str> = v["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_str().unwrap())
        .collect();
    // The laser has no read: its position is not trusted, so the size line is asked as well.
    assert_eq!(lines, ["lid", "eyes", "scrap", "hand", "fits"]);
    // Nothing is sent before every line is confirmed.
    assert_eq!(v["mark"]["cause"], "Not everything confirmed");
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "mark"}), OWNER, 1)),
        Vec::<Value>::new()
    );
}

#[test]
fn s11_c05_the_laser_mark_is_a_job_of_two_ticks_after_the_checklist_and_inside_the_travel() {
    let mut s = Session::new(98_308);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
    assert!(s.machine_settings_take_read(&id, &answer(&gentle(), &[]), 2));
    let at_home = r#"{"owner":true,"state":"Idle","homed":true,"at":[-100.0,-100.0,0.0]}"#;
    for line in ["lid", "eyes", "scrap", "hand"] {
        assert!(
            actions(&event(&mut s, &id, &json!({"event": "mark"}), at_home, 1)).is_empty(),
            "{line}"
        );
        event(
            &mut s,
            &id,
            &json!({"event": "confirm", "line": line, "on": true}),
            at_home,
            2,
        );
    }
    let a = actions(&event(&mut s, &id, &json!({"event": "mark"}), at_home, 3));
    assert_eq!(a.len(), 1);
    assert_eq!(a[0]["do"], "job");
    assert_eq!(a[0]["name"], "Calibrate X 100 mm");
    assert_eq!(
        (a[0]["dialect"].as_str(), a[0]["mode"].as_str()),
        (Some("gcode"), Some("laser"))
    );
    let text = a[0]["text"].as_str().unwrap();
    // 10 % of `$30` (1000), the typed default speed, two lit lines and the laser off at the end.
    assert!(text.contains("G1 Y5.000 F1500 S100"), "{text}");
    assert!(text.ends_with("M5\nS0\nG90\n"), "{text}");
    assert_eq!(text.matches("G1 ").count(), 2);
    assert_eq!(view(&s, &id, at_home)["phase"], "marking");
    // A Mark that would leave the known travel is refused with the number, nothing is sent.
    event(&mut s, &id, &json!({"event": "path_ended"}), at_home, 4);
    for line in ["lid", "eyes", "scrap", "hand"] {
        event(
            &mut s,
            &id,
            &json!({"event": "confirm", "line": line, "on": true}),
            at_home,
            5,
        );
    }
    let edge = r#"{"owner":true,"state":"Idle","homed":true,"at":[-30.0,-100.0,0.0]}"#;
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "mark"}), edge, 6)),
        Vec::<Value>::new()
    );
    assert!(
        view(&s, &id, edge)["failure"]
            .as_str()
            .unwrap()
            .contains("is outside the travel")
    );
    // Laser mode off: the ticks would not be what they say, so nothing is sent.
    let off = answer(&gentle().replace("$32=1", "$32=0"), &[]);
    assert!(s.machine_settings_take_read(&id, &off, 7));
    for line in ["lid", "eyes", "scrap", "hand"] {
        event(
            &mut s,
            &id,
            &json!({"event": "confirm", "line": line, "on": true}),
            at_home,
            8,
        );
    }
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "mark"}), at_home, 9)),
        Vec::<Value>::new()
    );
    assert_eq!(
        view(&s, &id, at_home)["failure"],
        "Laser mode is off ($32 is not 1)"
    );
}

#[test]
fn s11_c04_the_mill_mark_is_one_leg_per_press_z_first_and_never_a_cut() {
    let (mut s, id) = mill();
    let v = view(&s, &id, OWNER);
    let legs = v["legs"].as_array().unwrap();
    assert_eq!(legs.len(), 2);
    assert_eq!(legs[0]["press"], "Raise Z");
    assert_eq!(legs[1]["press"], "Move X 100 mm");
    assert_eq!(legs[1]["detail"], "From X -100.000 to X 0.000 machine");
    assert_eq!(legs[0]["control"]["enabled"], true);
    let first: Value = serde_json::from_str(&s.machine_calibrate_legs_json(&id, OWNER)).unwrap();
    let legs = first["legs"].as_array().unwrap();
    assert_eq!(legs.len(), 1, "one press, one leg");
    assert_eq!(legs[0]["z"], -1.0);
    assert!(legs[0].get("x").is_none() && legs[0].get("y").is_none());
    let a = actions(&event(&mut s, &id, &json!({"event": "mark"}), OWNER, 1));
    assert_eq!(a, vec![json!({"do": "move"})]);
    assert_eq!(view(&s, &id, OWNER)["phase"], "marking");
    // At the top the next leg is the move along X, toward plus.
    let at_top = r#"{"owner":true,"state":"Idle","homed":true,"at":[-100.0,-100.0,-1.0]}"#;
    event(&mut s, &id, &json!({"event": "path_ended"}), at_top, 2);
    let next: Value = serde_json::from_str(&s.machine_calibrate_legs_json(&id, at_top)).unwrap();
    assert_eq!(next["legs"][0]["x"], 0.0);
}

#[test]
fn s11_c06_a_mark_outside_the_travel_is_refused_with_the_number_and_nothing_is_sent() {
    let (mut s, id) = mill();
    let near_edge = r#"{"owner":true,"state":"Idle","homed":true,"at":[-30.0,-100.0,-1.0]}"#;
    let e: Value = serde_json::from_str(&s.machine_calibrate_legs_json(&id, near_edge)).unwrap();
    assert_eq!(e["error"], "X 70.000 is outside the travel (-410 to 0 mm).");
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "mark"}), near_edge, 1)),
        Vec::<Value>::new()
    );
    let v = view(&s, &id, near_edge);
    assert_eq!(
        v["failure"],
        "X 70.000 is outside the travel (-410 to 0 mm)."
    );
    assert_eq!(v["mark"]["enabled"], false);
    assert_eq!(v["phase"], "setup");
}

#[test]
fn s11_c06_an_unknown_position_needs_the_confirmed_size_and_stop_leaves_nothing_pending() {
    let (mut s, id) = mill();
    let v = view(&s, &id, UNHOMED);
    assert_eq!(v["lines"][0]["id"], "fits");
    assert_eq!(v["mark"]["cause"], "Not everything confirmed");
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "mark"}), UNHOMED, 1)),
        Vec::<Value>::new()
    );
    assert_eq!(
        view(&s, &id, UNHOMED)["failure"],
        "Not everything confirmed"
    );
    // Homing is on in the Ortur's table: not homed is "Home first", whatever was confirmed.
    event(
        &mut s,
        &id,
        &json!({"event": "confirm", "line": "fits", "on": true}),
        UNHOMED,
        2,
    );
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "mark"}), UNHOMED, 3)),
        Vec::<Value>::new()
    );
    assert_eq!(view(&s, &id, UNHOMED)["failure"], "Home first.");
    // Stop while marking cancels, and nothing is pending.
    event(&mut s, &id, &json!({"event": "mark"}), OWNER, 4);
    assert_eq!(view(&s, &id, OWNER)["phase"], "marking");
    let stop = actions(&event(&mut s, &id, &json!({"event": "stop"}), OWNER, 5));
    assert_eq!(stop, vec![json!({"do": "cancel"})]);
    let v = view(&s, &id, OWNER);
    assert_eq!(v["phase"], "setup");
    assert_eq!(v["failure"], "Stopped");
    // A job running, or a hold, greys the press with its cause.
    assert_eq!(view(&s, &id, BUSY)["mark"]["cause"], "A job is running");
}

#[test]
fn s11_c07_the_proposal_shows_old_new_and_percent_and_is_never_a_row_of_the_settings_tab() {
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1);
    let v = view(&s, &id, OWNER);
    let row = &v["result"]["row"];
    assert_eq!(v["result"]["kind"], "proposal");
    assert_eq!(row["key"], "$100");
    assert_eq!(row["was"], "80.000");
    assert_eq!(row["new"], format!("{NEW_100} steps/mm"));
    assert_eq!(row["change"], "+1.42 %");
    assert_eq!(row["press"]["enabled"], true);
    assert_eq!(
        v["result"]["measured_line"],
        "Measured 98.600 mm of 100.000 mm \u{b7} typed \u{b7} accuracy \u{b1}0.050 mm"
    );
    assert_eq!(
        v["result"]["announce"],
        format!("Proposal: X steps per mm {NEW_100}, plus 1.42 percent")
    );
    // Settings knows nothing of it: no changed row, no write of its own.
    assert_eq!(s.machine_settings_changed(&id), 0);
    assert_eq!(s.machine_settings_write_request(&id), "{}");
    let settings: Value = serde_json::from_str(&s.machine_settings_view_json(&id, OWNER)).unwrap();
    assert!(!settings.to_string().contains(NEW_100));
}

#[test]
fn s11_c02_a_bad_length_is_refused_a_far_one_is_flagged_and_a_close_one_is_within_tolerance() {
    let (mut s, id) = mill();
    for bad in ["0", "-3", "abc"] {
        measured(&mut s, &id, bad, 1);
        let v = view(&s, &id, OWNER);
        assert_eq!(v["measured"]["error"], "A positive number", "{bad}");
        assert_eq!(v["result"]["kind"], "empty", "{bad}");
    }
    measured(&mut s, &id, "30", 2);
    let v = view(&s, &id, OWNER);
    assert_eq!(
        v["result"]["row"]["far"],
        "30.000 mm is far from what was commanded (100.000 mm)."
    );
    measured(&mut s, &id, "100.02", 3);
    assert_eq!(view(&s, &id, OWNER)["result"]["kind"], "within");
    assert_eq!(view(&s, &id, OWNER)["summary"], "X checked");
}

#[test]
fn s11_c07_a_large_correction_needs_a_second_measurement_before_the_press() {
    let (mut s, id) = mill();
    measured(&mut s, &id, "90", 1);
    let v = view(&s, &id, OWNER);
    assert_eq!(
        v["result"]["row"]["press"]["cause"],
        "Measure a second time"
    );
    assert!(v["again"].is_object());
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "write"}), OWNER, 2)),
        Vec::<Value>::new()
    );
    event(
        &mut s,
        &id,
        &json!({"event": "again", "text": "90.03"}),
        OWNER,
        3,
    );
    assert_eq!(
        view(&s, &id, OWNER)["result"]["row"]["press"]["enabled"],
        true
    );
    let mut other = mill().0;
    let id2 = other
        .duplicate_machine("generic-grbl-router", [6; 16], 1)
        .unwrap();
    assert!(other.machine_settings_take_read(&id2, &answer(&gentle(), &[]), 2));
    measured(&mut other, &id2, "90", 1);
    event(
        &mut other,
        &id2,
        &json!({"event": "again", "text": "91"}),
        OWNER,
        3,
    );
    let v = view(&other, &id2, OWNER);
    assert_eq!(v["result"]["kind"], "differ");
    assert_eq!(
        v["result"]["differ_line"],
        "The two measurements differ by 1.000 mm, more than \u{b1}0.050 mm. No change proposed."
    );
}

#[test]
fn s11_c07_c08_the_second_measurement_is_kept_across_syncs_and_the_press_then_writes() {
    let (mut s, id) = mill();
    measured(&mut s, &id, "90", 1);
    event(
        &mut s,
        &id,
        &json!({"event": "again", "text": "90.03"}),
        OWNER,
        2,
    );
    // The clock and the unchanged state told again change nothing.
    s.machine_calibrate_sync(&id, OWNER, 3);
    s.machine_calibrate_sync(&id, OWNER, 4);
    let v = view(&s, &id, OWNER);
    assert_eq!(v["result"]["row"]["press"]["enabled"], true);
    let a = actions(&event(&mut s, &id, &json!({"event": "write"}), OWNER, 5));
    assert_eq!(
        a.len(),
        1,
        "the agreeing second measurement lets the press write"
    );
    assert_eq!(a[0]["rows"][0]["key"], "$100");
    // A measurement typed while busy waits for Idle and is not dropped by a repeated Busy.
    let (mut s, id) = mill();
    event(
        &mut s,
        &id,
        &json!({"event": "measured", "text": "98.6"}),
        BUSY,
        1,
    );
    s.machine_calibrate_sync(&id, BUSY, 2);
    s.machine_calibrate_sync(&id, OWNER, 3);
    assert_eq!(view(&s, &id, OWNER)["result"]["kind"], "proposal");
    // The "differ" line stays until the next measurement.
    let (mut s, id) = mill();
    measured(&mut s, &id, "90", 1);
    event(
        &mut s,
        &id,
        &json!({"event": "again", "text": "91"}),
        OWNER,
        2,
    );
    s.machine_calibrate_sync(&id, OWNER, 3);
    assert_eq!(view(&s, &id, OWNER)["result"]["kind"], "differ");
}

#[test]
fn s11_c14_nothing_of_the_loop_is_stored_in_the_project_or_its_history() {
    let (mut s, id) = mill();
    let history = s.undo_len();
    let record = format!("{:?}", s.manufacturing.cnc.find(&id));
    for text in ["98.6", "90"] {
        measured(&mut s, &id, text, 1);
    }
    event(
        &mut s,
        &id,
        &json!({"event": "again", "text": "90.03"}),
        OWNER,
        2,
    );
    event(&mut s, &id, &json!({"event": "write"}), OWNER, 3);
    event(&mut s, &id, &json!({"event": "back"}), OWNER, 4);
    assert_eq!(s.undo_len(), history);
    assert_eq!(format!("{:?}", s.manufacturing.cnc.find(&id)), record);
}

#[test]
fn s11_c08_the_press_writes_that_key_alone_with_base_and_reason_and_the_answer_is_kept() {
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1);
    let a = actions(&event(&mut s, &id, &json!({"event": "write"}), OWNER, 2));
    assert_eq!(a.len(), 1);
    assert_eq!(a[0]["do"], "write");
    // S14-C4: the kind and the measured length go to the one log line.
    assert_eq!(
        a[0]["reason"],
        json!({"calibration_measured": {"measured_um": 98_600}})
    );
    let rows = a[0]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "that key only");
    assert_eq!(rows[0]["key"], "$100");
    assert_eq!(rows[0]["value"], NEW_100);
    assert_eq!(rows[0]["base"], "80.000", "the controller's last read");
    // The answer: the table after it replaces the read, the row is gone, the Was is the new value.
    let table = answer(
        &gentle().replace("$100=80.000", &format!("$100={NEW_100}")),
        &[],
    );
    let table: Value = serde_json::from_str(&table).unwrap();
    let result = SettingResult {
        key: "$100".parse().unwrap(),
        outcome: WriteOutcome::Written,
    };
    let written = json!({"kind": "written", "results": [result], "table": table["table"]});
    event(
        &mut s,
        &id,
        &json!({"event": "written", "answer": written}),
        OWNER,
        3,
    );
    let v = view(&s, &id, OWNER);
    assert_eq!(v["result"]["kind"], "empty");
    assert_eq!(v["summary"], format!("X {NEW_100}"));
    assert_eq!(v["check_again"], true);
    assert_eq!(v["failure"], Value::Null);
}

#[test]
fn s11_c08_a_stale_proposal_a_locked_key_and_a_busy_machine_write_nothing() {
    // Stale: the controller answers Changed with its current value.
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1);
    event(&mut s, &id, &json!({"event": "write"}), OWNER, 2);
    let table: Value = serde_json::from_str(&answer(
        &gentle().replace("$100=80.000", "$100=85.000"),
        &[],
    ))
    .unwrap();
    let result = SettingResult {
        key: "$100".parse().unwrap(),
        outcome: WriteOutcome::Changed,
    };
    let written = json!({"kind": "written", "results": [result], "table": table["table"]});
    event(
        &mut s,
        &id,
        &json!({"event": "written", "answer": written}),
        OWNER,
        3,
    );
    let v = view(&s, &id, OWNER);
    assert_eq!(
        v["failure"],
        "Not written: $100 is now 85.000 on the controller; this proposal was computed from 80.000. Measure again."
    );
    assert_eq!(v["result"]["kind"], "empty");
    // Locked: the press is replaced by the lock, and no write goes out.
    let (mut s, id) = mill_with(&["$100"]);
    measured(&mut s, &id, "98.6", 1);
    let v = view(&s, &id, OWNER);
    assert!(
        v["result"]["row"]["locked"]
            .as_str()
            .unwrap()
            .starts_with("Locked")
    );
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "write"}), OWNER, 2)),
        Vec::<Value>::new()
    );
    // Busy: not even a proposal, so nothing to press.
    let (mut s, id) = mill();
    event(
        &mut s,
        &id,
        &json!({"event": "measured", "text": "98.6"}),
        BUSY,
        1,
    );
    assert_eq!(view(&s, &id, BUSY)["result"]["kind"], "empty");
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "write"}), BUSY, 2)),
        Vec::<Value>::new()
    );
}

#[test]
fn s11_c09_back_stop_a_lost_connection_a_busy_state_and_ten_minutes_discard_the_proposal() {
    let discarded = |s: &Session, id: &str| view(s, id, OWNER)["result"]["kind"] == "empty";
    for what in ["back", "stop"] {
        let (mut s, id) = mill();
        measured(&mut s, &id, "98.6", 1);
        event(&mut s, &id, &json!({"event": what}), OWNER, 2);
        assert!(discarded(&s, &id), "{what}");
        assert_eq!(
            view(&s, &id, OWNER)["measured"]["text"],
            "98.6",
            "the number stays"
        );
    }
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1);
    s.machine_calibrate_sync(&id, LOST, 2);
    assert!(discarded(&s, &id), "lost");
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1);
    s.machine_calibrate_sync(&id, BUSY, 2);
    assert!(discarded(&s, &id), "busy");
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1_000);
    s.machine_calibrate_sync(&id, OWNER, 1_000 + 599_000);
    assert!(!discarded(&s, &id), "before ten minutes");
    s.machine_calibrate_sync(&id, OWNER, 1_000 + 600_000);
    assert!(discarded(&s, &id), "ten minutes");
    // Nothing of the loop is stored: no record, no history step.
    assert_eq!(s.machine_settings_changed(&id), 0);
}

#[test]
fn s11_c01_the_old_value_is_the_controllers_last_read_never_a_typed_edit() {
    let (mut s, id) = mill();
    // The maker types 99 into the Settings row; the proposal still starts from the read.
    assert_eq!(s.machine_settings_edit(&id, "$100", "99"), "{}");
    measured(&mut s, &id, "98.6", 1);
    assert_eq!(view(&s, &id, OWNER)["result"]["row"]["was"], "80.000");
    // Without a read of the key: greyed "Read the settings first", and no proposal.
    let mut fresh = Session::new(98_307);
    let id2 = fresh
        .duplicate_machine("generic-grbl-router", [8; 16], 1)
        .unwrap();
    assert_eq!(
        view(&fresh, &id2, OWNER)["measured_cause"],
        "Read the settings first"
    );
    measured(&mut fresh, &id2, "98.6", 1);
    assert_eq!(view(&fresh, &id2, OWNER)["result"]["kind"], "empty");
}

/// S11-C10: no path of the assistant or the test run produces a `$100` to `$102` row; the
/// database pick (qhxy) and the power test (slice 12) do not exist yet and are not covered.
#[test]
fn s11_c10_the_assistant_and_the_test_run_never_produce_a_steps_per_mm_row() {
    use super::assistant::{all_targets, key_of};
    for target in all_targets() {
        let key = key_of(target).to_string();
        assert!(
            !["$100", "$101", "$102"].contains(&key.as_str()),
            "{target:?} -> {key}"
        );
    }
    let (mut s, id) = mill();
    let answers = json!({"kind": "mill_medium", "kinematics": "gantry", "drive_x": "belt",
        "drive_y": "belt", "drive_z": "lead_screw", "rigidity": "light", "limit_switches": "yes"});
    s.machine_setup_answer(&id, &answers.to_string(), 5);
    let setup: Value = serde_json::from_str(&s.machine_setup_view_json(&id, OWNER)).unwrap();
    for row in setup["rows"].as_array().unwrap() {
        assert!(
            !["$100", "$101", "$102"].contains(&row["key"].as_str().unwrap()),
            "{row}"
        );
    }
    let settings = s.machine_settings_write_request(&id);
    assert!(!settings.contains("$100") && !settings.contains("$101") && !settings.contains("$102"));
}
