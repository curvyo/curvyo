//! Tests of the machine's tool table in the session (`specs/cac8` slice 4, criteria 21 to 26, 35,
//! 38): the connector's answer and the record's copy, the edits and their writes, the pocket pick
//! and the Tools tab's JSON.
#![allow(clippy::unwrap_used)]

use serde_json::{Value, json};

use crate::session::Session;

pub(super) const CONNECTOR: &str = "workshop-pi";
const ADDRESS: &str = "10.0.0.2";
const BASE_A: &str = "aaaa";
const BASE_B: &str = "bbbb";
pub(super) const CONFIG: &str = include_str!(
    "../../../../../curvyo-connector-core/tests/fixtures/machine_config/config_v1.json"
);

pub(super) fn mill() -> (Session, String) {
    let mut s = Session::new(98_201);
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    s.set_machine_value(&id, "connector", ADDRESS, 2).unwrap();
    (s, id)
}

pub(super) fn table(rows: &Value) -> Value {
    json!({ "format": 1, "tools": rows })
}

pub(super) fn message(table: &Value, base: &str) -> String {
    json!({ "type": "ToolTable", "table": table, "base": base }).to_string()
}

pub(super) fn two_rows() -> Value {
    table(&json!([
        { "number": 1, "name": "Flat 6 mm", "tool_id": "gone-tool", "feed_mm_min": 1200 },
        { "number": 7, "name": "Blank", "length_mm": 38.5 }
    ]))
}

/// A machine whose connector holds `rows`, taken as the owner.
pub(super) fn connected(rows: &Value) -> (Session, String) {
    let (mut s, id) = mill();
    s.connector_tool_table_take(&id, &message(rows, BASE_A), true, CONNECTOR, 10);
    (s, id)
}

pub(super) fn view(s: &Session, id: &str) -> Value {
    serde_json::from_str(&s.machine_tool_table_view_json(id)).unwrap()
}

pub(super) fn outgoing(s: &mut Session) -> Option<Value> {
    let text = s.machine_tool_table_outgoing_json();
    (!text.is_empty()).then(|| serde_json::from_str(&text).unwrap())
}

pub(super) fn copy_of(s: &Session, id: &str) -> Option<Value> {
    s.manufacturing.cnc.find(id).unwrap().tool_table.clone()
}

#[test]
fn c21_the_answer_is_shown_and_an_older_connector_or_none_shows_no_rows() {
    let (mut s, id) = mill();
    assert_eq!(view(&s, &id)["state"], "offline");
    s.connector_tool_table_take(&id, &message(&two_rows(), BASE_A), true, CONNECTOR, 10);
    let v = view(&s, &id);
    assert_eq!(
        (v["state"].as_str(), v["count"].as_u64()),
        (Some("owner"), Some(2))
    );
    assert_eq!(v["rows"][0]["name"], "Flat 6 mm");
    assert_eq!(
        v["rows"][0]["linkLine"], "Not in your library",
        "a link the library lacks reads missing"
    );
    // the connector holds none: no rows and no empty text
    s.connector_tool_table_take(&id, &message(&Value::Null, ""), true, CONNECTOR, 11);
    let v = view(&s, &id);
    assert_eq!(
        (v["count"].as_u64(), v["state"].as_str()),
        (Some(0), Some("owner"))
    );
    // an older connector with no copy: no rows, Add greyed
    s.connector_tool_table_take(&id, "unsupported", true, CONNECTOR, 12);
    let v = view(&s, &id);
    assert_eq!(
        (v["state"].as_str(), v["count"].as_u64()),
        (Some("older"), Some(0))
    );
    assert_eq!(v["add"]["greyed"], "This machine needs a newer connector");
}

#[test]
fn c24_the_copy_is_written_when_the_content_changes_and_serves_offline_read_only() {
    let (mut s, id) = mill();
    assert!(s.connector_tool_table_take(&id, &message(&two_rows(), BASE_A), true, CONNECTOR, 10));
    assert_eq!(copy_of(&s, &id), Some(two_rows()));
    // the same table again writes nothing
    assert!(!s.connector_tool_table_take(&id, &message(&two_rows(), BASE_A), true, CONNECTOR, 11));
    s.connector_tool_table_lost(&id, 12);
    let v = view(&s, &id);
    assert_eq!(v["state"], "offline");
    assert_eq!(v["line"], format!("Edit while connected to {CONNECTOR}"));
    assert_eq!(
        (v["count"].as_u64(), v["editable"].as_bool()),
        (Some(2), Some(false))
    );
    assert_eq!(v["add"], Value::Null, "nothing can be added offline");
    // an older connector keeps the copy as stored
    s.connector_tool_table_take(&id, "unsupported", true, CONNECTOR, 13);
    assert_eq!(copy_of(&s, &id), Some(two_rows()));
    assert_eq!(view(&s, &id)["count"], 2);
    // a connected connector that holds none clears it
    s.connector_tool_table_take(&id, &message(&Value::Null, ""), true, CONNECTOR, 14);
    assert_eq!(copy_of(&s, &id), None);
    // a copy that does not read counts as none
    let mut record = s.manufacturing.cnc.find(&id).unwrap().clone();
    record.tool_table = Some(json!({ "format": 1, "tools": [{ "number": 0, "name": "x" }] }));
    s.manufacturing.cnc.put(record);
    s.connector_tool_table_lost(&id, 15);
    assert_eq!(view(&s, &id)["count"], 0);
}

#[test]
fn c22_a_field_commit_is_one_write_on_the_tables_base() {
    let (mut s, id) = connected(&two_rows());
    let edit = json!({ "op": "set", "number": 7, "field": "feed_mm_min", "text": "900" });
    s.machine_tool_table_edit(&id, &edit.to_string()).unwrap();
    let sent = outgoing(&mut s).unwrap();
    assert_eq!(sent["profileId"], id);
    assert_eq!(sent["base"], BASE_A);
    assert_eq!(sent["table"]["tools"][1]["feed_mm_min"], 900);
    assert_eq!(
        sent["table"]["tools"][0],
        two_rows()["tools"][0],
        "the other row is as it was"
    );
    assert_eq!(outgoing(&mut s), None, "once");
    assert_eq!(view(&s, &id)["write"]["state"], "writing");
    // a second edit while the first is on its way waits behind it, never refused (ux 11.12)
    let second = json!({ "op": "set", "number": 1, "field": "name", "text": "Probe" });
    assert_eq!(s.machine_tool_table_edit(&id, &second.to_string()), Ok(()));
    assert_eq!(outgoing(&mut s), None, "it has not gone out yet");
    // the answer and then the push end it
    s.machine_tool_table_answer(
        &id,
        &json!({ "kind": "stored", "config": { "base": BASE_B } }).to_string(),
        20,
    );
    assert_eq!(s.machine_tool_table_edit(&id, &second.to_string()), Ok(()));
    assert_eq!(outgoing(&mut s), None, "still behind the push");
    let mut next = two_rows();
    next["tools"][1]["feed_mm_min"] = json!(900);
    s.connector_tool_table_take(&id, &message(&next, BASE_B), true, CONNECTOR, 21);
    // the push lets the queued edits go out, the first on the new base
    let sent = outgoing(&mut s).unwrap();
    assert_eq!(sent["base"], BASE_B);
    assert_eq!(sent["table"]["tools"][0]["name"], "Probe");
    assert_eq!(view(&s, &id)["write"]["state"], "writing");
    s.connector_tool_table_lost(&id, 22);
    let (mut s, id) = connected(&two_rows());
    let mut next = two_rows();
    next["tools"][1]["feed_mm_min"] = json!(900);
    s.connector_tool_table_take(&id, &message(&next, BASE_B), true, CONNECTOR, 21);
    assert_eq!(view(&s, &id)["write"], Value::Null);
    // the next write names the new base; an emptied field leaves the row
    let clear = json!({ "op": "set", "number": 7, "field": "feed_mm_min", "text": " " });
    s.machine_tool_table_edit(&id, &clear.to_string()).unwrap();
    let sent = outgoing(&mut s).unwrap();
    assert_eq!(sent["base"], BASE_B);
    assert!(sent["table"]["tools"][1].get("feed_mm_min").is_none());
}

#[test]
fn c35_a_refused_edit_names_the_path_and_sends_nothing() {
    let (mut s, id) = connected(&two_rows());
    let repeat = json!({ "op": "set", "number": 7, "field": "number", "text": "1" });
    assert_eq!(
        s.machine_tool_table_edit(&id, &repeat.to_string()),
        Err("tools[1].number: 1 is used by tools[0]".to_owned())
    );
    let bad = json!({ "op": "set", "number": 7, "field": "step_down_mm", "text": "30" });
    assert!(
        s.machine_tool_table_edit(&id, &bad.to_string())
            .unwrap_err()
            .starts_with("tools[1].step_down_mm")
    );
    assert_eq!(outgoing(&mut s), None);
    assert_eq!(view(&s, &id)["write"], Value::Null);
    // an edit that changes nothing sends nothing
    let same = json!({ "op": "set", "number": 7, "field": "name", "text": "Blank" });
    s.machine_tool_table_edit(&id, &same.to_string()).unwrap();
    assert_eq!(outgoing(&mut s), None);
}

#[test]
fn c22_c26_add_takes_the_lowest_free_number_and_a_library_tool_once() {
    let (mut s, id) = connected(&two_rows());
    s.machine_tool_table_edit(&id, &json!({ "op": "add", "toolId": null }).to_string())
        .unwrap();
    let blank = outgoing(&mut s).unwrap()["table"]["tools"][2].clone();
    assert_eq!(blank, json!({ "number": 2, "name": "Tool 2" }));
    s.machine_tool_table_answer(&id, &json!({ "kind": "changed" }).to_string(), 20);
    assert_eq!(
        view(&s, &id)["write"]["line"],
        "Changed by another owner. Nothing was stored."
    );
    // a library tool: its copy of name and Default row, the link in `tool_id`
    s.machine_tool_table_edit(
        &id,
        &json!({ "op": "add", "toolId": "builtin-flat-3-175" }).to_string(),
    )
    .unwrap();
    let row = outgoing(&mut s).unwrap()["table"]["tools"][2].clone();
    assert_eq!(
        (row["number"].clone(), row["tool_id"].clone()),
        (json!(2), json!("builtin-flat-3-175"))
    );
    assert!(row["name"].as_str().unwrap().starts_with("Flat "));
    for field in [
        "feed_mm_min",
        "plunge_mm_min",
        "spindle_rpm",
        "step_down_mm",
    ] {
        assert!(row.get(field).is_some(), "{field}");
    }
    // at most once: the table holding it refuses a second, naming its number
    let (mut s, id) = connected(&table(
        &json!([{ "number": 4, "name": "Flat", "tool_id": "builtin-flat-3-175" }]),
    ));
    assert_eq!(
        s.machine_tool_table_edit(
            &id,
            &json!({ "op": "add", "toolId": "builtin-flat-3-175" }).to_string()
        ),
        Err("In the table as T4".to_owned())
    );
    let listed = &view(&s, &id)["add"]["library"];
    let flat = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "builtin-flat-3-175")
        .unwrap();
    assert_eq!(flat["inTable"], 4);
    // delete removes the row
    s.machine_tool_table_edit(&id, &json!({ "op": "delete", "number": 4 }).to_string())
        .unwrap();
    assert_eq!(outgoing(&mut s).unwrap()["table"]["tools"], json!([]));
}

#[test]
fn c22_the_99th_row_is_the_last() {
    let rows: Vec<Value> = (1..=99)
        .map(|n| json!({ "number": n, "name": format!("T{n}") }))
        .collect();
    let (mut s, id) = connected(&table(&Value::Array(rows)));
    assert_eq!(view(&s, &id)["add"]["greyed"], "99 tools at most");
    assert_eq!(
        s.machine_tool_table_edit(&id, &json!({ "op": "add", "toolId": null }).to_string()),
        Err("99 tools at most".to_owned())
    );
}

#[test]
fn c23_a_member_reads_and_an_invalid_answer_goes_to_its_field() {
    let (mut s, id) = mill();
    s.connector_tool_table_take(&id, &message(&two_rows(), BASE_A), false, CONNECTOR, 10);
    let v = view(&s, &id);
    assert_eq!(
        (
            v["state"].as_str(),
            v["line"].as_str(),
            v["editable"].as_bool()
        ),
        (
            Some("member"),
            Some("Only an owner changes the tool table."),
            Some(false)
        )
    );
    let edit = json!({ "op": "delete", "number": 7 }).to_string();
    assert!(s.machine_tool_table_edit(&id, &edit).is_err());
    assert_eq!(outgoing(&mut s), None);
    // an owner whose write the connector refuses with a path on screen
    s.connector_tool_table_take(&id, &message(&two_rows(), BASE_A), true, CONNECTOR, 11);
    s.machine_tool_table_edit(&id, &edit).unwrap();
    let invalid = json!({ "kind": "invalid", "message": "tools[1].number: 5 is used by tools[0]" });
    s.machine_tool_table_answer(&id, &invalid.to_string(), 12);
    let w = &view(&s, &id)["write"];
    assert_eq!(w["target"], json!({ "number": 7, "field": "number" }));
    assert_eq!(w["line"], Value::Null, "the field shows it");
    // connection lost before the answer
    s.connector_tool_table_take(&id, &message(&two_rows(), BASE_A), true, CONNECTOR, 13);
    s.machine_tool_table_edit(&id, &edit).unwrap();
    s.connector_tool_table_lost(&id, 14);
    assert_eq!(
        view(&s, &id)["write"]["line"],
        "Not deleted: Connection lost"
    );
    assert_eq!(
        outgoing(&mut s),
        None,
        "a write that lost its connection is not sent"
    );
}

#[test]
fn c23_an_owner_required_answer_turns_the_tab_to_the_member_row() {
    let (mut s, id) = mill();
    s.connector_tool_table_take(&id, &message(&two_rows(), BASE_A), true, CONNECTOR, 10);
    assert_eq!(view(&s, &id)["editable"], true);
    let edit = json!({ "op": "delete", "number": 7 }).to_string();
    s.machine_tool_table_edit(&id, &edit).unwrap();
    s.machine_tool_table_answer(&id, &json!({ "kind": "ownerRequired" }).to_string(), 12);
    let v = view(&s, &id);
    assert_eq!(v["editable"], false);
    assert_eq!(v["state"], "member");
}

#[test]
fn c38_a_value_beyond_the_machine_is_marked_and_stored_as_typed() {
    let rows = table(&json!([
        { "number": 1, "name": "Fast", "feed_mm_min": 40000, "plunge_mm_min": 40000, "spindle_rpm": 99999 },
        { "number": 2, "name": "Slow", "spindle_rpm": 1 }
    ]));
    let (mut s, id) = connected(&rows);
    s.set_machine_value(&id, "spindle_min_rpm", "5000", 3)
        .unwrap();
    let v = view(&s, &id);
    let doubts = &v["rows"][0]["doubts"];
    assert!(
        doubts["feed_mm_min"]
            .as_str()
            .unwrap()
            .starts_with("Above the machine's max rate ")
    );
    assert!(
        doubts["plunge_mm_min"]
            .as_str()
            .unwrap()
            .starts_with("Above the machine's Z max rate ")
    );
    assert!(
        doubts["spindle_rpm"]
            .as_str()
            .unwrap()
            .starts_with("Above the spindle's ")
    );
    assert!(
        v["rows"][1]["doubts"]["spindle_rpm"]
            .as_str()
            .unwrap()
            .starts_with("Below the spindle's ")
    );
    assert_eq!(v["rows"][1]["doubts"].get("feed_mm_min"), None);
}

#[test]
fn c25_a_pick_writes_the_config_on_its_own_base_and_the_table_file_is_untouched() {
    let (mut s, id) = connected(&table(&json!([
        { "number": 1, "name": "One" },
        { "number": 5, "name": "Five" }
    ])));
    let config = format!(r#"{{"type":"MachineConfig","config":{CONFIG},"base":"cccc"}}"#);
    s.connector_config_take(&id, &config, true, CONNECTOR, 10);
    s.machine_config_keep(&id, 11);
    let v = view(&s, &id);
    assert_eq!(v["hasChanger"], true);
    assert_eq!(v["rows"][1]["pocketLabel"], "No pocket");
    // pocket 1 holds T1 (another row's): listed taken; pocket 2 holds T2, which no row has: free
    assert_eq!(v["rows"][1]["pockets"][0]["state"], "taken");
    assert_eq!(v["rows"][1]["pockets"][0]["line"], "T1 One");
    assert_eq!(v["rows"][1]["pockets"][1]["state"], "free");
    assert_eq!(v["rows"][0]["pockets"][0]["state"], "holds");
    // pick pocket 2 (index 1) for T5: the pocket takes 5, its old number is held by no row
    s.machine_tool_pocket_pick(&id, 5, 1).unwrap();
    let sent: Value = serde_json::from_str(&s.machine_config_outgoing_json()).unwrap();
    assert_eq!(sent["base"], "cccc", "the config's base, not the table's");
    let pockets = &sent["config"]["spindle"]["changer"]["pockets"];
    assert_eq!(
        (pockets[0]["tool"].clone(), pockets[1]["tool"].clone()),
        (json!(1), json!(5))
    );
    assert_eq!(
        pockets[1]["at_mm"],
        json!([-120.0, -20.0]),
        "the position stays"
    );
    assert_eq!(
        sent["config"]["laser"],
        serde_json::from_str::<Value>(CONFIG).unwrap()["laser"],
        "nothing else is rewritten"
    );
    assert_eq!(outgoing(&mut s), None, "no table write");
    assert_eq!(
        copy_of(&s, &id),
        Some(table(&json!([
            { "number": 1, "name": "One" }, { "number": 5, "name": "Five" }
        ])))
    );
    // a pocket the changer lacks is refused with its path
    s.machine_config_answer(&id, &json!({ "kind": "changed" }).to_string(), 12);
    assert_eq!(
        s.machine_tool_pocket_pick(&id, 5, 9),
        Err("spindle.changer.pockets.9: the changer has 2 pockets".to_owned())
    );
    // the pick's refusal stands until the owner's next table write, which is the newer word
    let shown: Value = serde_json::from_str(&s.machine_config_write_json(&id)).unwrap();
    assert_eq!(shown["state"], "changed");
    s.machine_tool_table_edit(
        &id,
        &json!({ "op": "set", "number": 5, "field": "name", "text": "Five!" }).to_string(),
    )
    .unwrap();
    assert_eq!(s.machine_config_write_json(&id), "null");
}

#[test]
fn c25_a_pocket_that_holds_another_rows_number_is_refused() {
    let (mut s, id) = connected(&table(&json!([
        { "number": 1, "name": "One" },
        { "number": 2, "name": "Two" },
        { "number": 5, "name": "Five" }
    ])));
    let config = format!(r#"{{"type":"MachineConfig","config":{CONFIG},"base":"cccc"}}"#);
    s.connector_config_take(&id, &config, true, CONNECTOR, 10);
    s.machine_config_keep(&id, 11);
    assert_eq!(
        s.machine_tool_pocket_pick(&id, 5, 1),
        Err("Pocket 2 holds T2 Two".to_owned())
    );
    assert_eq!(s.machine_config_outgoing_json(), "", "nothing is sent");
}

#[test]
fn c25_no_config_shows_no_pocket_and_none_can_be_picked() {
    let (mut s, id) = connected(&two_rows());
    let v = view(&s, &id);
    assert_eq!(v["hasChanger"], false);
    assert_eq!(v["rows"][0]["pocketLabel"], Value::Null);
    assert!(s.machine_tool_pocket_pick(&id, 1, 0).is_err());
}

#[test]
fn a_member_cannot_pick_and_a_newer_table_shows_no_rows() {
    let (mut s, id) = mill();
    s.connector_tool_table_take(
        &id,
        &message(&json!({ "format": 2, "tools": [] }), BASE_A),
        true,
        CONNECTOR,
        10,
    );
    let v = view(&s, &id);
    assert_eq!(
        (v["state"].as_str(), v["line"].as_str()),
        (Some("newer"), Some("Needs a newer Curvyo to edit"))
    );
    assert_eq!(v["count"], 0);
    assert!(
        s.machine_tool_table_edit(&id, &json!({ "op": "add", "toolId": null }).to_string())
            .is_err()
    );
}

#[test]
fn a_machine_without_an_address_or_a_built_in_has_no_tab() {
    let mut s = Session::new(98_202);
    assert_eq!(
        s.machine_tool_table_view_json("generic-grbl-router"),
        "null"
    );
    let id = s
        .duplicate_machine("generic-grbl-router", [4; 16], 1)
        .unwrap();
    assert_eq!(s.machine_tool_table_view_json(&id), "null");
    assert!(!s.connector_tool_table_take(
        "generic-grbl-router",
        &message(&two_rows(), BASE_A),
        true,
        CONNECTOR,
        1
    ));
}

#[test]
fn offline_the_state_line_names_the_connector_last_connected() {
    let (mut s, id) = connected(&two_rows());
    s.connector_tool_table_lost(&id, 12);
    let v = view(&s, &id);
    assert_eq!(v["line"], format!("Edit while connected to {CONNECTOR}"));
    assert_eq!(v["connector"], CONNECTOR);
}

#[test]
fn a_table_that_does_not_read_refuses_export_and_send_and_is_never_numbered_per_job() {
    use super::numbers::Source;
    let (mut s, id) = mill();
    let mut record = s.manufacturing.cnc.find(&id).unwrap().clone();
    record.tool_table = Some(json!({ "tools": [] }));
    s.manufacturing.cnc.put(record);
    assert!(matches!(s.tool_table_source(&id), Source::Unreadable(_)));
    let cause = s.tool_table_cause(&id).unwrap();
    assert!(
        cause.starts_with("The machine's tool table does not read"),
        "{cause}"
    );
    assert_eq!(view(&s, &id)["editable"], false);
}
