//! Tests of the words the Tools tab view carries (`specs/cac8` slice 4, `ux-notes.md` 11.3, 11.4,
//! 11.8): the row lines, the failure line and the failure that does not outlive the tab.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use super::tests::{CONFIG, CONNECTOR, connected, table, view};
use crate::session::Session;

fn with_changer(rows: &Value) -> (Session, String) {
    let (mut s, id) = connected(rows);
    let config = format!(r#"{{"type":"MachineConfig","config":{CONFIG},"base":"cccc"}}"#);
    s.connector_config_take(&id, &config, true, CONNECTOR, 10);
    s.machine_config_keep(&id, 11);
    (s, id)
}

fn picked_and_changed(rows: &Value) -> (Session, String) {
    let (mut s, id) = with_changer(rows);
    s.machine_tool_pocket_pick(&id, 5, 1).unwrap();
    s.machine_config_answer(&id, &json!({ "kind": "changed" }).to_string(), 12);
    (s, id)
}

fn two() -> Value {
    table(&json!([
        { "number": 1, "name": "One" },
        { "number": 5, "name": "Five" }
    ]))
}

fn edit(s: &mut Session, id: &str, name: &str) {
    s.machine_tool_table_edit(
        id,
        &json!({ "op": "set", "number": 5, "field": "name", "text": name }).to_string(),
    )
    .unwrap();
}

#[test]
fn the_row_words_come_from_the_session() {
    let (s, id) = connected(&table(&json!([
        {
            "number": 1, "name": "Flat", "tool_id": "gone-tool", "length_mm": 38.0,
            "feed_mm_min": 1200, "plunge_mm_min": 300.5, "spindle_rpm": 18000, "step_down_mm": 1.5
        },
        { "number": 2, "name": "Blank" }
    ])));
    let v = view(&s, &id);
    assert_eq!(
        v["rows"][0]["line2"],
        "Length 38 mm \u{b7} Not in your library"
    );
    assert_eq!(v["rows"][0]["linkLine"], "Not in your library");
    assert_eq!(
        v["rows"][0]["plainValues"],
        json!([
            "Feed 1,200 mm/min",
            "Plunge 300.5 mm/min",
            "Spindle 18,000 rpm",
            "Step-down 1.5 mm"
        ])
    );
    assert_eq!(v["rows"][1]["line2"], "No length");
    assert_eq!(v["rows"][1]["linkLine"], Value::Null);
    assert_eq!(v["rows"][1]["plainValues"], json!([]));
}

#[test]
fn a_changer_puts_the_pocket_in_line_two() {
    let (mut s, id) = with_changer(&two());
    s.machine_tool_table_edit(
        &id,
        &json!({ "op": "add", "toolId": "builtin-flat-3" }).to_string(),
    )
    .ok();
    let v = view(&s, &id);
    assert_eq!(v["rows"][0]["line2"], "Pocket 1 \u{b7} No length");
    assert_eq!(v["rows"][1]["line2"], "No pocket \u{b7} No length");
}

#[test]
fn a_pick_that_did_not_end_well_is_the_tabs_failure_line_and_a_pick_on_its_way_is_busy() {
    let (mut s, id) = with_changer(&two());
    s.machine_tool_pocket_pick(&id, 5, 1).unwrap();
    let v = view(&s, &id);
    assert_eq!(
        (v["pocketBusy"].clone(), v["failure"].clone()),
        (json!(true), Value::Null)
    );
    s.machine_config_answer(&id, &json!({ "kind": "changed" }).to_string(), 12);
    let v = view(&s, &id);
    assert_eq!(v["pocketBusy"], false);
    assert_eq!(
        v["failure"],
        "Changed by another owner. Nothing was stored."
    );
    // a member's refusal is told in the tab's words
    s.machine_tool_pocket_pick(&id, 5, 1).unwrap();
    s.machine_config_answer(&id, &json!({ "kind": "ownerRequired" }).to_string(), 13);
    assert_eq!(view(&s, &id)["failure"], "Not saved: Owner required");
    s.machine_tool_pocket_pick(&id, 5, 1).unwrap();
    s.machine_config_answer(&id, &json!({ "kind": "failed" }).to_string(), 14);
    assert_eq!(view(&s, &id)["failure"], "Not saved: Connection lost");
}

#[test]
fn the_newer_failure_wins_and_a_table_write_that_starts_drops_an_older_pick_failure() {
    let (mut s, id) = picked_and_changed(&two());
    // a table write that fails after the pick is the newer word
    edit(&mut s, &id, "Five!");
    s.machine_tool_table_answer(&id, &json!({ "kind": "failed" }).to_string(), 20);
    assert_eq!(view(&s, &id)["failure"], "Not saved: Connection lost");
    // a table write that was stored leaves no line, and the old pick failure is gone with it
    let (mut s, id) = picked_and_changed(&two());
    edit(&mut s, &id, "Five!");
    assert_eq!(view(&s, &id)["failure"], Value::Null);
}

#[test]
fn the_failure_is_forgotten_when_the_tab_closes_and_a_write_on_its_way_stays() {
    let (mut s, id) = picked_and_changed(&two());
    s.machine_tool_failure_forget(&id);
    let v = view(&s, &id);
    assert_eq!(
        (v["failure"].clone(), v["write"].clone()),
        (Value::Null, Value::Null)
    );
    assert_eq!(s.machine_config_write_json(&id), "null");

    let (mut s, id) = connected(&two());
    edit(&mut s, &id, "Five!");
    s.machine_tool_table_answer(&id, &json!({ "kind": "failed" }).to_string(), 20);
    assert_eq!(view(&s, &id)["failure"], "Not saved: Connection lost");
    s.machine_tool_failure_forget(&id);
    let v = view(&s, &id);
    assert_eq!(
        (v["failure"].clone(), v["write"].clone()),
        (Value::Null, Value::Null)
    );

    edit(&mut s, &id, "Five?");
    s.machine_tool_failure_forget(&id);
    assert_eq!(
        view(&s, &id)["write"]["state"],
        "writing",
        "a write on its way stays"
    );
}
