#![allow(
    clippy::assert_is_empty,
    clippy::bool_assert_comparison,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::needless_pass_by_value,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 4b at the session (S4b-C4 to C10): the rules that live
//! only in `curvyo-editor-wasm` (the mapping from the run's actions to the Write rows of the
//! settings table, the locks, the axis groups, the restore). The session is driven only through its
//! public methods; "the controller" is a table that takes the rows of every write action the
//! session asks for. Written from the specification and ADR k08s (playbook: tester).

use std::collections::BTreeMap;

use curvyo_connector_core::{
    SettingKey, SettingResult, SettingText, SettingsTable, WriteOutcome, read_text,
};
use curvyo_editor_wasm::Session;
use serde_json::{Value, json};

const FIXTURE: &str = include_str!("../../tests/fixtures/machine_settings_grbl.txt");
const OWNER: &str = r#"{"owner":true,"state":"Idle","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const BUSY: &str = r#"{"owner":true,"state":"Running","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const HOLD: &str =
    r#"{"owner":true,"state":"Idle","hold":true,"homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const ALARM: &str = r#"{"owner":true,"state":"Alarm","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const LOST: &str = r#"{"owner":true,"cause":"Connection lost","state":null}"#;

/// The controller's table: motion values inside a light mill's caps.
fn gentle() -> String {
    FIXTURE
        .replace("$110=20040.000", "$110=1500.000")
        .replace("$111=20040.000", "$111=1500.000")
        .replace("$120=2000.000", "$120=60.000")
        .replace("$121=1800.000", "$121=60.000")
        .replace("$122=200.000", "$122=30.000")
}

fn answer(table: &SettingsTable, locks: &[&str]) -> String {
    let settings = curvyo_connector_core::ControllerSettings::from_table(table);
    let locks: Vec<Value> = locks.iter().map(|k| json!({"key": k})).collect();
    json!({"settings": settings, "table": table, "locks": locks}).to_string()
}

/// The session and the controller model behind it.
struct Rig {
    s: Session,
    id: String,
    controller: SettingsTable,
    /// Every write action the session asked for, as key and value rows.
    writes: Vec<Vec<(String, String)>>,
}

fn rig_with(locks: &[&str]) -> Rig {
    let mut s = Session::new(98_501);
    let id = s
        .duplicate_machine("generic-grbl-router", [6; 16], 1)
        .unwrap();
    let table = read_text(&gentle()).table;
    assert!(s.machine_settings_take_read(&id, &answer(&table, locks), 2));
    Rig {
        s,
        id,
        controller: table,
        writes: Vec::new(),
    }
}

fn rig() -> Rig {
    rig_with(&[])
}

impl Rig {
    fn event(&mut self, e: Value) -> Vec<Value> {
        self.event_in(e, OWNER)
    }

    fn event_in(&mut self, e: Value, ctx: &str) -> Vec<Value> {
        let out = self
            .s
            .machine_test_run_event(&self.id, &e.to_string(), ctx, 10);
        let v: Value = serde_json::from_str(&out).unwrap();
        v["actions"].as_array().cloned().unwrap_or_default()
    }

    fn sync(&mut self, ctx: &str) -> Vec<Value> {
        let v: Value = serde_json::from_str(&self.s.machine_test_run_sync(&self.id, ctx)).unwrap();
        v["actions"].as_array().cloned().unwrap_or_default()
    }

    fn confirm_all(&mut self) {
        for line in ["clear", "spindle_off", "hand_on_stop", "marked"] {
            self.event(json!({"event": "confirm", "line": line, "on": true}));
        }
    }

    fn run(&mut self) -> Vec<Value> {
        self.confirm_all();
        self.event(json!({"event": "run"}))
    }

    /// The controller takes the write action's rows (the locked ones skipped) and answers.
    fn answer_write(&mut self, action: &Value, locked: &[&str]) -> Vec<Value> {
        assert_eq!(action["do"], "write", "{action}");
        let rows = rows_of(action);
        self.writes.push(rows.clone());
        let mut results = Vec::new();
        for (key, value) in rows {
            let k: SettingKey = key.parse().unwrap();
            if locked.contains(&key.as_str()) {
                results.push(SettingResult {
                    key: k,
                    outcome: WriteOutcome::Locked,
                });
                continue;
            }
            self.controller
                .insert(k.clone(), SettingText::new(&value).unwrap());
            results.push(SettingResult {
                key: k,
                outcome: WriteOutcome::Written,
            });
        }
        let a = json!({"kind": "written", "results": results, "table": self.controller});
        self.event(json!({"event": "written", "answer": a}))
    }

    fn value(&self, key: &str) -> f64 {
        let k: SettingKey = key.parse().unwrap();
        self.controller.get(&k).unwrap().number().unwrap()
    }

    fn view(&self) -> Value {
        serde_json::from_str(&self.s.machine_test_run_view_json(&self.id, OWNER)).unwrap()
    }
}

fn rows_of(action: &Value) -> Vec<(String, String)> {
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

fn num(text: &str) -> f64 {
    text.parse().unwrap()
}

/// Runs up to level `n` (answered Yes at every level below `n`, the path of level `n` ended and
/// its Return check answered Yes).
fn to_level(rig: &mut Rig, n: usize) {
    let go = rig.run();
    let next = rig.answer_write(&go[0], &[]);
    assert_eq!(next, [json!({"do": "move"})]);
    for level in 1..=n {
        rig.event(json!({"event": "path_ended"}));
        rig.event(json!({"event": "return", "answer": "yes"}));
        if level < n {
            let a = rig.event(json!({"event": "answer", "choice": "faster"}));
            assert_eq!(a.len(), 1, "level {level}: {a:?}");
            let m = rig.answer_write(&a[0], &[]);
            assert_eq!(m, [json!({"do": "move"})]);
        }
    }
}

fn pattern_values(rig: &Rig) -> BTreeMap<String, f64> {
    ["$110", "$111", "$120", "$121"]
        .iter()
        .map(|k| ((*k).to_owned(), rig.value(k)))
        .collect()
}

fn original() -> BTreeMap<String, f64> {
    let t = read_text(&gentle()).table;
    ["$110", "$111", "$120", "$121"]
        .iter()
        .map(|k| {
            let key: SettingKey = k.parse().unwrap();
            ((*k).to_owned(), t.get(&key).unwrap().number().unwrap())
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------

/// (a) The whole ladder through the session: each Faster writes the next level, +25 % rounded down,
/// capped, never above; at the top "highest" and no write; Slower then writes the level below.
#[test]
fn s4b_c01_c07_the_ladder_through_the_write_rows() {
    let mut rig = rig();
    let go = rig.run();
    let mut seq: Vec<BTreeMap<String, f64>> = Vec::new();
    rig.answer_write(&go[0], &[]);
    seq.push(pattern_values(&rig));
    for _ in 0..40 {
        rig.event(json!({"event": "path_ended"}));
        rig.event(json!({"event": "return", "answer": "yes"}));
        let a = rig.event(json!({"event": "answer", "choice": "faster"}));
        if a.is_empty() {
            break;
        }
        assert_eq!(a.len(), 1);
        rig.answer_write(&a[0], &[]);
        seq.push(pattern_values(&rig));
    }
    assert!(seq.len() > 3 && seq.len() < 20, "{}", seq.len());
    // Mill XY light: rate 500 .. 2000, acceleration 20 .. 80.
    assert_eq!(seq[0]["$110"], 500.0);
    assert_eq!(seq[0]["$120"], 20.0);
    for w in seq.windows(2) {
        for k in ["$110", "$111", "$120", "$121"] {
            let (a, b) = (w[0][k], w[1][k]);
            let cap = if k.starts_with("$11") { 2000.0 } else { 80.0 };
            assert_eq!(b, (a * 1.25).floor().min(cap), "{k}: {a} -> {b}");
            assert!(b <= cap);
        }
    }
    let top = seq.last().unwrap();
    assert_eq!(top["$110"], 2000.0);
    assert_eq!(top["$120"], 80.0);
    assert_eq!(rig.writes.len(), seq.len());
    // Faster at the top is refused with no write.
    assert_eq!(rig.view()["faster"]["enabled"], false);
    let more = rig.event(json!({"event": "answer", "choice": "faster"}));
    assert!(more.is_empty());
    // Slower: the level below, one write, ends there.
    let back = rig.event(json!({"event": "answer", "choice": "slower"}));
    assert_eq!(back.len(), 1);
    let rows = rows_of(&back[0]);
    let below = &seq[seq.len() - 2];
    for (k, v) in &rows {
        assert_eq!(num(v), below[k], "{k}");
    }
    let end = rig.answer_write(&back[0], &[]);
    assert_eq!(end, [json!({"do": "end", "ending": "slower"})]);
    assert_eq!(&pattern_values(&rig), below);
}

/// (d) Stop at level 3: cancel then one write; the controller then holds all the earlier values.
#[test]
fn s4b_c09_stop_at_level_three_restores_every_earlier_value_on_the_controller() {
    let mut rig = rig();
    to_level(&mut rig, 3);
    assert_ne!(pattern_values(&rig), original());
    let a = rig.event(json!({"event": "answer", "choice": "faster"}));
    rig.answer_write(&a[0], &[]);
    // The pattern of level 4 runs: Stop.
    let stop = rig.event(json!({"event": "stop"}));
    assert_eq!(stop[0], json!({"do": "cancel"}));
    assert_eq!(stop.len(), 2, "{stop:?}");
    let end = rig.answer_write(&stop[1], &[]);
    assert_eq!(end, [json!({"do": "end", "ending": "stopped"})]);
    assert_eq!(pattern_values(&rig), original());
    // Every other row of the controller is untouched.
    let before = read_text(&gentle()).table;
    assert_eq!(rig.controller, before);
}

/// (d) Keep at level 3 leaves the level's values; a later Stop, focus loss or Hold writes nothing.
#[test]
fn s4b_c07_keep_leaves_level_values_on_the_controller_and_nothing_restores() {
    let mut rig = rig();
    to_level(&mut rig, 3);
    let held = pattern_values(&rig);
    let kept = rig.event(json!({"event": "answer", "choice": "keep"}));
    assert_eq!(kept, [json!({"do": "end", "ending": "kept"})]);
    for e in [
        json!({"event": "stop"}),
        json!({"event": "focus_lost"}),
        json!({"event": "restore"}),
    ] {
        assert!(rig.event(e).iter().all(|a| a["do"] != "write"));
    }
    assert!(rig.sync(HOLD).iter().all(|a| a["do"] != "write"));
    assert_eq!(pattern_values(&rig), held);
}

/// The Return check "No" at level 3 acts as Slower: level 2 is written, and a later Stop restores
/// nothing (the run ended).
#[test]
fn s4b_c08_a_no_at_level_three_writes_level_two_and_ends() {
    let mut rig = rig();
    to_level(&mut rig, 2);
    let a = rig.event(json!({"event": "answer", "choice": "faster"}));
    let level2 = pattern_values(&rig);
    rig.answer_write(&a[0], &[]);
    rig.event(json!({"event": "path_ended"}));
    let back = rig.event(json!({"event": "return", "answer": "no"}));
    assert_eq!(back.len(), 1, "{back:?}");
    let end = rig.answer_write(&back[0], &[]);
    assert_eq!(end, [json!({"do": "end", "ending": "lost_step"})]);
    assert_eq!(pattern_values(&rig), level2);
    assert!(rig.event(json!({"event": "stop"})).is_empty());
}

/// "Not sure" never offers Faster: view and event.
#[test]
fn s4b_c08_not_sure_offers_no_faster() {
    let mut rig = rig();
    let go = rig.run();
    rig.answer_write(&go[0], &[]);
    rig.event(json!({"event": "path_ended"}));
    rig.event(json!({"event": "return", "answer": "not_sure"}));
    assert_eq!(rig.view()["faster"]["enabled"], false);
    assert!(
        rig.event(json!({"event": "answer", "choice": "faster"}))
            .is_empty()
    );
}

/// (e) A lost connection after a level was written and answered: nothing is restored by itself,
/// the controller keeps the level, Restore after the reconnect writes exactly the earlier values.
#[test]
fn s4b_c10_lost_after_an_answered_level_then_restore_writes_the_earlier_values() {
    let mut rig = rig();
    to_level(&mut rig, 2);
    let lost = rig.sync(LOST);
    assert_eq!(lost, [json!({"do": "end", "ending": "lost"})]);
    // The reconnect (the state returns): still nothing written by itself.
    let back = rig.sync(OWNER);
    assert!(back.iter().all(|a| a["do"] != "write"), "{back:?}");
    assert_ne!(pattern_values(&rig), original());
    let restore = rig.event(json!({"event": "restore"}));
    assert_eq!(restore.len(), 1, "Restore offered: {restore:?}");
    let end = rig.answer_write(&restore[0], &[]);
    assert_eq!(end, [json!({"do": "end", "ending": "restored"})]);
    assert_eq!(pattern_values(&rig), original());
}

/// (e) The level's write went through but its answer was lost with the connection (the app
/// never learned the new values): after the reconnect Restore must still write the earlier values
/// (the controller holds the level), not report "restored" without a byte.
#[test]
fn s4b_c10_lost_while_the_level_write_was_in_flight_still_restores_with_a_write() {
    let mut rig = rig();
    let go = rig.run();
    assert_eq!(go[0]["do"], "write");
    // The write went through on the controller (the model takes it), but the answer never came.
    for (key, value) in rows_of(&go[0]) {
        rig.controller.insert(
            key.parse::<SettingKey>().unwrap(),
            SettingText::new(&value).unwrap(),
        );
    }
    let lost = rig.sync(LOST);
    assert_eq!(lost, [json!({"do": "end", "ending": "lost"})]);
    let _ = rig.sync(OWNER);
    let restore = rig.event(json!({"event": "restore"}));
    let writes: Vec<&Value> = restore.iter().filter(|a| a["do"] == "write").collect();
    assert_eq!(
        writes.len(),
        1,
        "Restore asked for no write although the controller holds level 1: {restore:?}"
    );
    rig.answer_write(writes[0], &[]);
    assert_eq!(pattern_values(&rig), original());
}

/// (b) A locked row: a level with a locked row sends nothing at all, says so, and the run does not
/// step; a restore over a lock set after the level skips that row, ends `restore_failed`, and
/// Restore stays offered.
#[test]
fn s4b_c06_c10_locks_at_the_level_and_at_the_restore() {
    // Level 1 with $111 locked.
    let mut rig = rig_with(&["$111"]);
    let go = rig.run();
    assert_eq!(go, [json!({"do": "end", "ending": "locked"})]);
    assert!(rig.writes.is_empty());
    assert_eq!(pattern_values(&rig), original());
    // $121 locked only after the level: the restore skips it.
    let mut rig = rig_with(&[]);
    to_level(&mut rig, 2);
    let locked = answer(&rig.controller, &["$121"]);
    assert!(rig.s.machine_settings_take_read(&rig.id, &locked, 20));
    let stop = rig.event(json!({"event": "stop"}));
    let write = stop.iter().find(|a| a["do"] == "write").unwrap();
    let keys: Vec<String> = rows_of(write).into_iter().map(|r| r.0).collect();
    assert!(!keys.contains(&"$121".to_owned()), "{keys:?}");
    assert!(keys.contains(&"$110".to_owned()), "{keys:?}");
    let end = rig.answer_write(write, &["$121"]);
    assert_eq!(end, [json!({"do": "end", "ending": "restore_failed"})]);
    assert_ne!(
        rig.value("$121"),
        original()["$121"],
        "the locked row stays"
    );
    assert_eq!(rig.value("$110"), original()["$110"]);
    // Restore is still offered (a second press writes the rest again or says why).
    let again = rig.event(json!({"event": "restore"}));
    assert!(
        again.iter().any(|a| a["do"] == "write" || a["do"] == "end"),
        "{again:?}"
    );
}

/// (f) The axis groups of a mill: Z runs and restores only `$112` and `$122`, X Y only its four.
#[test]
fn s4b_c03_c09_the_mill_axis_groups_are_written_and_restored_separately() {
    for (z, keys) in [
        (true, vec!["$112", "$122"]),
        (false, vec!["$110", "$111", "$120", "$121"]),
    ] {
        let mut rig = rig();
        rig.event(json!({"event": "axes", "z": z}));
        let go = rig.run();
        assert_eq!(go[0]["do"], "write", "z={z}: {go:?}");
        let k: Vec<String> = rows_of(&go[0]).into_iter().map(|r| r.0).collect();
        assert_eq!(k, keys, "z={z}");
        rig.answer_write(&go[0], &[]);
        let stop = rig.event(json!({"event": "stop"}));
        let write = stop.iter().find(|a| a["do"] == "write").unwrap();
        let k: Vec<String> = rows_of(write).into_iter().map(|r| r.0).collect();
        assert_eq!(k, keys, "restore of z={z}");
        rig.answer_write(write, &[]);
        assert_eq!(rig.controller, read_text(&gentle()).table);
        // A group cannot be switched while a level is held.
    }
}

/// (c) A Hold report and an Alarm report during the pattern: cancel, then the restore write.
#[test]
fn s4b_c09_hold_and_alarm_cancel_and_restore() {
    for ctx in [HOLD, ALARM] {
        let mut rig = rig();
        to_level(&mut rig, 2);
        rig.event(json!({"event": "answer", "choice": "faster"}))
            .into_iter()
            .for_each(|a| {
                rig.answer_write(&a, &[]);
            });
        let a = rig.sync(ctx);
        assert_eq!(a[0], json!({"do": "cancel"}), "{ctx}: {a:?}");
        let write = a.iter().find(|x| x["do"] == "write").unwrap();
        rig.answer_write(write, &[]);
        assert_eq!(pattern_values(&rig), original(), "{ctx}");
    }
}

/// (c) A busy machine (a job runs) refuses the run; a member has no run: nothing is written.
#[test]
fn s4b_c04_c05_a_job_or_a_member_blocks_the_run() {
    let mut rig = rig();
    rig.confirm_all();
    // The app tells the run of every change of state (`machine_test_run_sync`) before a press.
    rig.sync(BUSY);
    assert!(rig.event_in(json!({"event": "run"}), BUSY).is_empty());
    rig.sync(OWNER);
    assert!(rig.event_in(json!({"event": "run"}), MEMBER).is_empty());
    for e in [
        json!({"event": "restore"}),
        json!({"event": "stop"}),
        json!({"event": "answer", "choice": "faster"}),
        json!({"event": "axes", "z": true}),
        json!({"event": "direction", "axis": "x", "yes": false}),
    ] {
        assert!(rig.event_in(e, MEMBER).is_empty());
    }
    assert!(rig.writes.is_empty());
    assert_eq!(rig.controller, read_text(&gentle()).table);
}

/// (C11) A "No" in the direction check only proposes `$3` as a changed row; nothing is written.
#[test]
fn s4b_c11_a_no_in_the_direction_check_writes_nothing() {
    let mut rig = rig();
    rig.event(json!({"event": "direction", "axis": "x", "yes": false}));
    rig.event(json!({"event": "direction", "axis": "y", "yes": false}));
    assert!(rig.writes.is_empty());
    assert_eq!(rig.controller, read_text(&gentle()).table);
    let req: Value = serde_json::from_str(&rig.s.machine_settings_write_request(&rig.id)).unwrap();
    let keys: Vec<&str> = req["rows"]
        .as_array()
        .map(|r| r.iter().map(|x| x["key"].as_str().unwrap()).collect())
        .unwrap_or_default();
    assert_eq!(keys, ["$3"], "only the direction mask row is proposed");
}
