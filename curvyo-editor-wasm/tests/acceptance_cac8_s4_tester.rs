//! Tester's acceptance tests of spec `cac8` slice 4 at the session (criteria 21 to 27, 38 to 41):
//! the numbers of a job against the machine's table, the copy without the connection, the pocket
//! pick, the Tools tab's presence. Whole exported files are compared with the file of the same job
//! without a table, apart from the T numbers (criterion 39).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    missing_docs
)]

use curvyo_document_core::{CURRENT_FORMAT_VERSION, Point, unpack};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const CNC: &str = "curvyo.cnc";
const CONNECTOR: &str = "workshop-pi";
const FIRST: &str = "builtin-flat-3-175";

/// A CNC page of two tools (the built-in Flat 3.175 mm, then an own Flat 6 mm), each in a Profile of its own,
/// on an own machine with a connector address; the session, the machine id and the second tool's id.
fn page() -> (Session, String, String) {
    let mut s = Session::new(4_100_001);
    s.resize_viewport(1600.0, 1000.0);
    s.add_page_of_kind(CNC, None).unwrap();
    let page = unpack(1, &s.pack("0.1.0").unwrap())
        .unwrap()
        .manufacturings()
        .into_iter()
        .find(|m| m.process == CNC)
        .unwrap()
        .page
        .unwrap();
    let o = page.origin;
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(o.x + 20.0, o.y + 20.0), false);
    s.pointer_up(Point::new(o.x + 60.0, o.y + 50.0), false, false);
    s.press_cnc_profile("outside", false).unwrap();
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(o.x + 100.0, o.y + 20.0), false);
    s.pointer_up(Point::new(o.x + 140.0, o.y + 50.0), false, false);
    let op2 = s.press_cnc_profile("outside", true).unwrap();
    let second = s.add_cnc_tool("flat", [3; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&second, "diameter_mm", "6"), Ok(true));
    assert_eq!(s.edit_cnc_setting(op2, "tool", &second), Ok(true));
    let id = s.save_cnc_profile([72; 16], 1).unwrap();
    s.set_machine_value(&id, "connector", "127.0.0.1:7447", 2)
        .unwrap();
    (s, id, second)
}

fn answer(rows: &Value) -> String {
    json!({"type": "ToolTable", "table": {"format": 1, "tools": rows}, "base": "aaaa"}).to_string()
}

fn text(s: &Session) -> String {
    String::from_utf8(s.cnc_export().unwrap().bytes).unwrap()
}

/// `text` with every whole word `T<from>` replaced by `T<to>`.
fn renumber(text: &str, pairs: &[(u32, u32)]) -> String {
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let boundary = i == 0 || !chars[i - 1].is_alphanumeric();
        if chars[i] == 'T' && boundary && chars.get(i + 1).is_some_and(char::is_ascii_digit) {
            let mut j = i + 1;
            while chars.get(j).is_some_and(char::is_ascii_digit) {
                j += 1;
            }
            let n: u32 = chars[i + 1..j].iter().collect::<String>().parse().unwrap();
            let n = pairs.iter().find(|(a, _)| *a == n).map_or(n, |(_, b)| *b);
            out.push('T');
            out.push_str(&n.to_string());
            i = j;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

/// C27 + C39: T7 = the second tool: the whole file is the file without a table with T2 written as T7.
/// With a table of only a blank T1 the tools take T2 and T3.
#[test]
fn c27_c39_numbers_follow_the_table_and_nothing_else_changes() {
    let (mut s, id, second) = page();
    let plain = text(&s);
    assert!(plain.contains("T1") && plain.contains("T2"), "{plain}");
    s.connector_tool_table_take(
        &id,
        &answer(
            &json!([{"number": 7, "name": "Flat 6 mm", "tool_id": second, "feed_mm_min": 111.0}]),
        ),
        true,
        CONNECTOR,
        10,
    );
    assert_eq!(text(&s), renumber(&plain, &[(2, 7)]));
    // both tools linked, numbers not ascending with the run order
    s.connector_tool_table_take(
        &id,
        &answer(&json!([
            {"number": 9, "name": "A", "tool_id": FIRST},
            {"number": 3, "name": "B", "tool_id": second}
        ])),
        true,
        CONNECTOR,
        11,
    );
    assert_eq!(text(&s), renumber(&plain, &[(1, 9), (2, 3)]));
    // a blank row at T1 is matched by no job tool, so both skip it
    s.connector_tool_table_take(
        &id,
        &answer(&json!([{"number": 1, "name": "Blank"}])),
        true,
        CONNECTOR,
        12,
    );
    assert_eq!(text(&s), renumber(&plain, &[(1, 2), (2, 3)]));
}

/// C27 "no table": an empty answer (the connector holds none) gives today's file.
#[test]
fn c27_no_table_is_todays_file() {
    let (mut s, id, _) = page();
    let plain = text(&s);
    let none = json!({"type": "ToolTable", "table": null, "base": null}).to_string();
    s.connector_tool_table_take(&id, &none, true, CONNECTOR, 10);
    assert_eq!(text(&s), plain);
}

/// C24: with the connector gone the copy numbers the file the same, read-only with the cause; an older
/// connector counts as no table but keeps the copy; edits are refused offline; the connection's return
/// replaces the copy.
#[test]
fn c24_the_copy_serves_read_only_and_the_connector_replaces_it() {
    let (mut s, id, second) = page();
    let plain = text(&s);
    let row = |n: u32| answer(&json!([{"number": n, "name": "Flat 6 mm", "tool_id": second}]));
    s.connector_tool_table_take(&id, &row(5), true, CONNECTOR, 10);
    s.connector_tool_table_lost(&id, 11);
    assert_eq!(text(&s), renumber(&plain, &[(2, 5)]));
    let view = json_of(&s.machine_tool_table_view_json(&id));
    assert_eq!(view["state"], "offline");
    assert_eq!(view["editable"], false);
    assert_eq!(view["line"], "Edit while connected to workshop-pi");
    assert_eq!(view["rows"][0]["number"], 5);
    assert!(
        s.machine_tool_table_edit(&id, r#"{"op":"delete","number":5}"#)
            .is_err()
    );
    assert_eq!(s.machine_tool_table_outgoing_json(), "");
    // the connection returns with another table: the copy is replaced
    s.connector_tool_table_take(&id, &row(6), true, CONNECTOR, 12);
    assert_eq!(text(&s), renumber(&plain, &[(2, 6)]));
    assert_eq!(
        json_of(&s.machine_tool_table_view_json(&id))["state"],
        "owner"
    );
    // an older connector: no table of its own, the copy stays
    s.connector_tool_table_lost(&id, 13);
    s.connector_tool_table_take(&id, "unsupported", true, CONNECTOR, 14);
    assert_eq!(text(&s), renumber(&plain, &[(2, 6)]));
    assert_eq!(
        json_of(&s.machine_tool_table_view_json(&id))["state"],
        "older"
    );
}

/// C23 at the app: a member's tab is read-only and an edit makes no write.
#[test]
fn c23_a_member_reads_and_cannot_write() {
    let (mut s, id, second) = page();
    s.connector_tool_table_take(
        &id,
        &answer(&json!([{"number": 5, "name": "Flat 6 mm", "tool_id": second}])),
        false,
        CONNECTOR,
        10,
    );
    let view = json_of(&s.machine_tool_table_view_json(&id));
    assert_eq!(
        (view["state"].as_str(), view["editable"].as_bool()),
        (Some("member"), Some(false))
    );
    assert!(s.machine_tool_table_edit(&id, r#"{"op":"add"}"#).is_err());
    assert_eq!(s.machine_tool_table_outgoing_json(), "");
}

/// C22 at the app: + Tool (blank) takes the lowest free number from 1; the edit is one `SetToolTable` on the
/// table's base; delete removes the row; each is the whole new table.
#[test]
fn c22_add_edit_delete_each_make_one_write_on_the_held_base() {
    let (mut s, id, _) = page();
    s.connector_tool_table_take(
        &id,
        &answer(&json!([{"number": 1, "name": "A"}, {"number": 3, "name": "C"}])),
        true,
        CONNECTOR,
        10,
    );
    assert!(s.machine_tool_table_edit(&id, r#"{"op":"add"}"#).is_ok());
    let out = json_of(&s.machine_tool_table_outgoing_json());
    assert_eq!(out["base"], "aaaa");
    assert_eq!(out["profileId"], id.as_str());
    assert_eq!(
        out["table"],
        json!({"format": 1, "tools": [
            {"number": 1, "name": "A"}, {"number": 3, "name": "C"}, {"number": 2, "name": "Tool 2"}
        ]})
    );
    assert_eq!(s.machine_tool_table_outgoing_json(), "", "once");
    s.machine_tool_table_answer(&id, &json!({"kind": "changed"}).to_string(), 11);
    // a write of the answer, then the push
    s.connector_tool_table_take(
        &id,
        &answer(&json!([{"number": 1, "name": "A"}])),
        true,
        CONNECTOR,
        12,
    );
    assert!(
        s.machine_tool_table_edit(
            &id,
            r#"{"op":"set","number":1,"field":"length","text":"31"}"#
        )
        .is_ok()
            || s.machine_tool_table_edit(
                &id,
                r#"{"op":"set","number":1,"field":"length_mm","text":"31"}"#
            )
            .is_ok()
    );
    let out = json_of(&s.machine_tool_table_outgoing_json());
    assert_eq!(out["table"]["tools"][0]["length_mm"], 31.0);
}

/// C26: a library tool placed keeps its link and a copy of its Default row; the same library tool again is
/// refused; a tool not in the library is refused.
#[test]
fn c26_a_library_tool_is_placed_once_with_a_copy_of_its_default_row() {
    let (mut s, id, second) = page();
    s.connector_tool_table_take(&id, &answer(&json!([])), true, CONNECTOR, 10);
    let add = format!(r#"{{"op":"add","toolId":"{FIRST}"}}"#);
    assert!(s.machine_tool_table_edit(&id, &add).is_ok());
    let out = json_of(&s.machine_tool_table_outgoing_json());
    assert_eq!(
        out["table"],
        json!({"format": 1, "tools": [{
            "number": 1, "name": "Flat 3.175 mm", "tool_id": FIRST,
            "feed_mm_min": 800.0, "plunge_mm_min": 300.0, "spindle_rpm": 12000, "step_down_mm": 1.0
        }]})
    );
    // the push of the stored table; the tool again is refused
    s.connector_tool_table_take(&id, &answer(&out["table"]["tools"]), true, CONNECTOR, 11);
    assert!(s.machine_tool_table_edit(&id, &add).is_err());
    assert!(
        s.machine_tool_table_edit(&id, r#"{"op":"add","toolId":"no-such-tool"}"#)
            .is_err()
    );
    // editing a library tool later does not change the table's rows
    let before = json_of(&s.machine_tool_table_view_json(&id))["rows"].clone();
    assert_eq!(s.edit_cnc_tool(&second, "diameter_mm", "8"), Ok(true));
    assert_eq!(
        json_of(&s.machine_tool_table_view_json(&id))["rows"],
        before
    );
}

/// C40: another machine's table does not number this page's job.
#[test]
fn c40_a_table_of_another_machine_does_not_apply() {
    let (mut s, _id, second) = page();
    let plain = text(&s);
    let other = s
        .duplicate_machine("generic-grbl-router", [9; 16], 3)
        .unwrap();
    s.set_machine_value(&other, "connector", "127.0.0.1:7448", 4)
        .unwrap();
    s.connector_tool_table_take(
        &other,
        &answer(&json!([{"number": 7, "name": "x", "tool_id": second}])),
        true,
        CONNECTOR,
        10,
    );
    assert_eq!(text(&s), plain);
}

/// C25: the pick writes the config with the config's base and no table write; a config without a changer
/// shows no pocket and cannot pick.
#[test]
fn c25_a_pocket_pick_is_one_config_write_and_no_table_write() {
    let (mut s, id, _) = page();
    let config: Value = json_of(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../curvyo-connector-core/tests/fixtures/machine_config/config_v1.json"
        ))
        .unwrap(),
    );
    let msg = json!({"type": "MachineConfig", "config": config, "base": "cfgbase"}).to_string();
    s.connector_config_take(&id, &msg, true, CONNECTOR, 10);
    s.machine_config_keep(&id, 10);
    s.connector_tool_table_take(
        &id,
        &answer(&json!([{"number": 1, "name": "A"}, {"number": 5, "name": "E"}])),
        true,
        CONNECTOR,
        11,
    );
    let view = json_of(&s.machine_tool_table_view_json(&id));
    assert_eq!(view["hasChanger"], true);
    assert_eq!(view["rows"][1]["pocketLabel"], "No pocket");
    assert_eq!(s.machine_tool_pocket_pick(&id, 5, 1), Ok(()));
    assert_eq!(
        s.machine_tool_table_outgoing_json(),
        "",
        "the table's file is not written"
    );
    let out = json_of(&s.machine_config_outgoing_json());
    assert_eq!(out["base"], "cfgbase");
    let pockets = &out["config"]["spindle"]["changer"]["pockets"];
    assert_eq!(pockets[1]["tool"], 5);
    assert_eq!(
        pockets[1]["at_mm"],
        config["spindle"]["changer"]["pockets"][1]["at_mm"]
    );
    assert_eq!(
        pockets[1]["pick_z_mm"],
        config["spindle"]["changer"]["pockets"][1]["pick_z_mm"]
    );
}

/// C38/C41: no tab where no connector address and no link; the project format is the one on main.
#[test]
fn c41_the_project_format_is_frozen_and_a_machine_without_a_connector_has_no_tab() {
    assert_eq!(CURRENT_FORMAT_VERSION, 110);
    let mut s = Session::new(4_100_002);
    s.add_page_of_kind(CNC, None).unwrap();
    let id = s.save_cnc_profile([1; 16], 1).unwrap();
    assert_eq!(s.machine_tool_table_view_json(&id), "null");
}

/// A page with the fixture config whose second pocket holds T9 (no row), rows T1, T5 in the table.
fn page_with_free_pocket() -> (Session, String, Value) {
    let (mut s, id, _) = page();
    let mut config: Value = json_of(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../curvyo-connector-core/tests/fixtures/machine_config/config_v1.json"
        ))
        .unwrap(),
    );
    config["spindle"]["changer"]["pockets"][1]["tool"] = json!(9);
    let msg = json!({"type": "MachineConfig", "config": config, "base": "cfgbase"}).to_string();
    s.connector_config_take(&id, &msg, true, CONNECTOR, 10);
    s.machine_config_keep(&id, 10);
    s.connector_tool_table_take(
        &id,
        &answer(&json!([{"number": 1, "name": "A"}, {"number": 5, "name": "E"}])),
        true,
        CONNECTOR,
        11,
    );
    (s, id, config)
}

/// C25: a row that sits in a pocket and is moved to a free one swaps the numbers: the old pocket takes the
/// free pocket's old number, nothing is doubled, positions stay.
#[test]
fn c25_moving_a_row_to_a_free_pocket_swaps_and_doubles_nothing() {
    let (mut s, id, config) = page_with_free_pocket();
    let view = json_of(&s.machine_tool_table_view_json(&id));
    assert_eq!(view["rows"][0]["pocketLabel"], "Pocket 1");
    assert_eq!(view["rows"][1]["pocketLabel"], "No pocket");
    assert_eq!(s.machine_tool_pocket_pick(&id, 1, 1), Ok(()));
    let out = json_of(&s.machine_config_outgoing_json());
    assert_eq!(out["base"], "cfgbase");
    let pockets = &out["config"]["spindle"]["changer"]["pockets"];
    assert_eq!(
        pockets[0]["tool"], 9,
        "the old pocket takes the free pocket's old number"
    );
    assert_eq!(pockets[1]["tool"], 1);
    for i in 0..2 {
        assert_eq!(
            pockets[i]["at_mm"],
            config["spindle"]["changer"]["pockets"][i]["at_mm"]
        );
    }
    assert_eq!(s.machine_tool_table_outgoing_json(), "");
}

/// C25: a pocket that holds another row's number cannot be picked, and nothing is written.
#[test]
fn c25_a_pocket_of_another_row_is_refused_and_nothing_is_written() {
    let (mut s, id, _) = page_with_free_pocket();
    let err = s.machine_tool_pocket_pick(&id, 5, 0).unwrap_err();
    assert_eq!(err, "Pocket 1 holds T1 A");
    assert_eq!(s.machine_config_outgoing_json(), "");
    assert_eq!(s.machine_tool_table_outgoing_json(), "");
}

/// C25: a stale config base is refused with the current config; the row keeps showing the stored pocket.
#[test]
fn c25_a_stale_config_base_leaves_the_stored_pocket_on_the_row() {
    let (mut s, id, config) = page_with_free_pocket();
    assert_eq!(s.machine_tool_pocket_pick(&id, 5, 1), Ok(()));
    let _ = s.machine_config_outgoing_json();
    let current = json!({"type": "MachineConfig", "config": config, "base": "b9"}).to_string();
    let changed =
        json!({"kind": "changed", "config": serde_json::from_str::<Value>(&current).unwrap()})
            .to_string();
    s.machine_config_answer(&id, &changed, 12);
    let _ = s.connector_config_take(&id, &current, true, CONNECTOR, 12);
    let view = json_of(&s.machine_tool_table_view_json(&id));
    assert_eq!(view["rows"][1]["pocketLabel"], "No pocket");
    assert_eq!(view["rows"][0]["pocketLabel"], "Pocket 1");
}
