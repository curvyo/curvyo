//! `specs/bkdk-canonical-machine-interface` S2b-C1, S2b-C3 to S2b-C6 on a laser page: the Output
//! row from the connector's config, the step "Edit output", the bytes Export and Send write for an
//! operation's output, and the refusals with the operation named.

use curvyo_connector_core::canonical::Family;
use curvyo_document_core::NodeId;
use serde_json::{Value, json};

use super::send_tests::paired_page;
use super::{rows, undo_label, view};
use crate::session::Session;
use crate::session::connector_stand_in::connector_takes_with;

const CONNECTOR: &str = "workshop-pi";

/// The connector's outputs: a relay on a hook (1), a level add-on on a hook (2), a light on pin 3
/// (3, digital) and a spindle-like level on pin 4 (analog).
fn outputs() -> Value {
    json!([
        {"output": 1, "name": "Relay", "kind": "digital", "target": {"hook": {"id": "relay", "safe": 0}}},
        {"output": 2, "kind": "analog", "target": {"hook": {"id": "dimmer", "safe": 0}}},
        {"output": 3, "name": "Light", "kind": "digital", "target": {"pin": {"number": 3}}},
        {"output": 4, "kind": "analog", "target": {"pin": {"number": 4}}}
    ])
}

fn profile_id(s: &Session) -> String {
    view(s)["send"]["profile_id"].as_str().unwrap().to_owned()
}

pub(super) fn config_of(s: &Session, id: &str, with_outputs: bool) -> Value {
    let values = s
        .manufacturing
        .machine
        .profiles
        .find(id)
        .unwrap()
        .values
        .clone();
    let mut config = serde_json::to_value(curvyo_laser_core::config_from_profile(&values)).unwrap();
    if with_outputs {
        config["format"] = json!(2);
        config["outputs"] = outputs();
    }
    config
}

pub(super) fn tell(s: &mut Session, id: &str, config: &Value) {
    let message = json!({ "type": "MachineConfig", "config": config, "base": "b1" }).to_string();
    s.connector_config_take(id, &message, true, CONNECTOR, 10);
}

/// A paired laser page whose connector holds its config with the four outputs; the Cut and the
/// machine's id. `key` is the machine's output format (`grbl` or `grblhal`).
pub(super) fn page_on(key: &str) -> (Session, NodeId, String) {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    if key != "grbl" {
        assert_eq!(s.set_machine_value(&id, "output", key, 3), Ok(None));
        assert!(s.follow_machine());
    }
    let config = config_of(&s, &id, true);
    tell(&mut s, &id, &config);
    let op = s.active_operations().unwrap().operations[0].id;
    (s, op, id)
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

fn golden(name: &str, actual: &[u8]) {
    let path = format!(
        "{}/tests/fixtures/operation_outputs/{name}.nc",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("CURVYO_WRITE_GOLDENS").is_some() {
        std::fs::write(&path, actual).unwrap();
    }
    let expected = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(
        String::from_utf8_lossy(actual),
        String::from_utf8_lossy(&expected),
        "golden {name}"
    );
}

fn lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn send_text(s: &mut Session) -> String {
    let sent = s.send_job().expect("sent");
    String::from_utf8(sent.bytes).unwrap()
}

/// S2b-C1: the row lists the config's outputs after None, shows the pick and its value, and each
/// pick is one step "Edit output"; None removes the key; a level outside 0 to 100 is refused.
#[test]
fn s2b_c1_the_row_picks_an_output_in_one_step_and_none_removes_it() {
    let (mut s, op, _) = page_on("grbl");
    let row = settings(&mut s, op)["machine_output"].clone();
    assert_eq!(row["label"], "Output: None");
    assert_eq!(row["selected"], Value::Null);
    assert_eq!(row["value"], json!({"kind": "none"}));
    let choices = row["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 4);
    assert_eq!(
        (choices[0]["name"].as_str(), choices[0]["detail"].as_str()),
        (Some("Relay"), Some("Hook relay"))
    );
    assert_eq!(choices[1]["name"], "Output 2", "no name: the number");
    // an output Send would refuse stays pickable, its detail says why
    assert_eq!(choices[2]["detail"], "Pin 3 · laser-grbl writes no M62");
    assert_eq!(choices[3]["detail"], "Pin 4 · laser-grbl writes no M67");

    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    assert_eq!(undo_label(&mut s), "Edit output");
    let row = settings(&mut s, op)["machine_output"].clone();
    assert_eq!(row["label"], "Output: Relay");
    assert_eq!(row["value"], json!({"kind": "on"}));
    assert_eq!(
        s.set_operation_machine_output(op, 1),
        Ok(false),
        "the same pick"
    );

    // an analog output is switched to 100 % at the pick, then typed
    assert_eq!(s.set_operation_machine_output(op, 2), Ok(true));
    assert_eq!(
        settings(&mut s, op)["machine_output"]["value"],
        json!({"kind": "level", "pct": 100})
    );
    assert_eq!(s.set_operation_machine_output_level(op, "40"), Ok(true));
    assert_eq!(undo_label(&mut s), "Edit output");
    assert_eq!(
        settings(&mut s, op)["machine_output"]["value"],
        json!({"kind": "level", "pct": 40})
    );
    assert_eq!(
        s.set_operation_machine_output_level(op, "101"),
        Err("0 to 100".to_owned())
    );
    assert_eq!(
        s.set_operation_machine_output_level(op, "x"),
        Err("0 to 100".to_owned())
    );
    assert!(
        s.set_operation_machine_output(op, 9).is_err(),
        "not in the setup"
    );

    // Undo and Redo move the pick in place
    assert!(s.undo().changed);
    assert_eq!(
        settings(&mut s, op)["machine_output"]["value"],
        json!({"kind": "level", "pct": 100})
    );
    assert!(s.redo().changed);
    assert_eq!(settings(&mut s, op)["machine_output"]["value"]["pct"], 40);

    assert_eq!(s.set_operation_machine_output(op, 0), Ok(true));
    assert_eq!(
        settings(&mut s, op)["machine_output"]["label"],
        "Output: None"
    );
    assert_eq!(s.set_operation_machine_output(op, 0), Ok(false));
    let kept = s.active_operations().unwrap().operations[0]
        .settings
        .clone()
        .unwrap_or_default();
    assert!(
        kept.get("machine_output").is_none(),
        "None removes the key: {kept:?}"
    );
}

/// S2b-C1, UX 11.3: a stored output the config lacks reads "· missing"; with no config held it
/// shows its number alone; a machine with no output and none stored shows no row.
#[test]
fn s2b_c1_a_missing_output_shows_its_number_and_a_machine_without_outputs_no_row() {
    let (mut s, op, id) = page_on("grbl");
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    // the connector now holds output 1 only under another number
    let mut config = config_of(&s, &id, true);
    config["outputs"] =
        json!([{"output": 2, "kind": "digital", "target": {"hook": {"id": "relay", "safe": 0}}}]);
    tell(&mut s, &id, &config);
    let row = settings(&mut s, op)["machine_output"].clone();
    assert_eq!(row["label"], "Output: Output 1 · missing");
    assert_eq!(row["missing"], true);
    assert_eq!(
        row["stored"],
        json!({"name": "Output 1", "detail": "Missing"})
    );
    assert_eq!(row["value"], json!({"kind": "none"}));
    // not connected: the number only
    s.connector_config_lost(&id, 0);
    let row = settings(&mut s, op)["machine_output"].clone();
    assert_eq!(row["label"], "Output: Output 1");
    assert_eq!(row["missing"], false);
    assert_eq!(
        row["stored"],
        json!({"name": "Output 1", "detail": "Not connected"})
    );
    // picking None takes the row away on a machine with no output
    assert_eq!(s.set_operation_machine_output(op, 0), Ok(true));
    assert!(settings(&mut s, op).get("machine_output").is_none());
}

/// S2b-C1: no row without a config, and none on a plotter or an embroidery page.
#[test]
fn s2b_c1_no_row_without_a_config() {
    let (mut s, _) = paired_page();
    let op = s.active_operations().unwrap().operations[0].id;
    assert!(settings(&mut s, op).get("machine_output").is_none());
    assert_eq!(s.operation_machine_output_row(op), None);
}

/// S2b-C3: an operation's hook output on a laser job is the connector's translation of the
/// canonical text, byte for byte what Export writes; a golden fixes the bytes.
#[test]
fn s2b_c3_a_hook_output_is_written_around_the_operations_moves() {
    let (mut s, op, id) = page_on("grbl");
    let before = s.export_job("/a/b.curvyo").unwrap().bytes;
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    let exported = s.export_job("/a/b.curvyo").unwrap();
    assert_ne!(exported.bytes, before);
    golden("laser_hook_digital", &exported.bytes);
    let text = lines(&exported.bytes);
    let on = text
        .iter()
        .position(|l| l == "(curvyo addon relay 100)")
        .unwrap();
    let off = text
        .iter()
        .position(|l| l == "(curvyo addon relay 0)")
        .unwrap();
    let first_burn = text.iter().position(|l| l.starts_with("G1 ")).unwrap();
    assert!(on < first_burn && first_burn < off, "{text:?}");

    // the connector's translation of what Send hands over is the Export, byte for byte
    let sent = s.send_job().unwrap();
    assert!(String::from_utf8_lossy(&sent.bytes).contains("M64 P1"));
    let config: machine_formats_core::gcode::MachineConfig =
        serde_json::from_value(config_of(&s, &id, true)).unwrap();
    let max = s
        .manufacturing
        .machine
        .profiles
        .find(&id)
        .unwrap()
        .values
        .max_power
        .get();
    let held = connector_takes_with(
        &sent,
        Some(config),
        Family::Grbl,
        u32::from(max),
        vec![("relay".to_owned(), false)],
    );
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(held.text.as_bytes(), exported.bytes.as_slice());
}

/// S2b-C3: the analog hook writes its level; a pin on grblHAL writes the words queued with the
/// motion (`M62 P3`), the analog pin `M67 E4 Q<level>`.
#[test]
fn s2b_c3_an_analog_hook_and_a_pin_on_grblhal() {
    let (mut s, op, _) = page_on("grbl");
    assert_eq!(s.set_operation_machine_output(op, 2), Ok(true));
    assert_eq!(s.set_operation_machine_output_level(op, "40"), Ok(true));
    let exported = s.export_job("/a/b.curvyo").unwrap().bytes;
    golden("laser_hook_analog", &exported);
    assert!(lines(&exported).contains(&"(curvyo addon dimmer 40)".to_owned()));

    let (mut s, op, _) = page_on("grblhal");
    assert_eq!(s.set_operation_machine_output(op, 3), Ok(true));
    let exported = s.export_job("/a/b.curvyo").unwrap().bytes;
    golden("laser_pin_digital", &exported);
    let text = lines(&exported);
    assert!(text.iter().any(|l| l.contains("M62 P3")), "{text:?}");
    assert!(text.iter().any(|l| l.contains("M63 P3")), "{text:?}");
    assert_eq!(s.set_operation_machine_output(op, 4), Ok(true));
    assert_eq!(s.set_operation_machine_output_level(op, "70"), Ok(true));
    let exported = s.export_job("/a/b.curvyo").unwrap().bytes;
    golden("laser_pin_analog", &exported);
    assert!(lines(&exported).iter().any(|l| l.contains("M67 E4 Q70")));
}

/// S2b-C3 and S2b-C16: a job whose operations name no output exports the bytes it did before, also
/// on a machine whose connector holds outputs.
#[test]
fn s2b_c3_a_job_without_an_output_exports_byte_for_byte_as_before() {
    let (mut s, _) = paired_page();
    let id = profile_id(&s);
    let plain = s.export_job("/a/b.curvyo").unwrap().bytes;
    let config = config_of(&s, &id, true);
    tell(&mut s, &id, &config);
    assert_eq!(s.export_job("/a/b.curvyo").unwrap().bytes, plain);
}

/// S2b-C4: a pin where the dialect writes none is refused at Send and Export, the operation named
/// and the words the crate's own; the pick's detail says the same.
#[test]
fn s2b_c4_a_pin_on_a_dialect_without_pin_words_is_refused_with_the_operation_named() {
    let (mut s, op, _) = page_on("grbl");
    assert_eq!(s.set_operation_machine_output(op, 3), Ok(true));
    let said = "Operation Cut 1: output 3 is a pin and laser-grbl writes no M62";
    assert!(s.export_job("/a/b.curvyo").is_none());
    assert!(s.send_job().is_none());
    let v = view(&s);
    assert_eq!(v["export"]["enabled"], false);
    assert_eq!(v["export"]["tooltip"], said);
    assert_eq!(v["send"]["enabled"], false);
    assert_eq!(v["send"]["text"], said);
    assert!(
        v["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["text"] == said),
        "{v}"
    );
    // taking the output back lifts it
    assert_eq!(s.set_operation_machine_output(op, 0), Ok(true));
    assert!(s.export_job("/a/b.curvyo").is_some());
}

/// S2b-C4 (the crate's words stay the oracle): the pick's detail for a pin is the translation's
/// own refusal without its "Line n: " lead.
#[test]
fn s2b_c4_the_picks_detail_is_the_translations_own_refusal() {
    let (mut s, op, _) = page_on("grbl");
    let detail = settings(&mut s, op)["machine_output"]["choices"][2]["detail"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(s.set_operation_machine_output(op, 3), Ok(true));
    let refusal = view(&s)["export"]["tooltip"].as_str().unwrap().to_owned();
    assert!(
        refusal.ends_with(detail.strip_prefix("Pin 3 · ").unwrap()),
        "{refusal} / {detail}"
    );
}

/// S2b-C5: an output the connector's config lacks is refused by name; so is every output while no
/// config is held (Export offline), and the row says so.
#[test]
fn s2b_c5_an_output_the_machine_lacks_is_refused_by_name() {
    let (mut s, op, id) = page_on("grbl");
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    let mut config = config_of(&s, &id, true);
    config["outputs"] =
        json!([{"output": 2, "kind": "digital", "target": {"hook": {"id": "relay", "safe": 0}}}]);
    tell(&mut s, &id, &config);
    let said = "Operation Cut 1 switches output 1, which this machine does not have";
    assert!(s.export_job("/a/b.curvyo").is_none());
    assert!(s.send_job().is_none());
    assert_eq!(view(&s)["send"]["text"], said);
    // offline: the same
    s.connector_config_lost(&id, 0);
    assert!(s.export_job("/a/b.curvyo").is_none());
    assert_eq!(view(&s)["export"]["tooltip"], said);
}

/// S2b-C6: a hook the connector announced unusable refuses Send with the operation named and
/// leaves Export, which warns; a hook it did not announce says so by the connector's name.
#[test]
fn s2b_c6_a_hook_that_is_not_there_refuses_send_and_only_warns_at_export() {
    let (mut s, op, _) = page_on("grbl");
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    s.set_connector_addons(
        &json!([{"id": "relay", "kind": "switch", "flow": false, "usable": false, "cause": "missing"}])
            .to_string(),
    );
    let said = "Operation Cut 1: output 1: add-on relay is not available (Hook missing)";
    assert!(s.send_job().is_none());
    assert_eq!(view(&s)["send"]["text"], said);
    assert!(
        s.export_job("/a/b.curvyo").is_some(),
        "Export is not blocked"
    );
    let checks: Vec<Value> = view(&s)["checks"].as_array().unwrap().clone();
    let warn = checks.iter().find(|c| c["text"] == said).expect("warned");
    assert_eq!(warn["severity"], "warn");
    assert!(
        checks
            .iter()
            .any(|c| c["text"] == "Output 1 runs on a connector hook: a controller that is not a Curvyo connector ignores it")
    );

    s.set_connector_addons("[]");
    assert!(s.send_job().is_none());
    assert_eq!(
        view(&s)["send"]["text"],
        "Operation Cut 1: output 1: workshop-pi has no add-on relay"
    );

    s.set_connector_addons(
        &json!([{"id": "relay", "kind": "switch", "flow": false, "usable": true}]).to_string(),
    );
    assert!(send_text(&mut s).contains("M64 P1"));
}
