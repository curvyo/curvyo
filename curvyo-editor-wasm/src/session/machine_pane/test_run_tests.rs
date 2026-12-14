//! `specs/3q0n` slice 4b at the session: the run's checklist gate, the rows of a level, Stop and
//! its restore, the lost connection, the direction check and the pattern's legs (S4b-C3 to C11).
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::{
    SettingKey, SettingResult, SettingText, SettingsTable, WriteOutcome, read_text,
};
use serde_json::{Value, json};

use super::super::Session;

const ORTUR: &str = include_str!("../../../../tests/fixtures/machine_settings_grbl.txt");
pub(super) const OWNER: &str =
    r#"{"owner":true,"state":"Idle","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
pub(super) const LOST: &str = r#"{"owner":true,"cause":"Connection lost","state":null}"#;

/// The Ortur's table with motion values inside a light mill's caps.
pub(super) fn gentle() -> String {
    ORTUR
        .replace("$110=20040.000", "$110=1500.000")
        .replace("$111=20040.000", "$111=1500.000")
        .replace("$120=2000.000", "$120=60.000")
        .replace("$121=1800.000", "$121=60.000")
        .replace("$122=200.000", "$122=30.000")
}

pub(super) fn answer(text: &str, locks: &[&str]) -> String {
    let table = read_text(text).table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    let locks: Vec<Value> = locks.iter().map(|k| json!({"key": k})).collect();
    json!({"settings": settings, "table": table, "locks": locks}).to_string()
}

pub(super) fn mill_with(locks: &[&str]) -> (Session, String) {
    let mut s = Session::new(98_305);
    let id = s
        .duplicate_machine("generic-grbl-router", [5; 16], 1)
        .unwrap();
    assert!(s.machine_settings_take_read(&id, &answer(&gentle(), locks), 2));
    (s, id)
}

pub(super) fn mill() -> (Session, String) {
    mill_with(&[])
}

pub(super) fn event(s: &mut Session, id: &str, e: &Value, ctx: &str) -> Value {
    serde_json::from_str(&s.machine_test_run_event(id, &e.to_string(), ctx, 10)).unwrap()
}

pub(super) fn actions(v: &Value) -> Vec<Value> {
    v["actions"].as_array().cloned().unwrap_or_default()
}

pub(super) fn confirm_all(s: &mut Session, id: &str) {
    for line in ["clear", "spindle_off", "hand_on_stop", "marked"] {
        event(
            s,
            id,
            &json!({"event": "confirm", "line": line, "on": true}),
            OWNER,
        );
    }
}

pub(super) fn view(s: &Session, id: &str) -> Value {
    serde_json::from_str(&s.machine_test_run_view_json(id, OWNER)).unwrap()
}

pub(super) fn rows_of(action: &Value) -> Vec<(String, String)> {
    action["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["key"].as_str().unwrap().to_owned(),
                r["value"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// What the controller answers to `action`'s rows: every row written, the table after them.
pub(super) fn written(s: &Session, id: &str, action: &Value, outcome: &WriteOutcome) -> Value {
    let _ = s;
    let mut table: SettingsTable = read_text(&gentle()).table;
    let mut results = Vec::new();
    for (key, value) in rows_of(action) {
        let key: SettingKey = key.parse().unwrap();
        table.insert(key.clone(), SettingText::new(&value).unwrap());
        results.push(SettingResult {
            key,
            outcome: outcome.clone(),
        });
    }
    let _ = id;
    json!({"kind": "written", "results": results, "table": table})
}

#[test]
fn s4b_c05_a_member_has_no_run_and_the_calls_change_nothing() {
    let (mut s, id) = mill();
    let v: Value = serde_json::from_str(&s.machine_test_run_view_json(&id, MEMBER)).unwrap();
    assert_eq!(v["available"], false);
    assert_eq!(
        s.machine_test_run_event(&id, r#"{"event":"run"}"#, MEMBER, 1),
        "{}"
    );
    assert_eq!(
        s.machine_test_run_event(
            &id,
            r#"{"event":"written","answer":{"kind":"failed"}}"#,
            MEMBER,
            1
        ),
        "{}"
    );
}

#[test]
fn s4b_c04_nothing_goes_out_before_every_line_is_confirmed() {
    let (mut s, id) = mill();
    assert_eq!(view(&s, &id)["run"]["cause"], "Not everything confirmed");
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "run"}), OWNER)),
        Vec::<Value>::new()
    );
    for line in ["clear", "spindle_off", "hand_on_stop"] {
        event(
            &mut s,
            &id,
            &json!({"event": "confirm", "line": line, "on": true}),
            OWNER,
        );
        assert_eq!(
            actions(&event(&mut s, &id, &json!({"event": "run"}), OWNER)),
            Vec::<Value>::new(),
            "{line}"
        );
    }
    event(
        &mut s,
        &id,
        &json!({"event": "confirm", "line": "marked", "on": true}),
        OWNER,
    );
    assert_eq!(view(&s, &id)["run"]["enabled"], true);
    let go = actions(&event(&mut s, &id, &json!({"event": "run"}), OWNER));
    assert_eq!(go.len(), 1);
    assert_eq!(go[0]["do"], "write");
}

#[test]
fn s4b_c04_a_busy_machine_and_an_unknown_position_ask_before_anything_goes_out() {
    let (s, id) = mill();
    let busy = r#"{"owner":true,"state":"Running","homed":true}"#;
    let v: Value = serde_json::from_str(&s.machine_test_run_view_json(&id, busy)).unwrap();
    assert_eq!(v["run"]["cause"], "A job is running");
    // Not homed: the fifth line appears and gates the run too.
    let unhomed = r#"{"owner":true,"state":"Idle","homed":false}"#;
    let v: Value = serde_json::from_str(&s.machine_test_run_view_json(&id, unhomed)).unwrap();
    let ids: Vec<&str> = v["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["clear", "spindle_off", "hand_on_stop", "marked", "fits"]
    );
}

#[test]
fn s4b_c06_run_level_one_writes_exactly_the_four_rows_of_its_pattern_with_their_bases() {
    let (mut s, id) = mill();
    confirm_all(&mut s, &id);
    let go = actions(&event(&mut s, &id, &json!({"event": "run"}), OWNER));
    let rows = rows_of(&go[0]);
    let keys: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(keys, ["$110", "$111", "$120", "$121"], "no Z row, no $11");
    assert!(
        rows.iter()
            .any(|r| r == &("$110".to_owned(), "500.000".to_owned())),
        "{rows:?}"
    );
    assert!(
        rows.iter()
            .any(|r| r == &("$120".to_owned(), "20.000".to_owned())),
        "{rows:?}"
    );
    assert_eq!(
        go[0]["rows"][0]["base"], "1500.000",
        "the controller's value is the base"
    );
    let answer = written(&s, &id, &go[0], &WriteOutcome::Written);
    let next = actions(&event(
        &mut s,
        &id,
        &json!({"event": "written", "answer": answer}),
        OWNER,
    ));
    assert_eq!(next, [json!({"do": "move"})]);
}

#[test]
fn s4b_c06_a_locked_row_sends_nothing_says_which_and_does_not_step() {
    let (mut s, id) = mill_with(&["$111"]);
    confirm_all(&mut s, &id);
    let went = actions(&event(&mut s, &id, &json!({"event": "run"}), OWNER));
    assert_eq!(
        went,
        [json!({"do": "end", "ending": "locked"})],
        "nothing is written"
    );
    assert_eq!(view(&s, &id)["failure"], "$111 locked, not changed.");
    assert_eq!(view(&s, &id)["faster"]["enabled"], false);
}

fn at_answers(s: &mut Session, id: &str) {
    confirm_all(s, id);
    let go = actions(&event(s, id, &json!({"event": "run"}), OWNER));
    let answer = written(s, id, &go[0], &WriteOutcome::Written);
    event(s, id, &json!({"event": "written", "answer": answer}), OWNER);
    event(s, id, &json!({"event": "path_ended"}), OWNER);
}

#[test]
fn s4b_c09_stop_cancels_and_restores_the_values_from_before_with_one_write() {
    let (mut s, id) = mill();
    confirm_all(&mut s, &id);
    let go = actions(&event(&mut s, &id, &json!({"event": "run"}), OWNER));
    let answer = written(&s, &id, &go[0], &WriteOutcome::Written);
    event(
        &mut s,
        &id,
        &json!({"event": "written", "answer": answer}),
        OWNER,
    );
    let stop = actions(&event(&mut s, &id, &json!({"event": "stop"}), OWNER));
    assert_eq!(stop[0], json!({"do": "cancel"}));
    assert_eq!(stop[1]["do"], "write");
    assert_eq!(stop.len(), 2);
    let rows = rows_of(&stop[1]);
    assert!(
        rows.contains(&("$110".to_owned(), "1500.000".to_owned())),
        "{rows:?}"
    );
    assert!(
        rows.contains(&("$121".to_owned(), "60.000".to_owned())),
        "{rows:?}"
    );
}

#[test]
fn s4b_c07_keep_ends_the_run_and_nothing_is_restored_by_a_later_stop() {
    let (mut s, id) = mill();
    at_answers(&mut s, &id);
    event(
        &mut s,
        &id,
        &json!({"event": "return", "answer": "yes"}),
        OWNER,
    );
    assert_eq!(view(&s, &id)["faster"]["enabled"], true);
    let kept = actions(&event(
        &mut s,
        &id,
        &json!({"event": "answer", "choice": "keep"}),
        OWNER,
    ));
    assert_eq!(kept, [json!({"do": "end", "ending": "kept"})]);
    assert_eq!(
        actions(&event(&mut s, &id, &json!({"event": "stop"}), OWNER)),
        Vec::<Value>::new()
    );
    assert_eq!(view(&s, &id)["summary"], "Kept level 1 \u{b7} 500 mm/min");
}

#[test]
fn s4b_c07_the_kept_rows_are_changed_rows_against_the_values_before_the_run() {
    let (mut s, id) = mill();
    at_answers(&mut s, &id);
    event(
        &mut s,
        &id,
        &json!({"event": "return", "answer": "yes"}),
        OWNER,
    );
    event(
        &mut s,
        &id,
        &json!({"event": "answer", "choice": "keep"}),
        OWNER,
    );
    // The controller holds level 1 now (500 and 20); the dots say what it was before.
    let view: Value = serde_json::from_str(&s.machine_settings_view_json(&id, OWNER)).unwrap();
    let row = |key: &str| {
        view["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["rows"].as_array().unwrap().clone())
            .find(|r| r["key"] == key)
            .unwrap()
    };
    assert_eq!(row("$110")["changed"], true);
    assert_eq!(row("$110")["was"], "1500.000");
    assert_eq!(
        row("$112")["changed"],
        false,
        "a row outside the pattern is untouched"
    );
    // Nothing is pending to write: the rows are already on the controller.
    assert_eq!(s.machine_settings_write_request(&id), "{}");
    // Reverting a kept row asks for the old value back as an ordinary changed row.
    assert!(s.machine_settings_revert(&id, "$110"));
    assert!(s.machine_settings_write_request(&id).contains("1500"));
}

#[test]
fn s4b_c10_a_lost_connection_writes_nothing_and_restore_stays_offered_after_it_returns() {
    let (mut s, id) = mill();
    at_answers(&mut s, &id);
    let lost: Value = serde_json::from_str(&s.machine_test_run_sync(&id, LOST)).unwrap();
    assert_eq!(actions(&lost), [json!({"do": "end", "ending": "lost"})]);
    assert_eq!(
        view(&s, &id)["failure"],
        "Connection lost at level 1. The controller keeps level 1."
    );
    // Back again: nothing is written by itself, the settings are read again (once), Restore
    // previous values is offered.
    let back: Value = serde_json::from_str(&s.machine_test_run_sync(&id, OWNER)).unwrap();
    assert_eq!(actions(&back), [json!({"do": "read"})]);
    let again: Value = serde_json::from_str(&s.machine_test_run_sync(&id, OWNER)).unwrap();
    assert_eq!(actions(&again), Vec::<Value>::new());
    assert_eq!(view(&s, &id)["restore"]["enabled"], true);
    let restore = actions(&event(&mut s, &id, &json!({"event": "restore"}), OWNER));
    assert_eq!(restore[0]["do"], "write");
    assert!(rows_of(&restore[0]).contains(&("$110".to_owned(), "1500.000".to_owned())));
}

#[test]
fn s4b_c10_after_an_app_restart_there_is_no_previous_value_to_restore() {
    let (s, id) = mill();
    assert_eq!(view(&s, &id)["restore"]["enabled"], false);
    assert_eq!(view(&s, &id)["phase"], "setup");
}

#[test]
fn s4b_c11_a_no_to_a_direction_flips_the_mask_as_a_changed_row_and_writes_nothing() {
    let (mut s, id) = mill();
    let out = event(
        &mut s,
        &id,
        &json!({"event": "direction", "axis": "x", "yes": false}),
        OWNER,
    );
    assert_eq!(actions(&out), Vec::<Value>::new(), "no write is asked for");
    let v = view(&s, &id);
    assert_eq!(v["directions"]["row"]["key"], "$3");
    assert_eq!(v["directions"]["row"]["changed"], true);
    assert_eq!(v["directions"]["row"]["value"], "1");
    assert_eq!(s.machine_settings_changed(&id), 1);
    assert!(
        s.machine_settings_write_request(&id).contains("\"$3\""),
        "a changed row of Settings"
    );
    // A Yes after it takes the proposal back.
    event(
        &mut s,
        &id,
        &json!({"event": "direction", "axis": "x", "yes": true}),
        OWNER,
    );
    assert_eq!(s.machine_settings_changed(&id), 0);
    assert_eq!(view(&s, &id)["directions"]["row"], Value::Null);
}

#[test]
fn s4b_c03_the_legs_start_with_the_lift_stay_inside_the_travel_and_end_at_the_start() {
    let (mut s, id) = mill();
    confirm_all(&mut s, &id);
    event(&mut s, &id, &json!({"event": "run"}), OWNER);
    let legs: Value = serde_json::from_str(&s.machine_test_run_legs_json(&id, OWNER)).unwrap();
    let legs = legs["legs"].as_array().unwrap();
    assert_eq!(legs[0], json!({"z": -1.0, "feed": legs[0]["feed"]}));
    assert_eq!(legs.len(), 31, "a lift and three rounds of ten");
    let mut at = [-100.0, -100.0, -30.0];
    for leg in legs {
        for (i, k) in ["x", "y", "z"].iter().enumerate() {
            if let Some(v) = leg[k].as_f64() {
                at[i] = v;
            }
        }
        assert!(
            at[0] >= -410.0 && at[0] <= 0.0 && at[1] >= -400.0 && at[1] <= 0.0,
            "{at:?}"
        );
    }
    assert_eq!(at, [-100.0, -100.0, -1.0]);
    // Level 1's rate is the feed of the X moves.
    assert_eq!(legs[1]["feed"], 500.0);
}

#[test]
fn s4b_c03_a_typed_size_is_clamped_and_a_bad_one_stops_the_run_before_it_starts() {
    let (mut s, id) = mill();
    event(
        &mut s,
        &id,
        &json!({"event": "size", "text": "9999"}),
        OWNER,
    );
    let v = view(&s, &id);
    assert_eq!(v["size_note"], "Size clamped to the travel: 400 mm");
    event(&mut s, &id, &json!({"event": "size", "text": "abc"}), OWNER);
    let v = view(&s, &id);
    assert_eq!(v["run"]["cause"], "Not a valid number");
    confirm_all(&mut s, &id);
    let legs: Value = serde_json::from_str(&s.machine_test_run_legs_json(&id, OWNER)).unwrap();
    assert_eq!(legs["error"], "Not a valid number");
}

#[test]
fn s4b_c03_the_z_pick_runs_only_the_z_rows_and_a_laser_has_no_pick() {
    let (mut s, id) = mill();
    event(&mut s, &id, &json!({"event": "axes", "z": true}), OWNER);
    confirm_all(&mut s, &id);
    let go = actions(&event(&mut s, &id, &json!({"event": "run"}), OWNER));
    let keys: Vec<String> = rows_of(&go[0]).into_iter().map(|r| r.0).collect();
    assert_eq!(keys, ["$112", "$122"]);
    let legs: Value = serde_json::from_str(&s.machine_test_run_legs_json(&id, OWNER)).unwrap();
    assert!(
        legs["legs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["x"].is_null() && l["y"].is_null())
    );
}

/// S4b-C12 on the virtual GRBL's settings: the scripted maker answers the Return check and the
/// run's writes land in the virtual controller's table. Not covered: the machine simulator's
/// `lost_steps` event (SIM-M1, SIM-M2) and its mirrored axis (SIM-M4), which are not integrated
/// (`docs/technical-debt.md`); a scripted answer stands in for them.
mod s4b_c12 {
    use super::*;
    use curvyo_connector_core::virtual_grbl::GrblSettings;

    fn table(grbl: &GrblSettings) -> SettingsTable {
        read_text(&grbl.listing().join("\n")).table
    }

    fn start() -> (Session, String, GrblSettings) {
        let grbl = GrblSettings::default();
        let mut s = Session::new(98_306);
        let id = s
            .duplicate_machine("generic-grbl-router", [6; 16], 1)
            .unwrap();
        let settings = curvyo_connector_core::ControllerSettings::from_table(&table(&grbl));
        let answer = json!({"settings": settings, "table": table(&grbl), "locks": []});
        assert!(s.machine_settings_take_read(&id, &answer.to_string(), 2));
        (s, id, grbl)
    }

    /// Does the writes of `actions` on the controller, answering each, and returns what is left
    /// to do (the moves and the endings), in order.
    fn drive(s: &mut Session, id: &str, grbl: &mut GrblSettings, actions: &Value) -> Vec<String> {
        let mut queue: Vec<Value> = actions["actions"].as_array().cloned().unwrap_or_default();
        let mut left = Vec::new();
        while !queue.is_empty() {
            let action = queue.remove(0);
            match action["do"].as_str().unwrap() {
                "write" => {
                    let mut results = Vec::new();
                    for row in action["rows"].as_array().unwrap() {
                        let n: u16 = row["key"].as_str().unwrap()[1..].parse().unwrap();
                        // A level's base is the controller's value; a restore has none (the
                        // connector compares with the `$$` it reads first).
                        if let Some(base) = row["base"].as_str() {
                            assert_eq!(
                                base,
                                format!("{:.3}", grbl.get(n)),
                                "the base is the controller's value"
                            );
                        }
                        grbl.set(n, row["value"].as_str().unwrap()).unwrap();
                        results.push(SettingResult {
                            key: SettingKey::of(n),
                            outcome: WriteOutcome::Written,
                        });
                    }
                    let answer =
                        json!({"kind": "written", "results": results, "table": table(grbl)});
                    let next = event(s, id, &json!({"event": "written", "answer": answer}), OWNER);
                    let mut rest = actions_of(&next);
                    rest.extend(queue);
                    queue = rest;
                }
                "move" => left.push("move".to_owned()),
                "cancel" => left.push("cancel".to_owned()),
                _ => left.push(action["ending"].as_str().unwrap().to_owned()),
            }
        }
        left
    }

    fn actions_of(v: &Value) -> Vec<Value> {
        v["actions"].as_array().cloned().unwrap_or_default()
    }

    fn press(s: &mut Session, id: &str, grbl: &mut GrblSettings, e: &Value) -> Vec<String> {
        let out = event(s, id, e, OWNER);
        drive(s, id, grbl, &out)
    }

    fn level_one(s: &mut Session, id: &str, grbl: &mut GrblSettings) {
        confirm_all(s, id);
        assert_eq!(press(s, id, grbl, &json!({"event": "run"})), ["move"]);
        event(s, id, &json!({"event": "path_ended"}), OWNER);
    }

    #[test]
    fn s4b_c12_a_level_the_machine_cannot_hold_is_answered_no_and_the_run_ends_one_level_back() {
        let (mut s, id, mut grbl) = start();
        assert_eq!((grbl.get(110), grbl.get(120)), (500.0, 10.0));
        level_one(&mut s, &id, &mut grbl);
        assert_eq!((grbl.get(110), grbl.get(120)), (500.0, 20.0), "level 1");
        press(
            &mut s,
            &id,
            &mut grbl,
            &json!({"event": "return", "answer": "yes"}),
        );
        assert_eq!(
            press(
                &mut s,
                &id,
                &mut grbl,
                &json!({"event": "answer", "choice": "faster"})
            ),
            ["move"]
        );
        assert_eq!(
            (grbl.get(110), grbl.get(111), grbl.get(120)),
            (625.0, 625.0, 25.0),
            "level 2"
        );
        event(&mut s, &id, &json!({"event": "path_ended"}), OWNER);
        press(
            &mut s,
            &id,
            &mut grbl,
            &json!({"event": "return", "answer": "yes"}),
        );
        assert_eq!(
            press(
                &mut s,
                &id,
                &mut grbl,
                &json!({"event": "answer", "choice": "faster"})
            ),
            ["move"]
        );
        assert_eq!(
            grbl.get(110),
            781.0,
            "level 3: above the model's limit, the head loses a step"
        );
        event(&mut s, &id, &json!({"event": "path_ended"}), OWNER);
        // The script answers No exactly when the model stalls: the run steps back and ends.
        let ended = press(
            &mut s,
            &id,
            &mut grbl,
            &json!({"event": "return", "answer": "no"}),
        );
        assert_eq!(ended, ["lost_step"]);
        assert_eq!(
            (grbl.get(110), grbl.get(111), grbl.get(120), grbl.get(121)),
            (625.0, 625.0, 25.0, 25.0),
            "level 2 stays"
        );
        assert_eq!(view(&s, &id)["summary"], "Kept level 2 after a lost step");
        assert_eq!(
            grbl.get(112),
            500.0,
            "no row outside the pattern was touched"
        );
    }

    #[test]
    fn s4b_c12_stop_restores_the_earlier_values_and_a_scripted_keep_keeps_the_level() {
        let (mut s, id, mut grbl) = start();
        level_one(&mut s, &id, &mut grbl);
        press(
            &mut s,
            &id,
            &mut grbl,
            &json!({"event": "return", "answer": "yes"}),
        );
        press(
            &mut s,
            &id,
            &mut grbl,
            &json!({"event": "answer", "choice": "faster"}),
        );
        assert_eq!(grbl.get(110), 625.0);
        let stopped = press(&mut s, &id, &mut grbl, &json!({"event": "stop"}));
        assert_eq!(stopped, ["cancel", "stopped"]);
        assert_eq!(
            (grbl.get(110), grbl.get(111), grbl.get(120), grbl.get(121)),
            (500.0, 500.0, 10.0, 10.0),
            "the earlier values"
        );

        // A second run: Keep before the stall leaves the level on the controller.
        let mut s2 = start();
        level_one(&mut s2.0, &s2.1, &mut s2.2);
        press(
            &mut s2.0,
            &s2.1,
            &mut s2.2,
            &json!({"event": "return", "answer": "yes"}),
        );
        let kept = press(
            &mut s2.0,
            &s2.1,
            &mut s2.2,
            &json!({"event": "answer", "choice": "keep"}),
        );
        assert_eq!(kept, ["kept"]);
        assert_eq!((s2.2.get(110), s2.2.get(120)), (500.0, 20.0));
        let after = press(&mut s2.0, &s2.1, &mut s2.2, &json!({"event": "stop"}));
        assert_eq!(
            after,
            Vec::<String>::new(),
            "nothing is restored after Keep"
        );
        assert_eq!(s2.2.get(120), 20.0);
    }

    #[test]
    fn s4b_c12_a_mirrored_axis_ends_the_direction_check_in_a_proposal_of_the_mask_never_written() {
        let (mut s, id, grbl) = start();
        let out = event(
            &mut s,
            &id,
            &json!({"event": "direction", "axis": "y", "yes": false}),
            OWNER,
        );
        assert_eq!(actions_of(&out), Vec::<Value>::new());
        let v = view(&s, &id);
        assert_eq!(v["directions"]["row"]["key"], "$3");
        assert_eq!(v["directions"]["row"]["value"], "2", "the Y bit is flipped");
        assert_eq!(grbl.get(3), 0.0, "the controller was not written");
    }
}
