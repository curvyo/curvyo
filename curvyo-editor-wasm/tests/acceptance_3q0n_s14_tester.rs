//! Acceptance tests of `specs/3q0n` slice 14 (measure and correct) at the session of
//! `curvyo-editor-wasm`: the Calibrate, Power and Probe corrections, their guards, discards and
//! second-measurement rules, driven only through the public JSON surface. The clock is a number
//! in the request; nothing sleeps.
#![cfg(not(target_arch = "wasm32"))]
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::doc_markdown,
    clippy::type_complexity
)]

use curvyo_editor_wasm::Session;
use serde_json::{Value, json};

const ORTUR: &str = include_str!("../../tests/fixtures/machine_settings_grbl.txt");
const OWNER: &str = r#"{"owner":true,"state":"Idle","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle","homed":true,"at":[-100.0,-100.0,-30.0]}"#;
const LOST: &str = r#"{"owner":true,"cause":"Connection lost","state":null}"#;

fn parse(t: &str) -> Value {
    serde_json::from_str(t).unwrap()
}

fn gentle() -> String {
    ORTUR
        .replace("$110=20040.000", "$110=1500.000")
        .replace("$111=20040.000", "$111=1500.000")
        .replace("$120=2000.000", "$120=60.000")
        .replace("$121=1800.000", "$121=60.000")
        .replace("$122=200.000", "$122=30.000")
}

fn answer(text: &str) -> String {
    let table = curvyo_connector_core::read_text(text).table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    json!({"settings": settings, "table": table, "locks": []}).to_string()
}

fn mill() -> (Session, String) {
    let mut s = Session::new(98_314);
    let id = s
        .duplicate_machine("generic-grbl-router", [5; 16], 1)
        .unwrap();
    assert!(s.machine_settings_take_read(&id, &answer(&gentle()), 2));
    (s, id)
}

fn ctx(state: &str) -> String {
    format!(r#"{{"owner":true,"state":"{state}","homed":true,"at":[-100.0,-100.0,-30.0]}}"#)
}

fn cev(s: &mut Session, id: &str, e: &Value, c: &str, now: i64) -> Value {
    parse(&s.machine_calibrate_event(id, &e.to_string(), c, now))
}

fn cview(s: &Session, id: &str, c: &str) -> Value {
    parse(&s.machine_calibrate_view_json(id, c))
}

fn kind(s: &Session, id: &str, c: &str) -> String {
    cview(s, id, c)["result"]["kind"]
        .as_str()
        .unwrap_or("none")
        .to_owned()
}

fn actions(v: &Value) -> Vec<Value> {
    v["actions"].as_array().cloned().unwrap_or_default()
}

fn measured(s: &mut Session, id: &str, text: &str, now: i64) {
    cev(
        s,
        id,
        &json!({"event": "measured", "text": text}),
        OWNER,
        now,
    );
}

fn again(s: &mut Session, id: &str, text: &str, now: i64) {
    cev(s, id, &json!({"event": "again", "text": text}), OWNER, now);
}

fn write(s: &mut Session, id: &str, c: &str, now: i64) -> Vec<Value> {
    actions(&cev(s, id, &json!({"event": "write"}), c, now))
}

// ======================= Calibrate (steps) =======================

#[test]
fn s14_c3_calibrate_write_is_impossible_without_an_agreeing_second_measurement() {
    let (mut s, id) = mill();
    measured(&mut s, &id, "90", 1);
    assert!(write(&mut s, &id, OWNER, 2).is_empty(), "no second yet");
    // A second that disagrees (1 mm apart) discards the proposal.
    again(&mut s, &id, "91", 3);
    assert_ne!(
        kind(&s, &id, OWNER),
        "proposal",
        "disagreement keeps a proposal"
    );
    assert!(
        write(&mut s, &id, OWNER, 4).is_empty(),
        "write after a disagreement"
    );
    // A third measurement starts fresh: it needs its own second, and writes its own value.
    measured(&mut s, &id, "91", 5);
    assert_eq!(kind(&s, &id, OWNER), "proposal");
    assert!(
        write(&mut s, &id, OWNER, 6).is_empty(),
        "the third is not yet confirmed"
    );
    again(&mut s, &id, "91.04", 7);
    let a = write(&mut s, &id, OWNER, 8);
    assert_eq!(a.len(), 1);
    let rows = a[0]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["key"], "$100");
    // 80 * 100 / 91 = 87.912: the third measurement's own value, no average, not the first's.
    assert_eq!(rows[0]["value"], "87.912");
    assert_eq!(
        a[0]["reason"],
        json!({"calibration_measured": {"measured_um": 91_000}})
    );
}

#[test]
fn s14_c3_a_new_measured_value_resets_a_confirmed_second_entry() {
    let (mut s, id) = mill();
    measured(&mut s, &id, "90", 1);
    again(&mut s, &id, "90.02", 2);
    assert_eq!(write(&mut s, &id, OWNER, 3).len(), 1, "confirmed");
    // The same proposal, but the maker now types another measurement: must be confirmed again.
    let (mut s, id) = mill();
    measured(&mut s, &id, "90", 1);
    again(&mut s, &id, "90.02", 2);
    measured(&mut s, &id, "89", 3);
    assert!(
        write(&mut s, &id, OWNER, 4).is_empty(),
        "a changed first measurement kept the old confirmation"
    );
}

#[test]
fn s14_c3_calibrate_the_five_percent_boundary() {
    // $100 = 80: measured 95.238095 -> new 84.0 exactly 5 %: no second needed; 95.2 -> 5.04 %.
    let (mut s, id) = mill();
    measured(&mut s, &id, "95.238095", 1);
    assert_eq!(
        write(&mut s, &id, OWNER, 2).len(),
        1,
        "exactly 5 % needs no second"
    );
    let (mut s, id) = mill();
    measured(&mut s, &id, "95.2", 1);
    assert!(
        write(&mut s, &id, OWNER, 2).is_empty(),
        "above 5 % needs a second"
    );
    let (mut s, id) = mill();
    measured(&mut s, &id, "95.3", 1);
    assert_eq!(write(&mut s, &id, OWNER, 2).len(), 1, "below 5 %");
}

#[test]
fn s14_c2_calibrate_tolerance_boundary_and_hostile_text() {
    let (mut s, id) = mill();
    measured(&mut s, &id, "100.04", 1);
    assert_eq!(kind(&s, &id, OWNER), "within");
    assert!(
        write(&mut s, &id, OWNER, 2).is_empty(),
        "nothing writable within tolerance"
    );
    assert_eq!(s.machine_settings_changed(&id), 0, "no row");
    measured(&mut s, &id, "100.06", 3);
    assert_eq!(kind(&s, &id, OWNER), "proposal");
    // Exactly the accuracy (0.05 mm typed): "smaller than the accuracy" is within, "exactly" is not.
    let mut exact = Vec::new();
    for text in ["100.05", "99.95"] {
        measured(&mut s, &id, text, 4);
        exact.push((text, kind(&s, &id, OWNER)));
    }
    assert!(
        exact.iter().all(|(_, k)| k == "proposal"),
        "a correction of exactly the typed accuracy is not smaller than it: {exact:?}"
    );
    for bad in [
        "NaN", "inf", "-inf", "1e999", "-0", "0", "-1", "abc", "", " ", "0x10", "1,5,5",
    ] {
        measured(&mut s, &id, bad, 5);
        let k = kind(&s, &id, OWNER);
        assert!(k == "empty" || k == "within", "{bad:?} -> {k}");
        assert!(
            write(&mut s, &id, OWNER, 6).is_empty(),
            "{bad:?} is writable"
        );
    }
}

#[test]
fn s14_c4_c5_calibrate_every_discard_leaves_nothing_writable() {
    let ends: [(&str, Box<dyn Fn(&mut Session, &str)>); 6] = [
        (
            "back",
            Box::new(|s, id| {
                cev(s, id, &json!({"event": "back"}), OWNER, 2);
            }),
        ),
        (
            "stop",
            Box::new(|s, id| {
                cev(s, id, &json!({"event": "stop"}), OWNER, 2);
            }),
        ),
        (
            "lost",
            Box::new(|s, id| {
                s.machine_calibrate_sync(id, LOST, 2);
            }),
        ),
        (
            "running",
            Box::new(|s, id| {
                s.machine_calibrate_sync(id, &ctx("Running"), 2);
            }),
        ),
        (
            "hold",
            Box::new(|s, id| {
                s.machine_calibrate_sync(id, &ctx("Hold"), 2);
            }),
        ),
        (
            "changed old value",
            Box::new(|s, id| {
                let t = gentle().replace("$100=80.000", "$100=85.000");
                assert!(s.machine_settings_take_read(id, &answer(&t), 2));
                s.machine_calibrate_sync(id, OWNER, 3);
            }),
        ),
    ];
    for (what, end) in &ends {
        let (mut s, id) = mill();
        measured(&mut s, &id, "98.6", 1);
        end(&mut s, &id);
        assert_ne!(kind(&s, &id, OWNER), "proposal", "{what}");
        assert!(
            write(&mut s, &id, OWNER, 4).is_empty(),
            "{what}: a discarded proposal wrote"
        );
        // It does not come back when everything is fine again.
        s.machine_calibrate_sync(&id, OWNER, 5);
        assert!(write(&mut s, &id, OWNER, 6).is_empty(), "{what}: came back");
    }
}

#[test]
fn s14_c4_calibrate_ten_minutes_on_the_injected_clock() {
    for (at, kept) in [(599_999_i64, true), (600_000, false), (600_001, false)] {
        let (mut s, id) = mill();
        measured(&mut s, &id, "98.6", 1_000);
        let n = write(&mut s, &id, OWNER, 1_000 + at).len();
        assert_eq!(n == 1, kept, "write at +{at} ms: {n} actions");
    }
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1_000);
    s.machine_calibrate_sync(&id, OWNER, 1_000 + 599_999);
    assert_eq!(kind(&s, &id, OWNER), "proposal", "9:59.999");
    s.machine_calibrate_sync(&id, OWNER, 1_000 + 600_000);
    assert_eq!(kind(&s, &id, OWNER), "empty", "10:00");
}

#[test]
fn s14_c5_calibrate_no_proposal_and_no_write_outside_idle() {
    for state in [
        "Running",
        "Paused",
        "Receiving",
        "Starting",
        "Hold",
        "Alarm",
        "Door",
        "Homing",
        "Jogging",
        "Pulsing",
        "Stopping",
        "Error",
    ] {
        let (mut s, id) = mill();
        let c = ctx(state);
        cev(
            &mut s,
            &id,
            &json!({"event": "measured", "text": "98.6"}),
            &c,
            1,
        );
        assert_ne!(kind(&s, &id, &c), "proposal", "{state}");
        assert!(write(&mut s, &id, &c, 2).is_empty(), "{state}");
        // And the proposal made while idle is gone once the machine was busy for one event.
        let (mut s, id) = mill();
        measured(&mut s, &id, "98.6", 1);
        s.machine_calibrate_sync(&id, &c, 2);
        assert!(
            write(&mut s, &id, OWNER, 3).is_empty(),
            "{state}: a busy moment keeps it"
        );
    }
    // A context without a state at all.
    let (mut s, id) = mill();
    let c = r#"{"owner":true,"homed":true}"#;
    cev(
        &mut s,
        &id,
        &json!({"event": "measured", "text": "98.6"}),
        c,
        1,
    );
    assert!(write(&mut s, &id, c, 2).is_empty(), "no state is not idle");
}

#[test]
fn s14_c4_calibrate_one_write_one_row_and_no_second_press_in_flight() {
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1);
    assert_eq!(write(&mut s, &id, OWNER, 2).len(), 1);
    assert!(
        write(&mut s, &id, OWNER, 3).is_empty(),
        "a second press while the write is out"
    );
    // The Y axis is its own correction: X's proposal is not carried over.
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1);
    cev(
        &mut s,
        &id,
        &json!({"event": "axis", "axis": "Y"}),
        OWNER,
        2,
    );
    assert!(
        write(&mut s, &id, OWNER, 3).is_empty(),
        "switching axis kept X's proposal"
    );
    measured(&mut s, &id, "98.6", 4);
    let a = write(&mut s, &id, OWNER, 5);
    assert_eq!(a[0]["rows"].as_array().unwrap().len(), 1);
    assert_eq!(a[0]["rows"][0]["key"], "$101");
}

#[test]
fn s14_c4_calibrate_a_refused_write_is_never_shown_as_applied() {
    use curvyo_connector_core::{SettingResult, WriteOutcome};
    for (what, outcome) in [
        ("locked", WriteOutcome::Locked),
        ("changed", WriteOutcome::Changed),
        (
            "refused",
            WriteOutcome::Refused {
                text: "out of range".into(),
            },
        ),
    ] {
        let (mut s, id) = mill();
        measured(&mut s, &id, "98.6", 1);
        assert_eq!(write(&mut s, &id, OWNER, 2).len(), 1);
        let table: Value = parse(&answer(&gentle()));
        let result = SettingResult {
            key: "$100".parse().unwrap(),
            outcome,
        };
        let w = json!({"kind": "written", "results": [result], "table": table["table"]});
        cev(
            &mut s,
            &id,
            &json!({"event": "written", "answer": w}),
            OWNER,
            3,
        );
        let v = cview(&s, &id, OWNER);
        assert!(
            v["failure"].is_string(),
            "{what}: the maker is told nothing: {v}"
        );
        assert_ne!(v["summary"], "X 81.136", "{what}: shown as applied");
        assert!(
            !v["summary"].as_str().unwrap_or("").contains("81.136"),
            "{what}: {v}"
        );
        // Reworked with the F7 rule (this used to assert "the proposal is spent" for every
        // outcome): a stale write is spent (measure again), a locked key blocks the press while the
        // lock holds, a refused one keeps the row with its cause and can be pressed again.
        let again = write(&mut s, &id, OWNER, 4);
        assert_eq!(
            again.is_empty(),
            what == "changed" || what == "locked",
            "{what}: pressing again gave {again:?}"
        );
    }
    // The answer is an error (connection lost between press and answer).
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1);
    write(&mut s, &id, OWNER, 2);
    let w = json!({"kind": "error", "message": "Connection lost"});
    cev(
        &mut s,
        &id,
        &json!({"event": "written", "answer": w}),
        OWNER,
        3,
    );
    let v = cview(&s, &id, OWNER);
    assert!(v["failure"].is_string(), "{v}");
    assert!(
        !v["summary"].as_str().unwrap_or("").contains("81.136"),
        "{v}"
    );
    assert_eq!(
        write(&mut s, &id, OWNER, 4).len(),
        1,
        "a lost answer: no way back"
    );
}

#[test]
fn s14_c9_calibrate_member_has_no_loop_and_no_write() {
    let (mut s, id) = mill();
    assert_eq!(cview(&s, &id, MEMBER)["available"], false);
    for e in [
        json!({"event": "measured", "text": "98.6"}),
        json!({"event": "again", "text": "98.6"}),
        json!({"event": "write"}),
    ] {
        assert_eq!(
            s.machine_calibrate_event(&id, &e.to_string(), MEMBER, 1),
            "{}"
        );
    }
    // An owner's proposal is not writable through a member's press either.
    measured(&mut s, &id, "98.6", 2);
    assert_eq!(
        s.machine_calibrate_event(&id, r#"{"event":"write"}"#, MEMBER, 3),
        "{}"
    );
}

#[test]
fn s14_c6_calibrate_check_again_never_by_itself() {
    let (mut s, id) = mill();
    measured(&mut s, &id, "98.6", 1);
    assert_eq!(write(&mut s, &id, OWNER, 2).len(), 1);
    // Many syncs and views later, with the clock far on: no action, no new proposal.
    for t in [10, 1_000, 700_000, 5_000_000] {
        let out = parse(&s.machine_calibrate_sync(&id, OWNER, t));
        assert!(
            actions(&out).iter().all(|a| a["do"] == "cancel") || actions(&out).is_empty(),
            "{out}"
        );
    }
}

// ======================= Power =======================

const POWER_OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;

fn laser() -> (Session, String) {
    let mut s = Session::new(98_316);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
    assert!(s.add_machine_head(&id, [4; 16], 2));
    s.set_machine_value(&id, "head.0.power", "40", 3).unwrap();
    s.take_machine_writes_json();
    (s, id)
}

fn pview(s: &mut Session, id: &str, c: &str) -> Value {
    parse(&s.machine_power_view_json(id, c))
}

fn pev(s: &mut Session, id: &str, e: &Value, c: &str, now: i64) -> Value {
    parse(&s.machine_power_event(id, &e.to_string(), c, now))
}

fn reading(s: &mut Session, id: &str, full: &str, now: i64) {
    for (step, text) in [(0, "4"), (9, full)] {
        pev(
            s,
            id,
            &json!({"event": "reading", "step": step, "text": text}),
            POWER_OWNER,
            now,
        );
    }
}

/// The head's power of the last profile write since the previous call: `None` when nothing was
/// written (the head's power did not change).
fn power(s: &mut Session) -> Option<f64> {
    let writes = parse(&s.take_machine_writes_json());
    let text = writes.as_array()?.last()?["text"].as_str()?.to_owned();
    let at = text.find("\"optical_power_w\":")? + "\"optical_power_w\":".len();
    let rest = text[at..].trim_start();
    let end = rest.find([',', '\n', '}'])?;
    rest[..end].trim().parse().ok()
}

fn pkind(s: &mut Session, id: &str, c: &str) -> String {
    pview(s, id, c)["result"]["kind"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn s14_c2_c3_power_tolerance_and_five_percent_boundaries() {
    // Accuracy 2 % of the reading: 40.8 W is 0.8 W away (< 0.816): within; 40.9 W proposes.
    let (mut s, id) = laser();
    reading(&mut s, &id, "40.8", 1);
    assert_eq!(pkind(&mut s, &id, POWER_OWNER), "within");
    assert!(pview(&mut s, &id, POWER_OWNER)["result"]["row"].is_null());
    pev(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 2);
    assert_eq!(power(&mut s), None, "within tolerance wrote");
    reading(&mut s, &id, "40.9", 3);
    assert_eq!(pkind(&mut s, &id, POWER_OWNER), "proposal");
    // 5 % exactly: 42 W and 38 W need no second reading; 42.1 W and 37.9 W do.
    for (text, second) in [("42", false), ("38", false), ("42.1", true), ("37.9", true)] {
        let (mut s, id) = laser();
        reading(&mut s, &id, text, 1);
        let v = pview(&mut s, &id, POWER_OWNER);
        assert_eq!(
            v["result"]["row"]["press"]["enabled"], !second,
            "{text}: {v}"
        );
    }
}

#[test]
fn s14_c3_power_use_is_impossible_without_a_second_reading_and_a_third_starts_fresh() {
    let (mut s, id) = laser();
    reading(&mut s, &id, "30", 1);
    pev(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 2);
    assert_eq!(power(&mut s), None, "Use without a second reading");
    // Disagreeing second reading.
    pev(
        &mut s,
        &id,
        &json!({"event": "again", "text": "33"}),
        POWER_OWNER,
        3,
    );
    assert_eq!(pkind(&mut s, &id, POWER_OWNER), "differ");
    pev(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 4);
    assert_eq!(power(&mut s), None, "Use after a disagreement");
    // A third reading at full power starts fresh: a proposal again, asking for its own second.
    pev(
        &mut s,
        &id,
        &json!({"event": "reading", "step": 9, "text": "31"}),
        POWER_OWNER,
        5,
    );
    let v = pview(&mut s, &id, POWER_OWNER);
    assert_eq!(
        v["result"]["kind"], "proposal",
        "a stuck differ after a new reading: {v}"
    );
    assert_eq!(v["result"]["row"]["press"]["enabled"], false);
    pev(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 6);
    assert_eq!(power(&mut s), None, "the third reading went in unconfirmed");
    pev(
        &mut s,
        &id,
        &json!({"event": "again", "text": "31.2"}),
        POWER_OWNER,
        7,
    );
    pev(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 8);
    assert_eq!(power(&mut s), Some(31.0), "no averaging");
}

#[test]
fn s14_c4_c5_power_use_is_refused_outside_idle_and_after_every_discard() {
    for state in [
        "Running",
        "Paused",
        "Hold",
        "Alarm",
        "Door",
        "Homing",
        "Starting",
        "Receiving",
    ] {
        let (mut s, id) = laser();
        reading(&mut s, &id, "38.24", 1);
        let c = format!(r#"{{"owner":true,"state":"{state}"}}"#);
        pev(&mut s, &id, &json!({"event": "use_scale"}), &c, 2);
        assert_eq!(power(&mut s), None, "{state}");
        // The busy moment discards it for good.
        pev(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 3);
        assert_eq!(power(&mut s), None, "{state}: came back");
    }
    // No state key, state null: not idle.
    for c in [r#"{"owner":true}"#, r#"{"owner":true,"state":null}"#] {
        let (mut s, id) = laser();
        reading(&mut s, &id, "38.24", 1);
        pev(&mut s, &id, &json!({"event": "use_scale"}), c, 2);
        assert_eq!(power(&mut s), None, "{c}");
    }
    // Back and a lost connection.
    let (mut s, id) = laser();
    reading(&mut s, &id, "38.24", 1);
    pev(&mut s, &id, &json!({"event": "back"}), POWER_OWNER, 2);
    pev(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 3);
    assert_eq!(power(&mut s), None, "back");
    let (mut s, id) = laser();
    reading(&mut s, &id, "38.24", 1);
    let lost = r#"{"owner":true,"state":"Idle","cause":"Not connected"}"#;
    pev(&mut s, &id, &json!({"event": "use_scale"}), lost, 2);
    assert_eq!(power(&mut s), None, "lost");
}

#[test]
fn s14_c4_power_ten_minutes_on_the_injected_clock() {
    for (plus, kept) in [(599_999_i64, true), (600_000, false)] {
        let (mut s, id) = laser();
        reading(&mut s, &id, "38.24", 1_000);
        let c = format!(
            r#"{{"owner":true,"state":"Idle","now_ms":{}}}"#,
            1_000 + plus
        );
        pev(
            &mut s,
            &id,
            &json!({"event": "use_scale"}),
            &c,
            1_000 + plus,
        );
        let changed = power(&mut s).is_some();
        assert_eq!(changed, kept, "Use at +{plus} ms");
    }
}

#[test]
fn s14_c9_power_member_cannot_use_a_scale() {
    let (mut s, id) = laser();
    reading(&mut s, &id, "38.24", 1);
    let member = r#"{"owner":false,"state":"Idle"}"#;
    assert_eq!(pview(&mut s, &id, member)["available"], false);
    pev(&mut s, &id, &json!({"event": "use_scale"}), member, 2);
    assert_eq!(power(&mut s), None, "a member changed the head's power");
}

#[test]
fn s14_c6_power_check_again_is_never_by_itself() {
    let (mut s, id) = laser();
    reading(&mut s, &id, "38.24", 1);
    pev(&mut s, &id, &json!({"event": "use_scale"}), POWER_OWNER, 2);
    assert_eq!(power(&mut s), Some(38.2));
    for t in [3_i64, 700_000, 9_000_000] {
        let c = format!(r#"{{"owner":true,"state":"Idle","now_ms":{t}}}"#);
        assert_eq!(
            pkind(&mut s, &id, &c),
            "empty",
            "a result appeared by itself at {t}"
        );
    }
    assert_eq!(power(&mut s), None, "the head's power moved by itself");
    // A residual above the accuracy goes through the same guards: a big one needs a second.
    pev(
        &mut s,
        &id,
        &json!({"event": "reading", "step": 9, "text": "30"}),
        POWER_OWNER,
        4,
    );
    let v = pview(&mut s, &id, POWER_OWNER);
    assert_eq!(v["result"]["row"]["press"]["enabled"], false, "{v}");
}

// ======================= Probe =======================

const ID: &str = "mill";

fn request(state: Option<&str>) -> String {
    let mut r = json!({
        "cycle": {"kind": "edge", "axis": "x", "sign": "plus"}, "tip_diameter": 2.0, "feed": 100.0,
        "plate": 15.0, "head": [0.0, 0.0, -5.0], "work_offset": null,
    });
    if let Some(st) = state {
        r["state"] = json!(st);
    }
    r.to_string()
}

fn pe(s: &mut Session, e: &Value) -> Value {
    parse(&s.machine_probe_event(ID, &e.to_string()))
}

fn run(s: &mut Session, wall: f64) {
    s.machine_probe_start(ID, &request(Some("Idle")));
    s.machine_probe_press(ID);
    pe(s, &json!({"kind": "contact", "at": [wall, 0.0, -5.0]}));
    pe(s, &json!({"kind": "moved", "at": [wall - 1.0, 0.0, -5.0]}));
    pe(s, &json!({"kind": "contact", "at": [wall, 0.0, -5.0]}));
    pe(s, &json!({"kind": "moved", "at": [wall - 1.0, 0.0, -5.0]}));
}

fn ask_with(s: &mut Session, extra: &Value) -> Value {
    // The request names the clock like the frontend's (a request without one is refused).
    let mut a =
        json!({"axis": "x", "key": "G54", "old": -257.4, "head": [11.5, 0.0, -5.0], "now_ms": 1.0});
    for (k, v) in extra.as_object().unwrap() {
        a[k] = v.clone();
    }
    parse(&s.machine_probe_proposal_json(ID, &a.to_string()))
}

fn has_set_point(v: &Value) -> bool {
    v["set_point"].is_object()
}

#[test]
fn s14_c3_probe_a_big_offset_needs_a_second_run_never_a_replay() {
    let mut s = Session::new(14_101);
    run(&mut s, 12.5);
    let first = ask_with(&mut s, &json!({"state": "Idle", "apply": true}));
    assert!(!has_set_point(&first), "applied after one run: {first}");
    // Re-sending the first run's events does not make a second run.
    pe(&mut s, &json!({"kind": "contact", "at": [12.5, 0.0, -5.0]}));
    pe(&mut s, &json!({"kind": "moved", "at": [11.5, 0.0, -5.0]}));
    assert!(!has_set_point(&ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true})
    )));
    // Asking again and again does not make one either.
    for _ in 0..3 {
        assert!(!has_set_point(&ask_with(
            &mut s,
            &json!({"state": "Idle", "apply": true})
        )));
    }
    // Starting a cycle and never finishing it is no second run.
    s.machine_probe_start(ID, &request(Some("Idle")));
    assert!(!has_set_point(&ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true})
    )));
    // A real second run that agrees (within the 0.05 repeatability) opens the Apply.
    run(&mut s, 12.52);
    assert!(has_set_point(&ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true})
    )));
}

#[test]
fn s14_c3_probe_two_millimetre_boundary() {
    // contact at 12.5 -> zero 13.5 for a 2 mm ball: old 11.5 is 2.0 mm away (no second run),
    // old 11.499 is 2.001 mm away (needs one).
    let mut s = Session::new(14_102);
    run(&mut s, 12.5);
    let at = ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true, "old": 11.5}),
    );
    assert!(has_set_point(&at), "exactly 2 mm needs no second run: {at}");
    let mut s = Session::new(14_103);
    run(&mut s, 12.5);
    let above = ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true, "old": 11.499}),
    );
    assert!(
        !has_set_point(&above),
        "2.001 mm applied after one run: {above}"
    );
    let mut s = Session::new(14_104);
    run(&mut s, 12.5);
    let below = ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true, "old": 11.501}),
    );
    assert!(has_set_point(&below), "1.999 mm: {below}");
}

#[test]
fn s14_c3_c8_probe_a_disagreeing_second_run_is_lost_and_a_third_starts_fresh() {
    let mut s = Session::new(14_105);
    run(&mut s, 12.5);
    run(&mut s, 13.5);
    let lost = ask_with(&mut s, &json!({"state": "Idle", "apply": true}));
    assert_eq!(lost["result"]["kind"], "lost");
    assert!(!has_set_point(&lost));
    assert!(lost["proposal"].is_null());
    // The third run starts fresh: one run, however it falls, must not apply a large offset (the
    // steps and power kinds ask a third measurement for its own second).
    run(&mut s, 13.5);
    let third = ask_with(&mut s, &json!({"state": "Idle", "apply": true}));
    assert!(
        !has_set_point(&third),
        "a third run that only agrees with the disagreeing second one was applied: {third}"
    );
}

#[test]
fn s14_c4_probe_one_axis_per_press_and_never_twice() {
    let mut s = Session::new(14_106);
    run(&mut s, 12.5);
    run(&mut s, 12.5);
    // An axis field that names several axes applies at most the first.
    let out = ask_with(
        &mut s,
        &json!({"axis": "xyz", "state": "Idle", "apply": true}),
    );
    if has_set_point(&out) {
        let sp = out["set_point"].to_string();
        assert!(!sp.contains("\"y\":") || sp.contains("\"y\":null"), "{sp}");
        assert!(!sp.contains("\"z\":") || sp.contains("\"z\":null"), "{sp}");
    }
    let again = ask_with(
        &mut s,
        &json!({"axis": "x", "state": "Idle", "apply": true}),
    );
    assert!(
        !has_set_point(&again),
        "a second Apply on the same axis: {again}"
    );
    // Other axes the cycle did not measure offer nothing.
    for axis in ["y", "z", "", "q"] {
        let o = ask_with(
            &mut s,
            &json!({"axis": axis, "state": "Idle", "apply": true}),
        );
        assert!(!has_set_point(&o), "{axis}: {o}");
    }
}

#[test]
fn s14_c4_probe_a_refused_write_leaves_a_way_back() {
    // Apply hands the host one SetPoint and marks the axis applied at once. If the host's write is
    // then refused (locked row, member, range, connection lost) the controller's offset is
    // unchanged: the same request (same old value) must still offer the correction.
    let mut s = Session::new(14_107);
    run(&mut s, 12.5);
    run(&mut s, 12.5);
    let applied = ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true, "now_ms": 1.0}),
    );
    assert!(has_set_point(&applied));
    let after = ask_with(&mut s, &json!({"state": "Idle", "now_ms": 2.0}));
    assert_eq!(
        after["result"]["kind"], "proposal",
        "the write never happened (old value unchanged) but the correction is gone: {after}"
    );
}

#[test]
fn s14_c5_probe_every_non_idle_state_gives_no_proposal_and_no_write() {
    for state in [
        "Running",
        "Paused",
        "Receiving",
        "Hold",
        "Alarm",
        "Door",
        "Homing",
        "Jogging",
        "Starting",
        "Pulsing",
        "Error",
        "idle",
        "",
    ] {
        let mut s = Session::new(14_108);
        run(&mut s, 12.5);
        run(&mut s, 12.5);
        let busy = ask_with(&mut s, &json!({"state": state, "apply": true}));
        assert!(!has_set_point(&busy), "{state:?}: {busy}");
        assert_ne!(busy["result"]["kind"], "proposal", "{state:?}");
        // The busy moment ended it for good.
        let idle = ask_with(&mut s, &json!({"state": "Idle", "apply": true}));
        assert!(!has_set_point(&idle), "{state:?}: came back: {idle}");
        let started: Value = parse(&s.machine_probe_start(ID, &request(Some(state))));
        assert_eq!(
            started["started"], false,
            "{state:?}: a cycle started: {started}"
        );
    }
}

#[test]
fn s14_c5_probe_a_request_without_a_state_during_a_job_is_not_a_proposal() {
    // The frontend sends `state: status?.state.name ?? null`: an unknown state is null. A request
    // that names no state must not be treated as an idle machine.
    let mut taken = Vec::new();
    for st in [None, Some(Value::Null)] {
        let mut s = Session::new(14_109);
        run(&mut s, 12.5);
        run(&mut s, 12.5);
        let mut extra = json!({"apply": true});
        if let Some(v) = &st {
            extra["state"] = v.clone();
        }
        let out = ask_with(&mut s, &extra);
        if has_set_point(&out) || out["result"]["kind"] == "proposal" {
            taken.push(format!(
                "state {st:?} gave a proposal and set_point={}",
                has_set_point(&out)
            ));
        }
    }
    assert!(taken.is_empty(), "no state was taken as Idle: {taken:?}");
    // A cycle start without a state.
    let mut s = Session::new(14_110);
    let started = parse(&s.machine_probe_start(ID, &request(None)));
    assert_ne!(
        started["started"], true,
        "a probe cycle started with no state named: {started}"
    );
}

#[test]
fn s14_c4_probe_lost_link_and_ten_minutes_and_stop_discard() {
    // Lost link.
    let mut s = Session::new(14_111);
    run(&mut s, 12.5);
    run(&mut s, 12.5);
    let lost = ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true, "cause": "Connection lost"}),
    );
    assert!(!has_set_point(&lost), "{lost}");
    assert!(!has_set_point(&ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true})
    )));
    // Ten minutes on the clock: 9:59.999 kept, 10:00 gone.
    for (plus, kept) in [(599_999.0, true), (600_000.0, false)] {
        let mut s = Session::new(14_112);
        run(&mut s, 12.5);
        run(&mut s, 12.5);
        assert_eq!(
            ask_with(&mut s, &json!({"state": "Idle", "now_ms": 1000.0}))["result"]["kind"],
            "proposal"
        );
        let o = ask_with(
            &mut s,
            &json!({"state": "Idle", "apply": true, "now_ms": 1000.0 + plus}),
        );
        assert_eq!(has_set_point(&o), kept, "+{plus} ms: {o}");
    }
    // Stop / leaving the section ends the cycle and the proposal.
    let mut s = Session::new(14_113);
    run(&mut s, 12.5);
    run(&mut s, 12.5);
    s.machine_probe_end(ID);
    assert!(!has_set_point(&ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true})
    )));
    // A request without a clock is refused (a proposal that cannot age would live forever); one
    // whose clock is not a time counts as ten minutes passed. (Reworked with the F9 rule: this
    // used to assert that a request without a clock applied.)
    let mut s = Session::new(14_114);
    run(&mut s, 12.5);
    run(&mut s, 12.5);
    let no_clock = s.machine_probe_proposal_json(
        ID,
        r#"{"axis":"x","key":"G54","old":-257.4,"head":[11.5,0.0,-5.0],"apply":true,"state":"Idle"}"#,
    );
    assert!(
        !no_clock.contains("set_point"),
        "no clock given: {no_clock}"
    );
    assert!(no_clock.contains("refused"), "{no_clock}");
    for bad in [-1.0, -1e12] {
        let gone = ask_with(
            &mut s,
            &json!({"state": "Idle", "apply": true, "now_ms": bad}),
        );
        assert!(!has_set_point(&gone), "clock {bad}: {gone}");
    }
    let back = ask_with(&mut s, &json!({"state": "Idle", "apply": true}));
    assert!(!has_set_point(&back), "an unreadable clock kept it: {back}");
}

#[test]
fn s14_c2_probe_within_repeatability_boundary() {
    // zero 13.5; repeatability 0.05. 13.45 is exactly 0.05 away: not smaller, a proposal (the
    // arithmetic is binary, so allow either side of exact only for the clear cases).
    for (old, within) in [
        (13.48, true),
        (13.52, true),
        (13.4, false),
        (13.6, false),
        (13.5, true),
    ] {
        let mut s = Session::new(14_115);
        run(&mut s, 12.5);
        run(&mut s, 12.5);
        let o = ask_with(&mut s, &json!({"state": "Idle", "apply": true, "old": old}));
        assert_eq!(o["result"]["kind"] == "within", within, "old {old}: {o}");
        if within {
            assert!(
                !has_set_point(&o) && o["result"]["row"].is_null(),
                "{old}: {o}"
            );
        }
    }
}

#[test]
fn s14_c6_probe_check_again_runs_only_on_a_press_and_goes_through_the_same_guards() {
    let mut s = Session::new(14_116);
    run(&mut s, 12.5);
    run(&mut s, 12.5);
    assert!(has_set_point(&ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true})
    )));
    // Nothing runs by itself: no start, no leg, whatever the clock says.
    for t in [1.0, 700_000.0, 9e9] {
        let o = ask_with(&mut s, &json!({"state": "Idle", "old": 13.5, "now_ms": t}));
        assert!(o["send"].is_null() && o["move"].is_null(), "{o}");
    }
    let idle_press = parse(&s.machine_probe_press(ID));
    assert!(
        idle_press["send"].is_null() && idle_press["move"].is_null(),
        "a press with no cycle sent a leg: {idle_press}"
    );
    // The press runs once: a second press while the leg runs changes nothing.
    s.machine_probe_start(ID, &request(Some("Idle")));
    let first = parse(&s.machine_probe_press(ID));
    assert!(first["send"].is_object());
    let second = parse(&s.machine_probe_press(ID));
    assert!(
        second["send"].is_null() && second["move"].is_null(),
        "{second}"
    );
    // And the result of the repeat is guarded: a busy state gives no row.
    pe(&mut s, &json!({"kind": "contact", "at": [12.5, 0.0, -5.0]}));
    pe(&mut s, &json!({"kind": "moved", "at": [11.5, 0.0, -5.0]}));
    pe(&mut s, &json!({"kind": "contact", "at": [12.5, 0.0, -5.0]}));
    pe(&mut s, &json!({"kind": "moved", "at": [11.5, 0.0, -5.0]}));
    let busy = ask_with(
        &mut s,
        &json!({"state": "Running", "old": 0.0, "apply": true}),
    );
    assert!(!has_set_point(&busy), "{busy}");
}

#[test]
fn s14_c4_probe_a_stale_offset_discards_the_proposal() {
    let mut s = Session::new(14_117);
    run(&mut s, 12.5);
    run(&mut s, 12.5);
    assert_eq!(
        ask_with(&mut s, &json!({"state": "Idle"}))["result"]["kind"],
        "proposal"
    );
    let changed = ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true, "old": -100.0}),
    );
    assert!(!has_set_point(&changed), "{changed}");
    let back = ask_with(
        &mut s,
        &json!({"state": "Idle", "apply": true, "old": -257.4}),
    );
    assert!(!has_set_point(&back), "a stale proposal came back: {back}");
}

#[test]
fn s14_c4_probe_hostile_requests_write_nothing() {
    let mut s = Session::new(14_118);
    run(&mut s, 12.5);
    run(&mut s, 12.5);
    for bad in [
        "",
        "{}",
        "null",
        "[]",
        r#"{"axis":"x"}"#,
        r#"{"axis":"x","key":"G54","old":"NaN","head":[0,0,0],"apply":true}"#,
        r#"{"axis":"x","key":"G99","old":1,"head":[0,0,0],"apply":true,"state":"Idle"}"#,
        r#"{"axis":"x","key":"G54","old":1,"head":[0,0],"apply":true,"state":"Idle"}"#,
    ] {
        let out = s.machine_probe_proposal_json(ID, bad);
        assert!(!out.contains("set_point"), "{bad}: {out}");
    }
    // A NaN old value through a number the JSON parser rejects, and a huge one.
    for old in [1e300, -1e300, 0.0] {
        let o = ask_with(&mut s, &json!({"state": "Idle", "apply": true, "old": old}));
        if has_set_point(&o) {
            let sp = o["set_point"].to_string();
            assert!(!sp.contains("null") || sp.contains("\"y\":null"), "{sp}");
        }
    }
}
