//! `specs/qg91-machine-heads` slice 4 in a laser page: the Machines tab's Air pump and its steps,
//! the operation's Air flow field, the two Output checks, what Send writes for the connector's
//! answer, and the two checks that tie the laser writer to the connector core (the id table and
//! the marker round trip; adrs H13, H15). Criteria 34 to 36, 39, 41, 42.

use curvyo_connector_core::addon::{MarkerRead, is_addon_id, read_marker};
use curvyo_document_core::NodeId;
use curvyo_laser_core::{
    HookAddonId, MachineProfile, new_profile_id, record_file_name, write_record,
};
use serde_json::{Value, json};

use super::{cut, laser_with_square, rows, undo_label, view};
use crate::session::Session;

const ADDRESS: &str = "192.168.1.20:7447";

/// A laser page with a square and a Cut on the maker's machine "Pump laser" with a connector,
/// paired, and an Air pump added on the hook "air"; the machine's id.
pub(super) fn pump_page_with_id() -> (Session, NodeId, String) {
    pump_page()
}

fn pump_page() -> (Session, NodeId, String) {
    let (mut s, square) = laser_with_square();
    let op = cut(&mut s, &[square]);
    let mut profile = MachineProfile::generic_laser();
    profile.id = new_profile_id([7; 16]);
    profile.modified = 1_000;
    profile.values.name = "Pump laser".to_owned();
    profile.connection.connector_address = ADDRESS.to_owned();
    s.load_machine_profiles(&[(record_file_name(&profile.id), write_record(&profile))]);
    assert!(s.pick_machine_profile(&profile.id));
    assert_eq!(
        s.set_machine_value(&profile.id, "addon_add", "air", 2),
        Ok(None)
    );
    assert!(s.follow_machine());
    s.set_send_link("paired");
    (s, op, profile.id)
}

/// [`pump_page`] with the Air pump's drive and the machine's output format set to `[drive,
/// output]`; the page and the machine's id.
pub(super) fn pump_page_on(set: &[&str; 2]) -> (Session, String) {
    let (mut s, _, id) = pump_page();
    assert_eq!(s.set_machine_value(&id, "addon.drive", set[0], 3), Ok(None));
    assert_eq!(s.set_machine_value(&id, "output", set[1], 4), Ok(None));
    assert!(s.follow_machine());
    (s, id)
}

fn machine_row(s: &Session, id: &str) -> Value {
    let view = serde_json::to_value(s.machines_view()).unwrap();
    view["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|section| section["rows"].as_array().unwrap().clone())
        .find(|row| row["id"] == id)
        .unwrap()
}

fn settings(s: &mut Session, op: NodeId) -> Value {
    s.unfold_operation_row(op);
    rows(s)["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == serde_json::to_value(op).unwrap())
        .unwrap()["settings"]
        .clone()
}

fn check_texts(s: &Session) -> Vec<String> {
    view(s)["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["text"].as_str().map(str::to_owned))
        .collect()
}

fn addon_lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("M67") || l.starts_with("G4") || l.starts_with("(curvyo"))
        .map(str::to_owned)
        .collect()
}

/// Criteria 34, 35: a maker's laser has an Add-ons section; Add-on adds the Air pump on the hook,
/// 100 %, one step "Add air pump"; edits are "Edit air pump"; a second one is refused; a built-in
/// has no section.
#[test]
fn c34_c35_the_air_pump_in_the_machines_tab() {
    let (mut s, _, id) = pump_page();
    let row = machine_row(&s, &id);
    assert_eq!(
        row["addons"]["air_pump"],
        json!({"drive": "hook", "default_flow": "100", "output": "0", "hook": "air"})
    );
    assert_eq!(s.set_machine_value(&id, "addon.delete", "", 3), Ok(None));
    assert_eq!(undo_label(&mut s), "Delete air pump");
    assert_eq!(s.set_machine_value(&id, "addon_add", "air", 3), Ok(None));
    assert_eq!(undo_label(&mut s), "Add air pump");
    assert_eq!(
        s.set_machine_value(&id, "addon.flow", "101", 3),
        Err("Default flow is 0 to 100 %.".to_owned())
    );
    assert_eq!(
        s.set_machine_value(&id, "addon.drive", "controller", 3),
        Ok(None)
    );
    assert_eq!(undo_label(&mut s), "Edit air pump");
    assert!(s.set_machine_value(&id, "addon_add", "", 3).is_err());
    assert!(machine_row(&s, "generic-laser").get("addons").is_none());
}

/// Criterion 36: the Air flow field shows while the copy has an Air pump; empty is the default;
/// a typed flow is one step "Edit air flow"; an empty entry returns to the default; out of range
/// is the chip.
#[test]
fn c36_the_air_flow_field_of_an_operation() {
    let (mut s, op, id) = pump_page();
    assert_eq!(
        settings(&mut s, op)["air_flow"],
        json!({"value": null, "default": 100})
    );
    assert_eq!(s.set_operation_air_flow(op, "40"), Ok(true));
    assert_eq!(undo_label(&mut s), "Edit air flow");
    assert_eq!(settings(&mut s, op)["air_flow"]["value"], 40);
    assert_eq!(
        s.set_operation_air_flow(op, "101"),
        Err("Air flow is 0 to 100 %.".to_owned())
    );
    assert_eq!(s.set_operation_air_flow(op, ""), Ok(true));
    assert_eq!(settings(&mut s, op)["air_flow"]["value"], Value::Null);
    assert_eq!(s.set_machine_value(&id, "addon.delete", "", 4), Ok(None));
    assert!(s.follow_machine());
    assert!(
        settings(&mut s, op).get("air_flow").is_none(),
        "hidden without a pump"
    );
}

/// Criteria 39, 42: Controller on GRBL warns "needs grblHAL"; Connector hook warns once the
/// connector's answer lacks the id or the connector predates add-ons; no line while no answer is
/// known. Neither blocks Send.
#[test]
fn c39_c42_the_output_checks_of_the_air_pump() {
    let (mut s, _, id) = pump_page();
    assert!(
        !check_texts(&s).iter().any(|t| t.contains("hook")),
        "no answer yet"
    );
    s.set_connector_addons("[]");
    assert!(
        check_texts(&s).contains(
            &"Air pump hook is not available on the connector: no air flow set.".to_owned()
        )
    );
    s.set_connector_addons("predates");
    assert!(
        check_texts(&s)
            .iter()
            .any(|t| t.starts_with("Air pump hook"))
    );
    assert_eq!(view(&s)["send"]["enabled"], true, "never blocks");
    assert_eq!(
        s.set_machine_value(&id, "addon.drive", "controller", 3),
        Ok(None)
    );
    assert!(s.follow_machine());
    assert!(
        check_texts(&s).contains(&"Analog air flow needs grblHAL: no flow written.".to_owned())
    );
    assert_eq!(s.set_machine_value(&id, "output", "grblhal", 3), Ok(None));
    assert!(s.follow_machine());
    assert!(!check_texts(&s).iter().any(|t| t.starts_with("Analog")));
}

/// Criteria 41, 42: Export writes the markers whenever the drive is Connector hook; Send writes
/// them only for a hook the connector announced as usable, 0/100 for an on/off one, none
/// otherwise.
#[test]
fn c41_c42_send_writes_markers_only_for_an_announced_hook() {
    let (mut s, op, _) = pump_page();
    assert_eq!(s.set_operation_air_flow(op, "40"), Ok(true));
    let exported = s.export_job("").unwrap().bytes;
    assert_eq!(addon_lines(&exported), ["G4 P0", "(curvyo addon air 40)"]);
    s.set_connector_addons("");
    assert_eq!(
        addon_lines(&s.send_job().unwrap().bytes),
        Vec::<String>::new()
    );
    s.send_job_failed(0);
    let entry = |flow: bool, usable: bool| {
        json!([{"id": "air", "kind": "air-pump", "flow": flow, "usable": usable}]).to_string()
    };
    s.set_connector_addons(&entry(true, false));
    let unusable = s.send_job().unwrap();
    assert_eq!(addon_lines(&unusable.bytes), Vec::<String>::new());
    s.send_job_failed(unusable.token);
    s.set_connector_addons(&entry(false, true));
    let on_off = s.send_job().unwrap();
    assert_eq!(
        addon_lines(&on_off.bytes),
        ["G4 P0", "(curvyo addon air 100)"]
    );
    s.send_job_failed(on_off.token);
    s.set_connector_addons(&entry(true, true));
    assert_eq!(
        addon_lines(&s.send_job().unwrap().bytes),
        ["G4 P0", "(curvyo addon air 40)"]
    );
}

/// Adrs H13: the laser's add-on id and the connector core's accept and refuse the same table.
#[test]
fn h13_both_id_checks_agree() {
    let long = "a".repeat(32);
    let too_long = "a".repeat(33);
    for id in [
        "air",
        "a",
        "pump-2",
        "0",
        long.as_str(),
        "",
        "Air",
        "a/b",
        "..",
        "a.b",
        "a b",
        too_long.as_str(),
        "ä",
    ] {
        assert_eq!(HookAddonId::parse(id).is_some(), is_addon_id(id), "{id:?}");
    }
}

/// Adrs H15: every marker the laser writer emits parses in the connector core's strict grammar.
#[test]
fn h15_the_writers_markers_parse_in_the_core() {
    let (mut s, op, _) = pump_page();
    assert_eq!(s.set_operation_air_flow(op, "0"), Ok(true));
    let bytes = s.export_job("").unwrap().bytes;
    let text = String::from_utf8(bytes).unwrap();
    let markers: Vec<&str> = text.lines().filter(|l| l.starts_with('(')).collect();
    assert_eq!(markers.len(), 1);
    for line in markers {
        assert_eq!(
            read_marker(line),
            MarkerRead::Marker {
                id: "air".to_owned(),
                value: 0
            },
            "{line}"
        );
    }
}
