//! `specs/3q0n` slice 14 at the session (S14-C1 to C6, C8, C9): the one correction step for
//! steps, power and offsets, its guards, Check again and the lost position. No test sleeps; the
//! clock is a number in the request.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::super::Session;
use super::test_run_tests::mill;

const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;
const POWER_OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const POWER_BUSY: &str = r#"{"owner":true,"state":"Running"}"#;
const POWER_LOST: &str = r#"{"owner":true,"state":"Idle","cause":"Not connected"}"#;
const ID: &str = "mill";

fn laser() -> (Session, String) {
    let mut s = Session::new(98_306);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
    assert!(s.add_machine_head(&id, [4; 16], 2));
    s.set_machine_value(&id, "head.0.power", "40", 3).unwrap();
    (s, id)
}

fn pview(s: &mut Session, id: &str, ctx: &str) -> Value {
    serde_json::from_str(&s.machine_power_view_json(id, ctx)).unwrap()
}

fn pevent(s: &mut Session, id: &str, e: &Value, ctx: &str, now: i64) -> Value {
    serde_json::from_str(&s.machine_power_event(id, &e.to_string(), ctx, now)).unwrap()
}

fn reading(s: &mut Session, id: &str, full: &str, now: i64) {
    for (step, text) in [(0, "4"), (9, full)] {
        pevent(
            s,
            id,
            &json!({"event": "reading", "step": step, "text": text}),
            POWER_OWNER,
            now,
        );
    }
}

fn kind(s: &mut Session, id: &str, ctx: &str) -> String {
    pview(s, id, ctx)["result"]["kind"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn head_watts(s: &Session, id: &str) -> f64 {
    s.manufacturing
        .machine
        .profiles
        .find(id)
        .unwrap()
        .values
        .heads[0]
        .optical_power
        .unwrap()
        .watts()
}

#[test]
fn s14_c02_a_reading_within_the_meters_accuracy_is_within_tolerance_and_has_no_row() {
    let (mut s, id) = laser();
    reading(&mut s, &id, "39.5", 1);
    let v = pview(&mut s, &id, POWER_OWNER);
    assert_eq!(v["result"]["kind"], "within");
    assert!(v["result"]["row"].is_null());
    assert!(v["again"].is_null());
}

#[test]
fn s14_c03_a_power_change_above_five_percent_needs_a_second_reading_that_agrees() {
    let (mut s, id) = laser();
    reading(&mut s, &id, "30", 1);
    let v = pview(&mut s, &id, POWER_OWNER);
    assert_eq!(v["result"]["row"]["press"]["enabled"], false);
    assert_eq!(
        v["result"]["row"]["press"]["cause"],
        "Measure a second time"
    );
    assert!(v["again"].is_object());
    // Use is refused: nothing reaches the head.
    pevent(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 2);
    assert!((head_watts(&s, &id) - 40.0).abs() < 1e-9);
    // A second reading that agrees enables it.
    pevent(
        &mut s,
        &id,
        &json!({"event": "again", "text": "30.2"}),
        POWER_OWNER,
        3,
    );
    let v = pview(&mut s, &id, POWER_OWNER);
    assert_eq!(v["result"]["row"]["press"]["enabled"], true);
    pevent(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 4);
    assert!((head_watts(&s, &id) - 30.0).abs() < 1e-9);
}

#[test]
fn s14_c03_a_second_reading_that_disagrees_discards_the_power_proposal() {
    let (mut s, id) = laser();
    reading(&mut s, &id, "30", 1);
    pevent(
        &mut s,
        &id,
        &json!({"event": "again", "text": "33"}),
        POWER_OWNER,
        2,
    );
    let v = pview(&mut s, &id, POWER_OWNER);
    assert_eq!(v["result"]["kind"], "differ");
    assert!(v["result"]["row"].is_null());
    pevent(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 3);
    assert!((head_watts(&s, &id) - 40.0).abs() < 1e-9);
}

#[test]
fn s14_c04_the_power_proposal_shows_old_new_change_source_and_accuracy_and_ends_with_the_events() {
    let (mut s, id) = laser();
    reading(&mut s, &id, "38.24", 1);
    let row = pview(&mut s, &id, POWER_OWNER)["result"]["row"].clone();
    assert_eq!(row["was"], "40.0 W");
    assert_eq!(row["new"], "38.2 W");
    assert_eq!(row["change"], "\u{2212}4.50 %");
    assert!(
        row["source"]
            .as_str()
            .unwrap()
            .contains("accuracy \u{b1}0.8 W")
    );
    // Back, a state other than Idle, a lost connection each end it; the reading stays typed.
    for (what, ctx) in [("busy", POWER_BUSY), ("lost", POWER_LOST)] {
        let (mut s, id) = laser();
        reading(&mut s, &id, "38.24", 1);
        assert_eq!(kind(&mut s, &id, ctx), "empty", "{what}");
        assert_eq!(
            kind(&mut s, &id, POWER_OWNER),
            "empty",
            "{what}: it does not come back"
        );
        assert_eq!(
            pview(&mut s, &id, POWER_OWNER)["steps"][9]["reading"],
            "38.24"
        );
    }
    let (mut s, id) = laser();
    reading(&mut s, &id, "38.24", 1);
    pevent(&mut s, &id, &json!({"event": "back"}), POWER_OWNER, 2);
    assert_eq!(kind(&mut s, &id, POWER_OWNER), "empty");
    // The head's power changed under the proposal: stale, gone.
    let (mut s, id) = laser();
    reading(&mut s, &id, "38.24", 1);
    s.set_machine_value(&id, "head.0.power", "41", 5).unwrap();
    assert_eq!(kind(&mut s, &id, POWER_OWNER), "empty");
    // Ten minutes on the injected clock.
    let (mut s, id) = laser();
    reading(&mut s, &id, "38.24", 1_000);
    let at = |ms: i64| format!(r#"{{"owner":true,"state":"Idle","now_ms":{ms}}}"#);
    assert_eq!(kind(&mut s, &id, &at(1_000 + 599_000)), "proposal");
    assert_eq!(kind(&mut s, &id, &at(1_000 + 600_000)), "empty");
}

#[test]
fn s14_c05_no_proposal_and_no_write_while_the_machine_is_not_idle() {
    let (mut s, id) = laser();
    reading(&mut s, &id, "38.24", 1);
    pevent(&mut s, &id, &json!({"event": "use_scale"}), POWER_BUSY, 2);
    assert!(
        (head_watts(&s, &id) - 40.0).abs() < 1e-9,
        "nothing is written while a job runs"
    );
}

#[test]
fn s14_c06_check_again_fires_the_full_step_once_and_shows_the_residual() {
    let (mut s, id) = laser();
    // Fire the ten steps' readings in: the sequence is a record of readings only here.
    reading(&mut s, &id, "38.24", 1);
    assert_eq!(pview(&mut s, &id, POWER_OWNER)["check_again"], false);
    pevent(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 2);
    let v = pview(&mut s, &id, POWER_OWNER);
    assert_eq!(
        v["check_again"], true,
        "after the write the press reads Check again"
    );
    assert_eq!(v["result"]["kind"], "empty", "never by itself");
    assert_eq!(
        v["steps"][9]["reading"], "",
        "the repeat starts with an empty reading"
    );
    // A reading near the new power is within tolerance; one far off is a new proposal.
    pevent(
        &mut s,
        &id,
        &json!({"event": "reading", "step": 9, "text": "38.3"}),
        POWER_OWNER,
        3,
    );
    assert_eq!(kind(&mut s, &id, POWER_OWNER), "within");
}

#[test]
fn s14_c09_a_member_has_no_power_step_and_no_calibration() {
    let (mut s, id) = laser();
    assert_eq!(pview(&mut s, &id, MEMBER)["available"], false);
    assert_eq!(
        s.machine_power_event(&id, r#"{"event":"use_scale"}"#, MEMBER, 1),
        r#"{"actions":[]}"#
    );
    let (mut m, mid) = mill();
    assert_eq!(
        m.machine_calibrate_event(&mid, r#"{"event":"mark"}"#, MEMBER, 1),
        "{}"
    );
}

// ----- the probe -----

fn request(state: &str) -> String {
    json!({
        "cycle": {"kind": "edge", "axis": "x", "sign": "plus"}, "tip_diameter": 2.0, "feed": 100.0,
        "plate": 15.0, "head": [0.0, 0.0, -5.0], "work_offset": null, "state": state,
    })
    .to_string()
}

fn written(s: &mut Session, axis: &str, answer: &Value) -> Value {
    let request = json!({"axis": axis, "answer": answer});
    serde_json::from_str(&s.machine_probe_written(ID, &request.to_string())).unwrap()
}

fn pe(s: &mut Session, e: &Value) -> Value {
    serde_json::from_str(&s.machine_probe_event(ID, &e.to_string())).unwrap()
}

/// One finished edge cycle with both contacts at `wall`.
fn cycle(s: &mut Session, wall: f64) {
    s.machine_probe_start(ID, &request("Idle"));
    s.machine_probe_press(ID);
    pe(s, &json!({"kind": "contact", "at": [wall, 0.0, -5.0]}));
    pe(s, &json!({"kind": "moved", "at": [wall - 1.0, 0.0, -5.0]}));
    pe(s, &json!({"kind": "contact", "at": [wall, 0.0, -5.0]}));
    pe(s, &json!({"kind": "moved", "at": [wall - 1.0, 0.0, -5.0]}));
}

fn ask(s: &mut Session, old: f64, state: &str, apply: bool, now: f64) -> Value {
    let a = json!({
        "axis": "x", "key": "G54", "old": old, "head": [11.5, 0.0, -5.0], "apply": apply,
        "state": state, "now_ms": now,
    });
    serde_json::from_str(&s.machine_probe_proposal_json(ID, &a.to_string())).unwrap()
}

#[test]
fn s14_c02_an_offset_within_the_probes_repeatability_is_within_tolerance() {
    let mut s = Session::new(14_001);
    cycle(&mut s, 12.5);
    // the zero is 13.5; an offset of 13.48 differs by 0.02, below the 0.05 repeatability
    let out = ask(&mut s, 13.48, "Idle", true, 0.0);
    assert_eq!(out["result"]["kind"], "within");
    assert!(out["result"]["row"].is_null());
    assert!(out["set_point"].is_null());
}

#[test]
fn s14_c03_a_large_offset_needs_a_second_run_that_agrees_and_a_disagreeing_one_is_a_lost_position()
{
    let mut s = Session::new(14_002);
    cycle(&mut s, 12.5);
    let first = ask(&mut s, -257.4, "Idle", true, 0.0);
    assert_eq!(
        first["result"]["row"]["press"]["cause"],
        "Probe a second time"
    );
    assert!(
        first["set_point"].is_null(),
        "no write before the second run"
    );
    cycle(&mut s, 12.52);
    let second = ask(&mut s, -257.4, "Idle", true, 1.0);
    assert!(second["set_point"].is_object(), "{second}");
    // S14-C8, repo half: a second run that differs by more than the repeatability proposes no value.
    let mut t = Session::new(14_003);
    cycle(&mut t, 12.5);
    cycle(&mut t, 13.5);
    let lost = ask(&mut t, -257.4, "Idle", true, 0.0);
    assert_eq!(lost["result"]["kind"], "lost");
    assert!(lost["set_point"].is_null() && lost["proposal"].is_null());
    let view: Value = serde_json::from_str(&t.machine_probe_view_json(ID)).unwrap();
    assert!(view["offer"].is_null());
    assert!((view["lost"].as_f64().unwrap() - 1.0).abs() < 1e-9);
}

#[test]
fn s14_c04_one_press_per_axis_and_a_stale_or_old_proposal_is_gone() {
    let mut s = Session::new(14_004);
    cycle(&mut s, 12.5);
    cycle(&mut s, 12.5);
    let row = ask(&mut s, -257.4, "Idle", false, 0.0)["result"]["row"].clone();
    assert_eq!(row["was"], "-257.400 mm");
    assert_eq!(row["new"], "13.500 mm");
    assert_eq!(row["change"], "+270.900 mm");
    assert!(
        row["source"]
            .as_str()
            .unwrap()
            .contains("repeatability \u{b1}0.050 mm")
    );
    let applied = ask(&mut s, -257.4, "Idle", true, 0.0);
    assert!(applied["set_point"].is_object());
    // The write is out: the row waits, busy, and nothing is applied twice.
    let waiting = ask(&mut s, -257.4, "Idle", true, 0.5);
    assert!(waiting["set_point"].is_null());
    assert_eq!(waiting["result"]["row"]["press"]["busy"], true);
    // The connector confirms the write: the row is spent; Check again shows.
    let done = written(
        &mut s,
        "x",
        &json!({"kind": "written", "outcome": {"result": "written"}}),
    );
    assert_eq!(done["applied"], true);
    let after = ask(&mut s, 13.5, "Idle", false, 1.0);
    assert_eq!(after["result"]["kind"], "empty");
    let view: Value = serde_json::from_str(&s.machine_probe_view_json(ID)).unwrap();
    assert_eq!(view["check_again"], true);
    // A changed offset under a proposal makes it stale.
    let mut t = Session::new(14_005);
    cycle(&mut t, 12.5);
    cycle(&mut t, 12.5);
    assert_eq!(
        ask(&mut t, -257.4, "Idle", false, 0.0)["result"]["kind"],
        "proposal"
    );
    assert_eq!(
        ask(&mut t, -100.0, "Idle", false, 1.0)["result"]["kind"],
        "empty"
    );
}

#[test]
fn s14_c05_no_probe_starts_and_no_proposal_exists_while_the_machine_is_not_idle() {
    let mut s = Session::new(14_006);
    for state in ["Running", "Paused", "Alarm", "Jogging"] {
        let out: Value = serde_json::from_str(&s.machine_probe_start(ID, &request(state))).unwrap();
        assert_eq!(out["started"], false, "{state}");
        assert_eq!(
            serde_json::from_str::<Value>(&s.machine_probe_press(ID)).unwrap(),
            json!({}),
            "{state}: no leg"
        );
    }
    let started: Value =
        serde_json::from_str(&s.machine_probe_start(ID, &request("Running"))).unwrap();
    assert_eq!(started["refusal"], "A job is running");
    cycle(&mut s, 12.5);
    cycle(&mut s, 12.5);
    let busy = ask(&mut s, -257.4, "Running", true, 0.0);
    assert_eq!(busy["result"]["kind"], "empty");
    assert!(busy["set_point"].is_null());
}

#[test]
fn s14_c06_check_again_runs_the_cycle_on_the_press_and_shows_the_residual() {
    let mut s = Session::new(14_007);
    cycle(&mut s, 12.5);
    cycle(&mut s, 12.5);
    assert!(ask(&mut s, -257.4, "Idle", true, 0.0)["set_point"].is_object());
    // The press runs the same cycle once; with the offset now at the contact the result is within.
    cycle(&mut s, 12.5);
    let again = ask(&mut s, 13.5, "Idle", false, 1.0);
    assert_eq!(again["result"]["kind"], "within");
}

#[test]
fn s14_c04_a_refused_or_lost_write_keeps_the_row_with_its_cause_and_it_can_be_pressed_again() {
    let answers = [
        (
            json!({"kind": "written", "outcome": {"result": "locked"}}),
            "Work zero X locked, not written.",
        ),
        (
            json!({"kind": "written", "outcome": {"result": "refused", "text": "out of range"}}),
            "Work zero X: out of range.",
        ),
        (
            json!({"kind": "written", "outcome": {"result": "changed"}}),
            "Work zero X changed on the controller, not written. Read again.",
        ),
        (
            json!({"kind": "failed", "message": "Connection lost"}),
            "Connection lost",
        ),
        (json!({"kind": "failed"}), "Work zero X was not written."),
    ];
    for (answer, words) in answers {
        let mut s = Session::new(14_020);
        cycle(&mut s, 12.5);
        cycle(&mut s, 12.5);
        assert!(ask(&mut s, -257.4, "Idle", true, 1.0)["set_point"].is_object());
        let out = written(&mut s, "x", &answer);
        assert_eq!(out["applied"], false, "{answer}");
        assert_eq!(out["failure"], words);
        // The offset is unchanged: the same row is there and the press works again.
        let again = ask(&mut s, -257.4, "Idle", true, 2.0);
        assert_eq!(again["result"]["kind"], "proposal", "{answer}");
        assert!(again["set_point"].is_object(), "{answer}");
    }
    // An answer for an axis nothing was written for changes nothing.
    let mut s = Session::new(14_021);
    cycle(&mut s, 12.5);
    cycle(&mut s, 12.5);
    let out = written(
        &mut s,
        "x",
        &json!({"kind": "written", "outcome": {"result": "written"}}),
    );
    assert_eq!(out["applied"], false);
}

#[test]
fn s14_c05_ready_and_done_are_idle_for_a_proposal_and_a_start_as_for_the_connectors_writes() {
    // The rule is the connector's own for settings writes (ADR fv64: Idle, Ready, Done): a job
    // that is loaded or finished is not running. Starting, Run, Hold, Jog, Home, Alarm are not.
    for (state, ok) in [
        ("Idle", true),
        ("Ready", true),
        ("Done", true),
        ("Starting", false),
        ("Running", false),
        ("Hold", false),
        ("Jogging", false),
        ("Homing", false),
        ("Alarm", false),
    ] {
        let mut s = Session::new(14_022);
        let out: Value = serde_json::from_str(&s.machine_probe_start(ID, &request(state))).unwrap();
        assert_eq!(out["started"] != false, ok, "{state}: {out}");
    }
}
