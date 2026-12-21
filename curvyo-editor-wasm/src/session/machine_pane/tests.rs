//! `specs/3q0n` slice 1: the Settings tab's model, S1-C3 to S1-C5, S1-C8 to S1-C13.
#![allow(clippy::unwrap_used)]

use serde_json::Value;

use super::super::Session;

const ORTUR: &str = include_str!("../../../../tests/fixtures/machine_settings_grbl.txt");
const SAVED: &str = include_str!("../../../../tests/fixtures/machine_settings_grbl_saved.txt");

const OWNER: &str = r#"{"owner":true,"state":"Idle"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle"}"#;

/// The read answer of the app for the table `text`.
fn answer(text: &str) -> String {
    let table = curvyo_connector_core::read_text(text).table;
    let settings = curvyo_connector_core::ControllerSettings::from_table(&table);
    serde_json::json!({ "settings": settings, "table": table }).to_string()
}

fn session() -> (Session, String) {
    let mut s = Session::new(98_302);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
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

fn group_names(view: &Value) -> Vec<String> {
    view["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap().to_owned())
        .collect()
}

/// S1-C3: the Ortur's table fills the groups of slice 1 (`$11` and `$12` in Motion), a number the
/// controller did not answer is an empty unknown row, never a default, and nothing is shown
/// before the first read.
#[test]
fn s1_c03_a_read_fills_the_groups_and_unanswered_rows_are_unknown() {
    let (mut s, id) = session();
    let v = view(&s, &id, OWNER);
    assert_eq!(v["not_read"], true);
    assert_eq!(v["groups"], serde_json::json!([]));
    assert!(s.machine_settings_take_read(&id, &answer(ORTUR), 5));
    let v = view(&s, &id, OWNER);
    assert_eq!(
        group_names(&v),
        [
            "Motion",
            "Limits and homing",
            "Travel",
            "Spindle and laser",
            "Motors and steps",
            "Directions and inputs",
            "Status report",
            "Other $ settings"
        ]
    );
    let motion = &v["groups"][0]["rows"];
    let keys: Vec<&str> = motion
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        ["$110", "$111", "$112", "$120", "$121", "$122", "$11", "$12"]
    );
    assert_eq!(row(&v, "$110")["value"], "20040.000");
    assert_eq!(row(&v, "$110")["name"], "X max rate");
    assert_eq!(row(&v, "$110")["unit"], "mm/min");
    assert_eq!(row(&v, "$22")["kind"], "switch");
    assert_eq!(row(&v, "$23")["kind"], "mask");
    assert_eq!(v["footer"]["answered"], 37);
    assert_eq!(v["footer"]["read_at_ms"], 5);
    // GRBL 1.1 answers no Z values: the rows are listed, empty and unknown.
    let partial = "$110=500\n$111=500\n";
    let (mut t, id) = session();
    assert!(t.machine_settings_take_read(&id, &answer(partial), 1));
    let v = view(&t, &id, OWNER);
    let z = row(&v, "$112");
    assert_eq!(
        (
            z["value"].as_str(),
            z["unknown"].as_bool(),
            z["editable"].as_bool()
        ),
        (Some(""), Some(true), Some(false))
    );
    // A grblHAL axis beyond Z is listed only when answered.
    assert!(
        v["groups"][0]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["key"] != "$113")
    );
}

/// S1-C4: unknown numbers are listed raw below the groups and edited as numbers; a text value is
/// shown and never edited; a range appears only in the refusal.
#[test]
fn s1_c04_unknown_numbers_are_raw_rows_and_the_range_is_in_the_refusal() {
    let (mut s, id) = session();
    s.machine_settings_take_read(&id, &answer(ORTUR), 1);
    let v = view(&s, &id, OWNER);
    let other = v["groups"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(other["name"], "Other $ settings");
    let keys: Vec<&str> = other["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["$14", "$37", "$300", "$341"]);
    assert_eq!(row(&v, "$14")["kind"], "raw");
    assert_eq!(row(&v, "$14")["name"], "Unknown");
    assert_eq!(row(&v, "$14")["editable"], true);
    assert_eq!(row(&v, "$300")["kind"], "text");
    assert_eq!(row(&v, "$300")["editable"], false);
    assert_eq!(s.machine_settings_edit(&id, "$14", "9"), "{}");
    let refusal: Value =
        serde_json::from_str(&s.machine_settings_edit(&id, "$12", "5000")).unwrap();
    assert_eq!(refusal["error"], "Between 0 and 1,000");
    assert!(
        row(&v, "$12").get("range").is_none(),
        "a range is never shown on focus"
    );
}

/// S1-C5: a changed row shows a dot, is reverted by one press, and Write is enabled only while a
/// row differs from the last read; a value equal within the tolerance is not changed.
#[test]
fn s1_c05_changed_rows_revert_and_write_follows_them() {
    let (mut s, id) = session();
    s.machine_settings_take_read(&id, &answer(ORTUR), 1);
    let v = view(&s, &id, OWNER);
    assert_eq!(v["bar"]["write"]["enabled"], false);
    assert_eq!(v["bar"]["write"]["cause"], "Nothing changed");
    assert_eq!(s.machine_settings_edit(&id, "$110", "9000"), "{}");
    assert_eq!(
        s.machine_settings_edit(&id, "$11", "0.01"),
        "{}",
        "within the tolerance"
    );
    let v = view(&s, &id, OWNER);
    assert_eq!(row(&v, "$110")["changed"], true);
    assert_eq!(row(&v, "$110")["was"], "20040.000");
    assert_eq!(row(&v, "$11")["changed"], false);
    assert_eq!(v["bar"]["write"]["enabled"], true);
    assert_eq!(v["bar"]["write_count"], 1);
    assert_eq!(v["groups"][0]["changed"], 1);
    assert_eq!(v["footer"]["changed"], 1);
    assert_eq!(s.machine_settings_changed(&id), 1);
    assert!(s.machine_settings_revert(&id, "$110"));
    let v = view(&s, &id, OWNER);
    assert_eq!(v["bar"]["write"]["enabled"], false);
    assert_eq!(s.machine_settings_changed(&id), 0);
    // A switch flips and a mask bit toggles.
    assert!(s.machine_settings_toggle(&id, "$22", 0));
    assert_eq!(row(&view(&s, &id, OWNER), "$22")["value"], "0");
    assert!(s.machine_settings_toggle(&id, "$23", 2));
    assert_eq!(row(&view(&s, &id, OWNER), "$23")["value"], "7");
}

/// S1-C6 (panel side): the write request carries exactly the changed rows, each with its read
/// value as `base`, and the answer's table replaces the read so the dots vanish.
#[test]
fn s1_c06_the_request_has_the_changed_rows_and_the_answer_clears_the_dots() {
    let (mut s, id) = session();
    s.machine_settings_take_read(&id, &answer(ORTUR), 1);
    assert_eq!(s.machine_settings_write_request(&id), "{}");
    s.machine_settings_edit(&id, "$110", "9000");
    s.machine_settings_edit(&id, "$111", "8000");
    let request: Value = serde_json::from_str(&s.machine_settings_write_request(&id)).unwrap();
    assert_eq!(
        request["rows"],
        serde_json::json!([
            {"key": "$110", "value": "9000", "base": "20040.000"},
            {"key": "$111", "value": "8000", "base": "20040.000"}
        ])
    );
    let after = ORTUR
        .replace("$110=20040.000", "$110=9000.000")
        .replace("$111=20040.000", "$111=8000.000");
    let table = curvyo_connector_core::read_text(&after).table;
    let written = serde_json::json!({
        "results": [{"key": "$110", "result": "written"}, {"key": "$111", "result": "written"}],
        "table": table
    });
    assert!(s.machine_settings_take_written(&id, &written.to_string(), 9));
    let v = view(&s, &id, OWNER);
    assert_eq!(v["footer"]["changed"], 0);
    assert_eq!(v["bar"]["write"]["enabled"], false);
    assert_eq!(v["failure"], Value::Null);
}

/// S1-C7 (panel side): a refusal is the status line in the controller's words, the refused row
/// is invalid, and every unwritten row keeps its dot.
#[test]
fn s1_c07_a_refusal_is_the_status_line_and_the_rows_stay_marked() {
    let (mut s, id) = session();
    s.machine_settings_take_read(&id, &answer(ORTUR), 1);
    s.machine_settings_edit(&id, "$110", "9000");
    s.machine_settings_edit(&id, "$120", "100");
    let table = curvyo_connector_core::read_text(ORTUR).table;
    let written = serde_json::json!({
        "results": [
            {"key": "$110", "result": "refused", "text": "error:3, invalid statement"},
            {"key": "$120", "result": "not_sent"}
        ],
        "table": table
    });
    s.machine_settings_take_written(&id, &written.to_string(), 2);
    let v = view(&s, &id, OWNER);
    assert_eq!(
        v["failure"],
        "$110: error:3, invalid statement. Write stopped; $120 not written."
    );
    assert_eq!(row(&v, "$110")["invalid"], true);
    assert_eq!(row(&v, "$110")["changed"], true);
    assert_eq!(row(&v, "$120")["changed"], true);
    // Typing into the refused row ends its invalid look.
    s.machine_settings_edit(&id, "$110", "8000");
    assert_eq!(row(&view(&s, &id, OWNER), "$110")["invalid"], false);
}

/// S1-C8: Read and Write are disabled with the cause in words for a job, an alarm, a link that
/// is not usable and a connector without a controller.
#[test]
fn s1_c08_read_and_write_are_greyed_with_the_cause_in_words() {
    let (mut s, id) = session();
    s.machine_settings_take_read(&id, &answer(ORTUR), 1);
    s.machine_settings_edit(&id, "$110", "9000");
    let cases = [
        (
            r#"{"owner":true,"state":"Running"}"#,
            Some("A job is running"),
            Some("A job is running"),
        ),
        (
            r#"{"owner":true,"state":"Paused"}"#,
            Some("A job is running"),
            Some("A job is running"),
        ),
        (
            r#"{"owner":true,"state":"Alarm"}"#,
            None,
            Some("The machine is in Alarm"),
        ),
        (
            r#"{"owner":true,"state":"NoController"}"#,
            Some("No controller found"),
            Some("No controller found"),
        ),
        (
            r#"{"owner":true,"state":"Idle","cause":"Not paired"}"#,
            Some("Not paired"),
            Some("Not paired"),
        ),
        (r#"{"owner":true,"state":"Ready"}"#, None, None),
    ];
    for (link, read, write) in cases {
        let v = view(&s, &id, link);
        assert_eq!(v["bar"]["read"]["cause"].as_str(), read, "{link}");
        assert_eq!(v["bar"]["read"]["enabled"], read.is_none(), "{link}");
        assert_eq!(v["bar"]["write"]["cause"].as_str(), write, "{link}");
    }
    // While a read runs, Write waits; while a write runs, Read waits.
    s.machine_settings_busy(&id, Some("reading"));
    let v = view(&s, &id, OWNER);
    assert_eq!(v["bar"]["write"]["cause"], "Reading");
    assert_eq!(v["bar"]["read"]["busy"], true);
    s.machine_settings_busy(&id, Some("writing"));
    assert_eq!(view(&s, &id, OWNER)["bar"]["read"]["cause"], "Writing");
}

/// S1-C9: only a request asked for by Write exists; opening, rereading and editing produce none
/// and the model has no other way to reach the machine.
#[test]
fn s1_c09_nothing_is_requested_until_write_is_asked() {
    let (mut s, id) = session();
    assert_eq!(s.machine_settings_write_request(&id), "{}");
    s.machine_settings_take_read(&id, &answer(ORTUR), 1);
    s.machine_settings_take_read(&id, &answer(ORTUR), 2);
    assert_eq!(s.machine_settings_write_request(&id), "{}");
    s.machine_settings_edit(&id, "$110", "1");
    s.machine_settings_load(&id, "$111=2\n");
    // A reconnect read keeps the edits and still asks for nothing by itself.
    s.machine_settings_take_read(&id, &answer(ORTUR), 3);
    assert_eq!(view(&s, &id, OWNER)["footer"]["changed"], 2);
}

/// S1-C10: a good read, write, load or save leaves no notice: the only text is the failure line,
/// which is empty after each of them.
#[test]
fn s1_c10_no_success_notice() {
    let (mut s, id) = session();
    assert!(s.machine_settings_take_read(&id, &answer(ORTUR), 1));
    assert_eq!(view(&s, &id, OWNER)["failure"], Value::Null);
    assert_eq!(
        s.machine_settings_load(&id, "$110=1\n"),
        r#"{"skipped":[]}"#
    );
    assert_eq!(view(&s, &id, OWNER)["failure"], Value::Null);
    let _ = s.machine_settings_save_text(&id);
    assert_eq!(view(&s, &id, OWNER)["failure"], Value::Null);
    let object = view(&s, &id, OWNER);
    let keys: Vec<&str> = object
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert!(
        !keys
            .iter()
            .any(|k| k.contains("notice") || k.contains("toast")),
        "{keys:?}"
    );
}

/// S1-C11: Save writes the golden; Load of that file, of the console `$$` and of a file with
/// comments marks the differing rows and writes nothing; a file with no row is a failure.
#[test]
fn s1_c11_save_and_load_follow_the_golden() {
    let (mut s, id) = session();
    assert_eq!(s.machine_settings_save_text(&id), "", "nothing to save");
    s.machine_settings_take_read(&id, &answer(ORTUR), 1);
    assert_eq!(s.machine_settings_save_text(&id), SAVED);
    // The console transcript, as pasted, differs nowhere.
    assert_eq!(s.machine_settings_load(&id, ORTUR), r#"{"skipped":[]}"#);
    assert_eq!(s.machine_settings_changed(&id), 0);
    let edited = format!(
        "; mine\n\n{}",
        SAVED
            .replace("$110=20040.000", "$110=500")
            .replace("$32=1", "$32=0")
    );
    s.machine_settings_load(&id, &edited);
    let v = view(&s, &id, OWNER);
    assert_eq!(v["footer"]["changed"], 2);
    assert_eq!(row(&v, "$110")["changed"], true);
    assert_eq!(row(&v, "$32")["changed"], true);
    assert_eq!(
        s.machine_settings_write_request(&id)
            .matches("\"key\"")
            .count(),
        2
    );
    // Save writes the values shown, changed ones included.
    assert!(s.machine_settings_save_text(&id).contains("$110=500\n"));
    // Lines that are no row are named; a file without any row loads nothing.
    let loaded: Value =
        serde_json::from_str(&s.machine_settings_load(&id, "$111=1\nG0 X1\n")).unwrap();
    assert_eq!(loaded["skipped"], serde_json::json!([2]));
    let nothing: Value = serde_json::from_str(&s.machine_settings_load(&id, "hello\n")).unwrap();
    assert_eq!(
        nothing["error"],
        "Line 1 is not a $n=v line. Nothing was loaded."
    );
}

/// S1-C12 as `specs/cac8` amended it: a read and a write do not change the profile (Frage 0bj4
/// B, Frage 5e5q A); the controller's numbers show as differences and Take from machine takes them.
#[test]
fn s1_c12_read_and_write_leave_the_profile_and_show_differences() {
    let (mut s, id) = session();
    let profile = |s: &Session| s.machines_view_json();
    let settings_of = |text: &str| {
        let table = curvyo_connector_core::read_text(text).table;
        serde_json::to_string(&curvyo_connector_core::ControllerSettings::from_table(
            &table,
        ))
        .unwrap()
    };
    let before = profile(&s);
    s.machine_settings_take_read(&id, &answer(ORTUR), 5);
    assert_eq!(before, profile(&s), "a read leaves the profile as it was");
    let rows: Value =
        serde_json::from_str(&s.machine_differences_json(&id, &settings_of(ORTUR))).unwrap();
    let names: Vec<&str> = rows["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"Rapid X") && names.contains(&"Work area"),
        "{names:?}"
    );
    // A write answer with a new rate changes the controller's value, not the profile.
    let changed = ORTUR.replace("$110=20040.000", "$110=15000.000");
    let table = curvyo_connector_core::read_text(&changed).table;
    let written =
        serde_json::json!({"results": [{"key": "$110", "result": "written"}], "table": table});
    s.machine_settings_take_written(&id, &written.to_string(), 6);
    assert_eq!(before, profile(&s), "a write leaves the profile as it was");
    let settings = settings_of(&changed);
    let rows: Value = serde_json::from_str(&s.machine_differences_json(&id, &settings)).unwrap();
    let rapid = rows["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "Rapid X")
        .unwrap();
    assert!(
        rapid["text"].as_str().unwrap().contains("15,000"),
        "{rapid}"
    );
    assert!(s.take_from_machine_of(&id, &settings, 7));
    assert!(profile(&s).contains("15000"));
    let rows: Value = serde_json::from_str(&s.machine_differences_json(&id, &settings)).unwrap();
    assert!(
        rows["rows"].as_array().unwrap().is_empty(),
        "no row is left after Take"
    );
}

/// S1-C13: a member sees every value as text (no editing), no Write and no Load, and keeps Read
/// and Save.
#[test]
fn s1_c13_a_member_reads_only() {
    let (mut s, id) = session();
    s.machine_settings_take_read(&id, &answer(ORTUR), 1);
    let v = view(&s, &id, MEMBER);
    assert_eq!(v["member"], true);
    assert_eq!(v["bar"]["write"], Value::Null);
    assert_eq!(v["bar"]["load"], false);
    assert_eq!(v["bar"]["read"]["enabled"], true);
    assert_eq!(v["bar"]["save"]["enabled"], true);
    assert!(
        v["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["rows"].as_array().unwrap())
            .all(|r| r["editable"] == false)
    );
}

/// A read that arrives without a table (an older connector) says so and keeps what was there.
#[test]
fn an_older_connector_without_a_table_is_named() {
    let (mut s, id) = session();
    let old = serde_json::json!({"settings": {"laser_mode": true, "s_max": null, "travel": null}})
        .to_string();
    assert!(s.machine_settings_take_read(&id, &old, 1));
    let v = view(&s, &id, OWNER);
    assert_eq!(
        v["failure"],
        "The connector is too old to list the settings."
    );
    assert_eq!(v["not_read"], true);
    assert!(!s.machine_settings_take_read(&id, "nonsense", 2));
}

/// S1-C5: Write is not offered before a read, even with rows loaded from a file (there is no
/// read value to guard them with).
#[test]
fn s1_c05_write_is_not_offered_before_a_read() {
    let (mut s, id) = session();
    s.machine_settings_load(&id, "$110=500\n$111=600\n");
    let v = view(&s, &id, OWNER);
    assert_eq!(v["not_read"], true);
    assert_eq!(v["bar"]["write_count"], 0);
    assert_eq!(v["bar"]["write"]["cause"], "Nothing changed");
    assert_eq!(s.machine_settings_write_request(&id), "{}");
    // The loaded rows wait for the read and then show as changed.
    s.machine_settings_take_read(&id, &answer(ORTUR), 1);
    let v = view(&s, &id, OWNER);
    assert_eq!(v["bar"]["write_count"], 2);
}
