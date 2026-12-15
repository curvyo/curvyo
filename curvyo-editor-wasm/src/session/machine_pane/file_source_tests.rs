//! `specs/3q0n` slice 10a at the session (UX 19): the Settings tab on `LinuxCNC`'s INI file: rows by
//! key in the groups of slice 1, the diff in place of the table, the write request with the
//! file's hash, no Load, and "after restart" once a row was written.
#![allow(clippy::unwrap_used)]

use serde_json::Value;

use super::super::Session;

const OWNER: &str = r#"{"owner":true,"state":"Idle","connector":"mill"}"#;
const MEMBER: &str = r#"{"owner":false,"state":"Idle","connector":"mill"}"#;
const INI: &str = "[TRAJ]\nMAX_LINEAR_VELOCITY = 50\nCOORDINATES = X Y\n\n[AXIS_X]\nMAX_VELOCITY = 30\nMIN_LIMIT = -1\n\n[HAL]\nHALFILE = a.hal\nHALFILE = b.hal\n";

fn read_answer(text: &str) -> String {
    let doc = curvyo_connector_core::ini::IniDoc::parse(text);
    let table = doc.rows();
    let hash = "a".repeat(64);
    serde_json::json!({
        "settings": curvyo_connector_core::ControllerSettings::from_table(&table),
        "table": table,
        "locks": [],
        "source": "linuxcnc_ini",
        "file": { "path": "/home/cnc/mill.ini", "text": text, "hash": hash },
        "cause": null
    })
    .to_string()
}

fn rig() -> (Session, String) {
    let mut s = Session::new(98_305);
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    assert!(s.machine_settings_take_read(&id, &read_answer(INI), 1));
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

#[test]
fn s10a_c02_rows_are_named_in_words_by_group_and_other_keys_are_read_only() {
    let (s, id) = rig();
    let v = view(&s, &id, OWNER);
    let groups: Vec<&str> = v["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(groups, ["Motion", "Travel", "Other keys"]);
    let r = row(&v, "ini:AXIS_X.MAX_VELOCITY");
    assert_eq!(r["name"], "X axis: Max speed");
    assert_eq!(r["unit"], "mm/s");
    assert_eq!(r["editable"], true);
    let text = row(&v, "ini:TRAJ.COORDINATES");
    assert_eq!(
        (text["kind"].as_str(), text["editable"].as_bool()),
        (Some("text"), Some(false))
    );
    let twice = row(&v, "ini:HAL.HALFILE");
    assert_eq!(
        (twice["editable"].as_bool(), twice["note"].as_str()),
        (Some(false), Some("twice in the file"))
    );
    assert_eq!(v["source"], "linuxcnc_ini");
    assert_eq!(
        v["bar"]["load"], false,
        "Load is not offered for a file source"
    );
    // A member only reads.
    let m = view(&s, &id, MEMBER);
    assert_eq!(row(&m, "ini:AXIS_X.MAX_VELOCITY")["editable"], false);
}

#[test]
fn s10a_c04_write_opens_the_diff_and_confirm_sends_the_rows_with_the_files_hash() {
    let (mut s, id) = rig();
    assert!(
        !s.machine_settings_review_open(&id),
        "nothing changed, nothing to review"
    );
    assert_eq!(
        s.machine_settings_edit(&id, "ini:AXIS_X.MAX_VELOCITY", "35"),
        "{}"
    );
    assert!(
        s.machine_settings_edit(&id, "ini:AXIS_X.MAX_VELOCITY", "0")
            .contains("More than 0")
    );
    assert!(s.machine_settings_review_open(&id));
    let v = view(&s, &id, OWNER);
    let review = &v["review"];
    assert_eq!(review["name"], "mill.ini");
    assert_eq!(review["count"], 1);
    let diff = review["diff"].as_str().unwrap();
    assert!(
        diff.contains("-MAX_VELOCITY = 30\n+MAX_VELOCITY = 35\n"),
        "{diff}"
    );
    assert!(
        review["backup"]
            .as_str()
            .unwrap()
            .contains("backup of mill.ini")
    );
    let request: Value = serde_json::from_str(&s.machine_settings_write_request(&id)).unwrap();
    assert_eq!(request["file_base"], "a".repeat(64));
    assert_eq!(request["rows"][0]["key"], "ini:AXIS_X.MAX_VELOCITY");
    // Back leaves the table with the edit.
    s.machine_settings_review_close(&id);
    assert!(view(&s, &id, OWNER)["review"].is_null());
    assert_eq!(
        row(&view(&s, &id, OWNER), "ini:AXIS_X.MAX_VELOCITY")["value"],
        "35"
    );
    // Save writes the file with the wanted values in it.
    assert_eq!(
        s.machine_settings_save_text(&id),
        INI.replace("MAX_VELOCITY = 30", "MAX_VELOCITY = 35")
    );
}

#[test]
fn s10a_c06_a_written_row_says_after_restart_and_the_state_line_says_so() {
    let (mut s, id) = rig();
    s.machine_settings_edit(&id, "ini:AXIS_X.MAX_VELOCITY", "35");
    let new_text = INI.replace("MAX_VELOCITY = 30", "MAX_VELOCITY = 35");
    let written = serde_json::json!({
        "results": [{ "key": "ini:AXIS_X.MAX_VELOCITY", "result": "written" }],
        "table": curvyo_connector_core::ini::IniDoc::parse(&new_text).rows(),
        "file": { "path": "/home/cnc/mill.ini", "text": new_text, "hash": "b".repeat(64) }
    })
    .to_string();
    assert!(s.machine_settings_take_written(&id, &written, 2));
    let v = view(&s, &id, OWNER);
    assert_eq!(row(&v, "ini:AXIS_X.MAX_VELOCITY")["note"], "after restart");
    assert_eq!(v["restart_line"], "Takes effect after LinuxCNC restarts");
    assert_eq!(row(&v, "ini:AXIS_X.MAX_VELOCITY")["value"], "35");
}

#[test]
fn s10a_c07_without_an_adapter_there_are_no_rows_and_the_cause_is_a_quiet_line() {
    let mut s = Session::new(98_305);
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    let answer = serde_json::json!({
        "settings": curvyo_connector_core::ControllerSettings::from_table(&curvyo_connector_core::SettingsTable::default()),
        "table": {}, "locks": [], "source": "linuxcnc_ini", "file": null,
        "cause": "Settings need the Curvyo adapter on the LinuxCNC host"
    })
    .to_string();
    assert!(s.machine_settings_take_read(&id, &answer, 1));
    let v = view(&s, &id, OWNER);
    assert_eq!(v["groups"].as_array().unwrap().len(), 0);
    assert_eq!(
        v["info"],
        "Settings need the Curvyo adapter on the LinuxCNC host"
    );
    assert!(v["failure"].is_null());
    // An unreadable file is a failure line, not a quiet one.
    let bad = answer.replace(
        "Settings need the Curvyo adapter on the LinuxCNC host",
        "mill.ini could not be read: gone.",
    );
    assert!(s.machine_settings_take_read(&id, &bad, 2));
    let v = view(&s, &id, OWNER);
    assert_eq!(v["failure"], "mill.ini could not be read: gone.");
    assert!(v["info"].is_null());
}
