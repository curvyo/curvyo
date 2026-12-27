//! Tests of the Outputs group and the air pump as an output (`specs/bkdk-canonical-machine-interface`
//! S2-C1, S2-C2, S2-C8, S2-C9, S2-C13 to S2-C15).
#![allow(clippy::unwrap_used)]

use machine_formats_core::laser::AirWord;
use serde_json::{Value, json};

use super::tests::{CONNECTOR, laser, message, take};
use crate::session::Session;

const ADDONS: &str = r#"[
  {"id":"air","kind":"air-pump","flow":true,"usable":true,"value":40},
  {"id":"relay","kind":"switch","flow":false,"usable":true}]"#;

/// A laser machine whose connector holds its section and reads config formats 1 and 2.
fn moved() -> (Session, String) {
    let (mut s, id) = laser();
    let config = serde_json::to_value(s.config_subject(&id).unwrap().values.config()).unwrap();
    take(&mut s, &id, Some(&config), true);
    s.machine_config_formats(&id, "[1,2]");
    (s, id)
}

/// The connector holds output 1 (the air pump on the hook `air`) and output 2 (a relay).
fn with_outputs(s: &mut Session, id: &str) {
    let mut config = json!({
        "format": 2,
        "laser": {"dialect": "laser-grbl", "air": {"output": {"output": 1, "default_flow_pct": 50}}},
        "outputs": [
            {"output": 1, "name": "Air pump", "kind": "analog", "target": {"hook": {"id": "air", "safe": 0}}},
            {"output": 2, "kind": "digital", "target": {"hook": {"id": "relay", "safe": 0}}},
            {"output": 3, "kind": "digital", "target": {"pin": {"number": 3}}}]
    });
    config["laser"]["header"] = json!([]);
    s.connector_config_take(id, &message(Some(&config), Some("b2")), true, CONNECTOR, 20);
}

/// The same outputs on a dialect that writes pin words.
fn with_hal_outputs(s: &mut Session, id: &str) {
    let config = json!({
        "format": 2,
        "laser": {"dialect": "laser-grblhal", "header": []},
        "outputs": [
            {"output": 1, "kind": "digital", "target": {"hook": {"id": "relay", "safe": 0}}},
            {"output": 2, "kind": "digital", "target": {"pin": {"number": 3}}}]
    });
    s.connector_config_take(id, &message(Some(&config), Some("h1")), true, CONNECTOR, 20);
}

fn group(s: &Session, id: &str, addons: &str, state: &str) -> Value {
    group_with_pins(s, id, addons, state, "")
}

fn group_with_pins(s: &Session, id: &str, addons: &str, state: &str, pins: &str) -> Value {
    serde_json::from_str(&s.machine_outputs_json(id, addons, state, pins)).unwrap()
}

fn outgoing(s: &mut Session) -> Value {
    serde_json::from_str(&s.machine_config_outgoing_json()).unwrap()
}

/// S2-C15: the Drive edit of a moved laser writes format 2 with the air as an output when the
/// connector reads it, and the format-1 air choice when it does not.
#[test]
fn s2_c15_an_air_pump_edit_writes_the_air_as_an_output() {
    let (mut s, id) = moved();
    s.set_machine_value(&id, "addon_add", "air", 2).unwrap();
    let out = outgoing(&mut s);
    assert_eq!(out["config"]["format"], 2);
    assert_eq!(out["config"]["laser"]["air"]["output"]["output"], 1);
    assert_eq!(out["config"]["outputs"][0]["target"]["hook"]["id"], "air");
    let (mut s, id) = laser();
    let config = serde_json::to_value(s.config_subject(&id).unwrap().values.config()).unwrap();
    take(&mut s, &id, Some(&config), true);
    s.machine_config_formats(&id, "[1]");
    s.set_machine_value(&id, "addon_add", "air", 2).unwrap();
    let out = outgoing(&mut s);
    assert_eq!(
        out["config"]["format"], 1,
        "a format-1 connector keeps format 1"
    );
    assert_eq!(out["config"]["laser"]["air"]["marker"]["hook"], "air");
}

/// S2-C15: a header edit of a machine whose air is an output leaves the air and the rows alone.
#[test]
fn s2_c15_another_row_keeps_the_air_output() {
    let (mut s, id) = moved();
    with_outputs(&mut s, &id);
    s.set_machine_value(&id, "program_header", "G21", 3)
        .unwrap();
    let out = outgoing(&mut s);
    assert_eq!(out["config"]["laser"]["header"], json!(["G21"]));
    assert_eq!(out["config"]["laser"]["air"]["output"]["output"], 1);
    assert_eq!(out["config"]["outputs"].as_array().unwrap().len(), 3);
}

/// S2-C8, S2-C9: the air output gives the app's writer its word and the export its warning.
#[test]
fn s2_c8_the_held_air_output_is_the_word_of_the_job() {
    let (mut s, id) = moved();
    assert_eq!(s.config_air_word(&id), Some(AirWord::None));
    with_outputs(&mut s, &id);
    assert_eq!(
        s.config_air_word(&id),
        Some(AirWord::Output {
            output: machine_formats_core::gcode::OutputNo::new(1).unwrap(),
            on_hook: true
        })
    );
    assert_eq!(s.config_air_output(&id), Some((1, true)));
}

/// S2-C14: the rows with their timing, their hand control and its causes.
#[test]
fn s2_c14_the_group_shows_the_rows_and_their_hand_control() {
    let (mut s, id) = moved();
    with_outputs(&mut s, &id);
    let v = group(&s, &id, ADDONS, "Idle");
    let rows = v["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        (
            rows[0]["name"].as_str(),
            rows[0]["control"].as_str(),
            rows[0]["value"].as_u64(),
            rows[0]["air"].as_bool()
        ),
        (Some("Air pump"), Some("level"), Some(40), Some(true))
    );
    assert_eq!(rows[1]["control"], "switch");
    assert_eq!(
        (rows[0]["shown"].as_str(), rows[1]["shown"].as_str()),
        (Some("40 %"), Some("Unknown")),
        "the words of the value come from the session"
    );
    assert_eq!(
        (rows[0]["title"].as_str(), rows[1]["title"].as_str()),
        (Some("Air pump"), Some("Output 2"))
    );
    assert_eq!(rows[1]["timing"], "Between moves");
    assert!(rows[1]["value"].is_null());
    assert_eq!(
        (rows[2]["control"].as_str(), rows[2]["timing"].as_str()),
        (Some("switch"), Some("With the motion")),
        "a pin has the hand switch too (S2b-C14)"
    );
    assert!(v["add_greyed"].is_null());
    let running = group(&s, &id, ADDONS, "Running");
    assert_eq!(running["rows"][1]["greyed"], "A job is running");
    assert_eq!(
        running["rows"][2]["greyed"], "laser-grbl writes no M64",
        "the dialect cause comes before the state's"
    );
    let none = r#"[{"id":"air","kind":"air-pump","flow":true,"usable":false,"cause":"missing"}]"#;
    let v = group(&s, &id, none, "Idle");
    assert_eq!(
        v["rows"][0]["greyed"],
        "Add-on air is not available (Hook missing)"
    );
    assert_eq!(v["rows"][1]["greyed"], "workshop-pi has no add-on relay");
    let failed = r#"[{"id":"air","kind":"air-pump","flow":true,"usable":false,"cause":"exit 1"}]"#;
    let v = group(&s, &id, failed, "Idle");
    assert_eq!(v["rows"][0]["failure"], "exit 1");
    assert!(v["rows"][0]["greyed"].is_null());
    s.machine_config_formats(&id, "[1]");
    assert_eq!(
        group(&s, &id, ADDONS, "Idle")["add_greyed"],
        "This machine needs a newer connector"
    );
}

/// `ux-notes.md` 7.5: the Pin cell of the add and edit line is greyed where the dialect writes no
/// pin words (laser-grbl), and not where it does (laser-grblhal).
#[test]
fn s2_c2_the_pin_cell_is_greyed_on_a_dialect_without_pin_words() {
    let (mut s, id) = moved();
    with_outputs(&mut s, &id);
    assert_eq!(
        group(&s, &id, ADDONS, "Idle")["pin_greyed"],
        "This controller has no M62 to M68"
    );
    with_hal_outputs(&mut s, &id);
    assert!(group(&s, &id, ADDONS, "Idle")["pin_greyed"].is_null());
}

/// S2-C14: add, edit and delete are one `SetMachineConfig` each with no History step, and the air
/// pump's row keeps its number, kind and target.
#[test]
fn s2_c14_add_edit_and_delete_write_the_outputs() {
    let (mut s, id) = moved();
    with_outputs(&mut s, &id);
    let history = s.machine_config_outgoing_json();
    assert_eq!(history, "");
    let add = json!({"op": "add", "entry": {"output": 4, "name": "Light", "kind": "digital",
        "target": {"hook": {"id": "light", "safe": 0}}}});
    s.machine_outputs_edit(&id, &add.to_string()).unwrap();
    let out = outgoing(&mut s);
    assert_eq!(out["config"]["outputs"].as_array().unwrap().len(), 4);
    assert_eq!(out["base"], "b2");
    assert_eq!(group(&s, &id, ADDONS, "Idle")["write"]["state"], "writing");
    // answers: stored then push
    let held = message(Some(&out["config"]), Some("b3"));
    let stored = json!({"kind": "stored", "config": serde_json::from_str::<Value>(&held).unwrap()})
        .to_string();
    s.machine_config_answer(&id, &stored, 21);
    s.connector_config_take(&id, &held, true, CONNECTOR, 22);
    let edit = json!({"op": "edit", "output": 1, "entry": {"output": 9, "name": "Pump", "kind": "digital",
        "target": {"pin": {"number": 1}}}});
    s.machine_outputs_edit(&id, &edit.to_string()).unwrap();
    let out = outgoing(&mut s);
    let air = &out["config"]["outputs"][0];
    assert_eq!(
        (
            air["output"].as_u64(),
            air["name"].as_str(),
            air["kind"].as_str()
        ),
        (Some(1), Some("Pump"), Some("analog"))
    );
    assert!(air["target"]["hook"].is_object(), "{air}");
    assert_ne!(s.machine_config_write_json(&id), "");
}

/// S2-C2, S2-C14: the air pump's row cannot be deleted, a member and a format-1 connector edit
/// nothing, and a config the connector would refuse is refused here with the field's path.
#[test]
fn s2_c2_refusals_of_an_outputs_edit() {
    let (mut s, id) = moved();
    with_outputs(&mut s, &id);
    let delete = |n: u16| json!({"op": "delete", "output": n}).to_string();
    assert!(s.machine_outputs_edit(&id, &delete(1)).is_err());
    assert_eq!(s.machine_config_outgoing_json(), "");
    let twice = json!({"op": "add", "entry": {"output": 2, "kind": "digital", "target": {"pin": {"number": 5}}}});
    let words = s.machine_outputs_edit(&id, &twice.to_string()).unwrap_err();
    assert!(words.contains("outputs[3].output"), "{words}");
    assert_eq!(s.machine_config_outgoing_json(), "");
    s.machine_outputs_edit(&id, &delete(2)).unwrap();
    let _ = s.machine_config_outgoing_json();
    let (mut member, mid) = moved();
    with_outputs(&mut member, &mid);
    let cfg = serde_json::to_value(member.config_subject(&mid).unwrap().values.config()).unwrap();
    member.connector_config_take(&mid, &message(Some(&cfg), Some("b3")), false, CONNECTOR, 30);
    assert_eq!(
        member.machine_outputs_edit(&mid, &delete(2)).unwrap_err(),
        "This app is a member"
    );
    member.machine_config_formats(&mid, "[1]");
    assert!(member.machine_outputs_edit(&mid, &delete(2)).is_err());
}

/// S2-C15: Move of a laser machine with an air pump writes format 2 with the air as an output
/// when the connector reads it, next to the section of the other mode.
#[test]
fn s2_c15_move_writes_the_air_as_an_output() {
    let (mut s, id) = laser();
    s.set_machine_value(&id, "addon_add", "air", 2).unwrap();
    let held = json!({"format": 1, "spindle": {"dialect": "mill-grbl"}});
    take(&mut s, &id, Some(&held), true);
    s.machine_config_formats(&id, "[1,2]");
    let plan: Value = serde_json::from_str(&s.machine_config_move(&id).unwrap()).unwrap();
    assert_eq!(plan["config"]["format"], 2);
    assert_eq!(plan["config"]["laser"]["air"]["output"]["output"], 1);
    assert_eq!(plan["config"]["spindle"]["dialect"], "mill-grbl");
    assert_eq!(plan["base"], "b1");
}

/// S2-C14 (ux-notes 7.4): digital means On/Off; analog on a flow add-on, or while the add-ons are
/// unknown, means a level.
#[test]
fn s2_c14_the_control_follows_the_kind_of_the_output() {
    let (mut s, id) = moved();
    with_outputs(&mut s, &id);
    let unknown = group(&s, &id, "", "Idle");
    assert_eq!(
        unknown["rows"][0]["control"], "level",
        "the air pump while Addons is no list"
    );
    assert_eq!(unknown["rows"][1]["control"], "switch");
    let on_off_air = r#"[{"id":"air","kind":"switch","flow":false,"usable":true},
        {"id":"relay","kind":"air-pump","flow":true,"usable":true}]"#;
    let v = group(&s, &id, on_off_air, "Idle");
    assert_eq!(
        v["rows"][0]["control"], "switch",
        "analog on an add-on without flow"
    );
    assert_eq!(
        v["rows"][1]["control"], "switch",
        "digital on a flow add-on"
    );
}

/// S2-C14 (ux-notes 7.5): every refusal of an edit has its words, a write on its way included.
#[test]
fn s2_c14_every_refused_edit_says_why() {
    let (mut s, id) = moved();
    with_outputs(&mut s, &id);
    let delete = |n: u16| json!({"op": "delete", "output": n}).to_string();
    assert_eq!(
        s.machine_outputs_edit(&id, &delete(9)).unwrap_err(),
        "Output 9 is not in the setup"
    );
    s.machine_outputs_edit(&id, &delete(2)).unwrap();
    assert_eq!(
        s.machine_outputs_edit(&id, &delete(3)).unwrap_err(),
        "Saving another change"
    );
}

/// S2-C14 (ux-notes 7.2): Add, Edit and Delete grey in place with the words their refusal has, a
/// write on its way included, and not before.
#[test]
fn s2_c14_add_edit_and_delete_are_greyed_with_the_causes_of_their_refusals() {
    let (mut s, id) = moved();
    with_outputs(&mut s, &id);
    let v = group(&s, &id, ADDONS, "Idle");
    assert!(
        v["add_greyed"].is_null() && v["edit_greyed"].is_null(),
        "{v}"
    );
    let delete = json!({"op": "delete", "output": 2}).to_string();
    s.machine_outputs_edit(&id, &delete).unwrap();
    let v = group(&s, &id, ADDONS, "Idle");
    assert_eq!(v["add_greyed"], "Saving another change");
    assert_eq!(v["edit_greyed"], "Saving another change");
}

/// S2b-C14 (ux-notes 11.5): the hand switch is greyed by the machine's state in the Machine
/// controls' words; a paused or ready job greys nothing, and "A job is ready to start" is gone.
#[test]
fn s2b_c14_the_state_causes_of_the_hand_switch() {
    let (mut s, id) = moved();
    with_hal_outputs(&mut s, &id);
    for (state, cause) in [
        ("Running", "A job is running"),
        ("Homing", "Homing"),
        ("Jogging", "Jogging"),
        ("Framing", "Framing"),
        ("Focusing", "Focus point"),
        ("Pulsing", "Pulse"),
        ("Alarm", "Alarm"),
        ("Resuming", "Resuming"),
    ] {
        let v = group(&s, &id, ADDONS, state);
        assert_eq!(v["rows"][0]["greyed"], cause, "hook in {state}");
        assert_eq!(v["rows"][1]["greyed"], cause, "pin in {state}");
    }
    for state in ["Idle", "Receiving", "Ready", "Done", "Paused"] {
        let v = group(&s, &id, ADDONS, state);
        assert!(v["rows"][0]["greyed"].is_null(), "hook in {state}");
        assert!(v["rows"][1]["greyed"].is_null(), "pin in {state}");
    }
}

/// S2b-C13, S2b-C14: a pin row's value is the connector's readout of `Addons.pins`, unknown
/// without it, and the level field follows an analog pin.
#[test]
fn s2b_c14_a_pin_row_shows_the_connectors_readout() {
    let (mut s, id) = moved();
    with_outputs(&mut s, &id);
    let unknown = group(&s, &id, ADDONS, "Idle");
    assert!(unknown["rows"][2]["value"].is_null());
    let pins = r#"[{"output":3,"value":100}]"#;
    let v = group_with_pins(&s, &id, ADDONS, "Paused", pins);
    assert_eq!(v["rows"][2]["value"], 100);
    assert!(
        v["rows"][1]["value"].is_null(),
        "the hook's value is its own"
    );
    let config = json!({
        "format": 2,
        "laser": {"dialect": "laser-grbl", "header": []},
        "outputs": [{"output": 4, "kind": "analog", "target": {"pin": {"number": 4}}}]
    });
    s.connector_config_take(
        &id,
        &message(Some(&config), Some("b3")),
        true,
        CONNECTOR,
        20,
    );
    let v = group_with_pins(&s, &id, ADDONS, "Idle", r#"[{"output":4,"value":70}]"#);
    assert_eq!(v["rows"][0]["control"], "level");
    assert_eq!(v["rows"][0]["value"], 70);
}

/// S2b-C14 (ux-notes 11.5): a pin on a dialect without pin words says so in the connector's
/// words; the hand words are `M64` and, analog, `M68`.
#[test]
fn s2b_c14_a_pin_on_a_dialect_without_pin_words_is_greyed_with_the_words() {
    let (mut s, id) = moved();
    with_outputs(&mut s, &id);
    let v = group(&s, &id, ADDONS, "Idle");
    assert_eq!(v["rows"][2]["greyed"], "laser-grbl writes no M64");
    let config = json!({
        "format": 2,
        "laser": {"dialect": "laser-grblhal", "header": []},
        "outputs": [{"output": 3, "kind": "digital", "target": {"pin": {"number": 3}}}]
    });
    s.connector_config_take(
        &id,
        &message(Some(&config), Some("b4")),
        true,
        CONNECTOR,
        20,
    );
    assert!(group(&s, &id, ADDONS, "Idle")["rows"][0]["greyed"].is_null());
}
