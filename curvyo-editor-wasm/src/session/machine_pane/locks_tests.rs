//! `specs/3q0n` slice 2 at the session (ADR xw54, UX 3): what the Settings tab and the Set up tab
//! say about the locks the connector reported (S2-C2, S2-C11, S1b-C11).
#![allow(clippy::unwrap_used)]

use serde_json::Value;

use super::super::Session;

const ORTUR: &str = include_str!("../../../../tests/fixtures/machine_settings_grbl.txt");
const OWNER: &str = r#"{"owner":true,"state":"Idle","connector":"workshop-pi"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle","connector":"workshop-pi"}"#;

/// The app's read answer for `text` with the locks `(key, by, at)`.
fn answer_with(text: &str, locks: &[(&str, Option<&str>, Option<&str>)]) -> String {
    let table = curvyo_connector_core::read_text(text).table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    let locks: Vec<Value> = locks
        .iter()
        .map(|(key, by, at)| serde_json::json!({ "key": key, "by": by, "at": at }))
        .collect();
    serde_json::json!({ "settings": settings, "table": table, "locks": locks }).to_string()
}

fn mill() -> (Session, String) {
    let mut s = Session::new(98_305);
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    (s, id)
}

fn view(s: &Session, id: &str, link: &str) -> Value {
    serde_json::from_str(&s.machine_settings_view_json(id, link)).unwrap()
}

fn row(view: &Value, key: &str) -> Value {
    view["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["rows"].as_array().unwrap())
        .find(|r| r["key"] == key)
        .unwrap_or_else(|| panic!("no row {key}"))
        .clone()
}

const MARC: Option<&str> = Some("Marc");
const DAY: Option<&str> = Some("2026-12-13T14:05:00Z");

fn locked_110_111() -> (Session, String) {
    let (mut s, id) = mill();
    let locks = [("$110", MARC, DAY), ("$111", MARC, DAY)];
    assert!(s.machine_settings_take_read(&id, &answer_with(ORTUR, &locks), 5));
    (s, id)
}

/// S2-C11: a locked row is plain text with the controller's value; the glyph's words say who and
/// when, or "Locked in connector.toml"; headings count "n locked"; the state line and the footer
/// say it for an owner; nothing is editable on a locked row.
#[test]
fn s2_c11_a_locked_row_shows_its_value_the_glyph_the_counts_and_the_state_line() {
    let (mut s, id) = mill();
    let locks = [("$110", MARC, DAY), ("$111", None, None)];
    s.machine_settings_take_read(&id, &answer_with(ORTUR, &locks), 5);
    let v = view(&s, &id, OWNER);
    let r = row(&v, "$110");
    assert_eq!(r["locked"], true);
    assert_eq!(r["editable"], false);
    assert_eq!(r["value"], "20040.000");
    assert_eq!(r["lock"], "Locked at the connector by Marc on 13 Dec 2026");
    assert_eq!(row(&v, "$111")["lock"], "Locked in connector.toml");
    assert_eq!(row(&v, "$112")["locked"], false);
    assert_eq!(
        v["groups"][0]["locked"], 2,
        "the Motion heading counts them"
    );
    assert_eq!(v["footer"]["locked"], 2);
    assert_eq!(
        v["lock_line"],
        "2 locked at the connector workshop-pi \u{b7} curvyoctl settings unlock"
    );
    // Typing into a locked row is refused, a toggle does nothing.
    let refused = s.machine_settings_edit(&id, "$110", "900");
    assert!(refused.contains("Locked at the connector"), "{refused}");
    assert!(!s.machine_settings_toggle(&id, "$110", 0));
    assert_eq!(view(&s, &id, OWNER)["footer"]["changed"], 0);
}

/// S2-C11: when one owner set every lock the line names the owner and the day; when every
/// answered row is locked it says "Everything locked" and Write says why it is off.
#[test]
fn s2_c11_one_owner_joins_the_line_and_everything_locked_greys_write() {
    let (mut s, id) = mill();
    let table = curvyo_connector_core::read_text(ORTUR).table;
    let all: Vec<(String, Option<&str>, Option<&str>)> = table
        .iter()
        .map(|(k, _)| (k.to_string(), MARC, DAY))
        .collect();
    let locks: Vec<(&str, Option<&str>, Option<&str>)> =
        all.iter().map(|(k, b, a)| (k.as_str(), *b, *a)).collect();
    s.machine_settings_take_read(&id, &answer_with(ORTUR, &locks), 5);
    let v = view(&s, &id, OWNER);
    assert_eq!(
        v["lock_line"],
        "Everything locked at the connector workshop-pi by Marc on 13 Dec \u{b7} curvyoctl settings unlock"
    );
    assert_eq!(v["bar"]["write"]["enabled"], false);
    assert_eq!(v["bar"]["write"]["cause"], "Everything locked");

    let (s, id) = locked_110_111();
    assert_eq!(
        view(&s, &id, OWNER)["lock_line"],
        "2 locked at the connector workshop-pi by Marc on 13 Dec \u{b7} curvyoctl settings unlock"
    );
}

/// `specs/0177` UX notes 6.4: with several machines the command names the one of the pane.
#[test]
fn c54_the_lock_line_names_the_machine_of_several() {
    let (s, id) = locked_110_111();
    let link = r#"{"owner":true,"state":"Idle","connector":"Shop","machine":"Old router"}"#;
    let v = view(&s, &id, link);
    let told = v["lock_line"].as_str().unwrap();
    assert!(
        told.ends_with("settings unlock --machine \"Old router\""),
        "{told}"
    );
}

/// S2-C11 (UX 3.5): a member sees the glyph with its words and no lock line, every row read-only.
#[test]
fn s2_c11_a_member_sees_the_locks_but_not_the_lock_line() {
    let (s, id) = locked_110_111();
    let v = view(&s, &id, MEMBER);
    assert_eq!(v["lock_line"], Value::Null);
    assert_eq!(
        row(&v, "$110")["lock"],
        "Locked at the connector by Marc on 13 Dec 2026"
    );
    assert_eq!(row(&v, "$110")["editable"], false);
    assert_eq!(v["member"], true);
}

/// S2-C2: Write counts the unlocked changed rows and sends exactly those; a locked row that had a
/// pending change keeps its dot and lock and says "not written"; after the answer the status line
/// reads "n rows locked, not written: ..."; Revert drops the pending change.
#[test]
fn s2_c02_write_sends_the_unlocked_rows_and_says_what_it_skipped() {
    let (mut s, id) = mill();
    // Pending changes first (no lock yet), then a read that reports the locks.
    s.machine_settings_take_read(&id, &answer_with(ORTUR, &[]), 1);
    for (key, value) in [("$110", "900"), ("$111", "800"), ("$112", "300")] {
        assert_eq!(s.machine_settings_edit(&id, key, value), "{}");
    }
    let locks = [("$110", MARC, DAY), ("$111", MARC, DAY)];
    s.machine_settings_take_read(&id, &answer_with(ORTUR, &locks), 2);
    let v = view(&s, &id, OWNER);
    assert_eq!(
        v["bar"]["write_count"], 1,
        "only $112 is unlocked and changed"
    );
    let r = row(&v, "$110");
    assert_eq!(
        (r["changed"].clone(), r["locked"].clone(), r["note"].clone()),
        (true.into(), true.into(), "not written".into())
    );
    assert_eq!(
        r["value"], "20040.000",
        "the controller's value, not the pending one"
    );
    let request: Value = serde_json::from_str(&s.machine_settings_write_request(&id)).unwrap();
    let keys: Vec<&str> = request["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["$112"]);

    // The answer: $112 written, the table follows; the line names the locked rows.
    let table = curvyo_connector_core::read_text(&ORTUR.replace("$112=600.000", "$112=300")).table;
    let written = serde_json::json!({
        "results": [{"key": "$112", "result": "written"}],
        "table": table,
    })
    .to_string();
    assert!(s.machine_settings_take_written(&id, &written, 3));
    let v = view(&s, &id, OWNER);
    assert_eq!(v["failure"], "2 rows locked, not written: $110, $111.");
    assert_eq!(row(&v, "$110")["changed"], true, "the dot stays");
    assert_eq!(row(&v, "$112")["changed"], false);

    // Revert on the locked row drops the pending change.
    assert!(s.machine_settings_revert(&id, "$110"));
    assert_eq!(row(&view(&s, &id, OWNER), "$110")["changed"], false);
}

/// S2-C2: a row the connector answers `Locked` (a lock set after the last read) becomes locked here.
#[test]
fn s2_c02_a_locked_answer_marks_the_row_locked() {
    let (mut s, id) = mill();
    s.machine_settings_take_read(&id, &answer_with(ORTUR, &[]), 1);
    s.machine_settings_edit(&id, "$110", "900");
    let table = curvyo_connector_core::read_text(ORTUR).table;
    let written = serde_json::json!({
        "results": [{"key": "$110", "result": "locked"}],
        "table": table,
    })
    .to_string();
    s.machine_settings_take_written(&id, &written, 2);
    let v = view(&s, &id, OWNER);
    assert_eq!(row(&v, "$110")["locked"], true);
    assert_eq!(v["failure"], "1 row locked, not written: $110.");
}

/// S2-C11: Load keeps a locked row at the controller's value and marks it "locked, not changed"
/// (no dot); the other rows load as before; the mark goes at the next read.
#[test]
fn s2_c11_load_marks_locked_rows_locked_not_changed() {
    let (mut s, id) = locked_110_111();
    let file = "$110=900\n$111=20040\n$112=300\n";
    let outcome = s.machine_settings_load(&id, file);
    assert!(outcome.contains("skipped"), "{outcome}");
    let v = view(&s, &id, OWNER);
    let r = row(&v, "$110");
    assert_eq!(
        (r["changed"].clone(), r["note"].clone()),
        (false.into(), "locked, not changed".into())
    );
    assert_eq!(r["value"], "20040.000");
    // $111 holds the same value in the file: nothing to say.
    assert_eq!(row(&v, "$111")["note"], Value::Null);
    assert_eq!(row(&v, "$112")["changed"], true);
    assert_eq!(v["bar"]["write_count"], 1);
    s.machine_settings_take_read(
        &id,
        &answer_with(ORTUR, &[("$110", MARC, DAY), ("$111", MARC, DAY)]),
        9,
    );
    assert_eq!(row(&view(&s, &id, OWNER), "$110")["note"], Value::Null);
}

/// The virtual GRBL's own table (500 mm/min, 10 mm/s2), the demo's starting point (S1b-C15).
fn defaults() -> String {
    curvyo_connector_core::virtual_grbl::GrblSettings::default()
        .listing()
        .join("\n")
}

const DEMO: &str = r#"{"kind":"mill_light","rigidity":"light","drive_x":"belt","drive_y":"belt","drive_z":"ball_screw","kinematics":"gantry"}"#;

/// S1b-C11: the assistant skips a locked row: it is listed as "locked, not changed" with the lock,
/// it is no edit, not in the Write rows and not counted; the unlocked proposals stay.
#[test]
fn s1b_c11_a_locked_row_is_skipped_by_the_assistant_and_said_so() {
    let (mut s, id) = mill();
    // $120 (X acceleration) is locked; the demo would raise it from the controller's 10.
    let table = defaults();
    s.machine_settings_take_read(&id, &answer_with(&table, &[("$120", MARC, DAY)]), 1);
    assert!(s.machine_setup_answer(&id, DEMO, 2));
    let setup: Value = serde_json::from_str(&s.machine_setup_view_json(&id, OWNER)).unwrap();
    let rows = setup["rows"].as_array().unwrap();
    let x = rows.iter().find(|r| r["key"] == "$120").unwrap();
    assert_eq!(x["note"], "locked, not changed");
    assert_eq!(x["locked"], true);
    assert_eq!(x["changed"], false);
    assert_eq!(x["value"], "10.000", "the controller's value stays");
    let y = rows.iter().find(|r| r["key"] == "$121").unwrap();
    assert_eq!(y["changed"], true, "an unlocked proposal stays");
    let request: Value = serde_json::from_str(&s.machine_setup_write_request(&id)).unwrap();
    assert!(
        request["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["key"] != "$120")
    );
    let settings = view(&s, &id, OWNER);
    assert_eq!(row(&settings, "$120")["changed"], false);
}

/// S1b-C12 holds with locks: nothing is sent before Write; the rows of both write requests never
/// contain a locked key even after a lock arrives with a later read.
#[test]
fn s1b_c11_a_lock_that_arrives_later_takes_the_row_out_of_the_write() {
    let (mut s, id) = mill();
    s.machine_settings_take_read(&id, &answer_with(&defaults(), &[]), 1);
    s.machine_setup_answer(&id, DEMO, 2);
    let before: Value = serde_json::from_str(&s.machine_setup_write_request(&id)).unwrap();
    assert!(
        before["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["key"] == "$121")
    );
    s.machine_settings_take_read(&id, &answer_with(&defaults(), &[("$121", MARC, DAY)]), 3);
    let after: Value = serde_json::from_str(&s.machine_setup_write_request(&id)).unwrap();
    assert!(
        after["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["key"] != "$121")
    );
    let settings: Value = serde_json::from_str(&s.machine_settings_write_request(&id)).unwrap();
    assert!(
        settings["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["key"] != "$121")
    );
}

/// A write whose rows were all locked is answered with the table the connector knew, empty after
/// its restart: the pane keeps what it read.
#[test]
fn s2_c02_an_all_locked_answer_with_no_table_keeps_the_last_read() {
    let (mut s, id) = locked_110_111();
    let before = view(&s, &id, OWNER);
    let written = serde_json::json!({
        "results": [{"key": "$110", "result": "locked"}],
        "table": {},
    })
    .to_string();
    assert!(s.machine_settings_take_written(&id, &written, 9));
    let after = view(&s, &id, OWNER);
    assert_eq!(after["not_read"], false);
    assert_eq!(after["footer"]["answered"], before["footer"]["answered"]);
    assert_eq!(row(&after, "$110")["value"], "20040.000");
}
