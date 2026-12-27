//! `specs/bkdk-canonical-machine-interface` S2b-C1, S2b-C3 to S2b-C5 on a CNC page: the Output row,
//! the bytes Export writes for a mill operation's output and the refusals with the operation
//! named.

use curvyo_connector_core::canonical::Family;
use curvyo_document_core::NodeId;
use serde_json::{Value, json};

use super::super::Session;
use super::super::connector_stand_in::connector_takes_with;
use super::slice7_tests::own_page;

const CONNECTOR: &str = "workshop-pi";

fn outputs() -> Value {
    json!([
        {"output": 1, "name": "Relay", "kind": "digital", "target": {"hook": {"id": "relay", "safe": 0}}},
        {"output": 3, "name": "Light", "kind": "digital", "target": {"pin": {"number": 3}}}
    ])
}

fn config_of(s: &Session, id: &str) -> Value {
    let values = s.manufacturing.cnc.find(id).unwrap().values.clone();
    let mut config = serde_json::to_value(curvyo_cnc_core::config_from_profile(&values)).unwrap();
    config["format"] = json!(2);
    config["outputs"] = outputs();
    config
}

fn tell(s: &mut Session, id: &str, config: &Value) {
    let message = json!({ "type": "MachineConfig", "config": config, "base": "b1" }).to_string();
    s.connector_config_take(id, &message, true, CONNECTOR, 10);
}

/// A paired mill page whose connector holds the config with two outputs; `key` is the output
/// format (`grbl` or `grblhal`).
fn page_on(key: &str) -> (Session, NodeId, String) {
    let (mut s, id) = own_page();
    s.set_send_link("paired");
    if key != "grbl" {
        assert_eq!(s.set_machine_value(&id, "output", key, 3), Ok(None));
        assert!(s.follow_machine());
    }
    let config = config_of(&s, &id);
    tell(&mut s, &id, &config);
    let op = s.active_cnc().unwrap().operations[0].id;
    (s, op, id)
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

fn row(s: &Session, op: NodeId) -> Value {
    let view = s.cnc_view().unwrap();
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == serde_json::to_value(op).unwrap())
        .unwrap()["machine_output"]
        .clone()
}

/// S2b-C1: the mill's row lists the config's outputs, the pick is one step "Edit output" and None
/// takes the row's pick back.
#[test]
fn s2b_c1_a_mill_operation_picks_an_output() {
    let (mut s, op, _) = page_on("grbl");
    let before = row(&s, op);
    assert_eq!(before["label"], "Output: None");
    assert_eq!(before["choices"].as_array().unwrap().len(), 2);
    assert_eq!(
        before["choices"][1]["detail"],
        "Pin 3 · mill-grbl writes no M62"
    );
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    assert_eq!(
        s.history_target_name(curvyo_document_core::Direction::Undo)
            .unwrap_or_default(),
        "Edit output"
    );
    assert_eq!(row(&s, op)["label"], "Output: Relay");
    // the operation's own Output switch keeps its key
    let own = &s.cnc_view().unwrap()["operations"][0]["output"];
    assert!(own.is_boolean(), "{own}");
    assert_eq!(row(&s, op)["value"], json!({"kind": "on"}));
    assert!(s.undo().changed);
    assert_eq!(row(&s, op)["label"], "Output: None");
}

/// S2b-C1: the unfolded body of a mill row carries the Output row the frontend draws after Step-down.
#[test]
fn s2b_c1_the_mill_rows_body_carries_the_output_row() {
    let (mut s, op, _) = page_on("grbl");
    let view: Value = serde_json::from_str(&s.operations_view_json()).unwrap();
    let fields = &view["rows"][0]["body"]["fields"];
    assert_eq!(fields["machineOutput"]["label"], "Output: None");
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    let view: Value = serde_json::from_str(&s.operations_view_json()).unwrap();
    let row = &view["rows"][0]["body"]["fields"]["machineOutput"];
    assert_eq!(
        (&row["label"], &row["value"]),
        (&json!("Output: Relay"), &json!({"kind": "on"}))
    );
}

/// S2b-C3: a mill hook output is the connector's translation of the canonical job, byte for byte
/// what Export writes; a golden fixes it, and a job without an output is as before.
#[test]
fn s2b_c3_a_mill_hook_output_is_written_around_the_moves() {
    let (mut s, op, id) = page_on("grbl");
    let before = s.cnc_export().unwrap().bytes;
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    let exported = s.cnc_export().unwrap();
    assert_ne!(exported.bytes, before);
    golden("mill_hook_digital", &exported.bytes);
    let sent = s.cnc_send_job().unwrap();
    assert!(String::from_utf8_lossy(&sent.bytes).contains("M64 P1"));
    let config: machine_formats_core::gcode::MachineConfig =
        serde_json::from_value(config_of(&s, &id)).unwrap();
    let held = connector_takes_with(
        &sent,
        Some(config),
        Family::Grbl,
        1000,
        vec![("relay".to_owned(), false)],
    );
    assert!(held.refusals.is_empty(), "{:?}", held.refusals);
    assert_eq!(held.text.as_bytes(), exported.bytes.as_slice());
    // taking it back writes what was written before
    assert_eq!(s.set_operation_machine_output(op, 0), Ok(true));
    assert_eq!(s.cnc_export().unwrap().bytes, before);
}

/// S2b-C3: a pin on grblHAL is written as `M62 P3` and `M63 P3`.
#[test]
fn s2b_c3_a_mill_pin_on_grblhal() {
    let (mut s, op, _) = page_on("grblhal");
    assert_eq!(s.set_operation_machine_output(op, 3), Ok(true));
    let exported = s.cnc_export().unwrap().bytes;
    golden("mill_pin_digital", &exported);
    let text = String::from_utf8(exported).unwrap();
    assert!(text.contains("M62 P3") && text.contains("M63 P3"), "{text}");
}

/// S2b-C4: a pin on a dialect without pin words is refused with the operation named; the view's
/// Export and Send say so.
#[test]
fn s2b_c4_a_mill_pin_on_grbl_is_refused_with_the_operation_named() {
    let (mut s, op, _) = page_on("grbl");
    assert_eq!(s.set_operation_machine_output(op, 3), Ok(true));
    let said = "Operation Profile 1: output 3 is a pin and mill-grbl writes no M62";
    assert!(s.cnc_export().is_none());
    assert!(s.cnc_send_job().is_none());
    let view = s.cnc_view().unwrap();
    assert_eq!(view["exportAllowed"], false);
    assert_eq!(view["send"]["enabled"], false);
    assert_eq!(view["send"]["cause"], said);
    assert!(
        view["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["text"] == said)
    );
}

/// S2b-C5: an output the config lacks, or no config at all, refuses Export and Send by name.
#[test]
fn s2b_c5_a_mill_output_the_machine_lacks_is_refused_by_name() {
    let (mut s, op, id) = page_on("grbl");
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    let mut config = config_of(&s, &id);
    config["outputs"] =
        json!([{"output": 2, "kind": "digital", "target": {"hook": {"id": "relay", "safe": 0}}}]);
    tell(&mut s, &id, &config);
    let said = "Operation Profile 1 switches output 1, which this machine does not have";
    assert!(s.cnc_export().is_none());
    assert_eq!(s.cnc_view().unwrap()["send"]["cause"], said);
    s.connector_config_lost(&id, 0);
    assert!(s.cnc_export().is_none());
    assert_eq!(row(&s, op)["label"], "Output: Output 1");
}

/// S2b-C6, UX 11.4: the mill page shows the hook warning, and Export's hook problem, as the laser
/// page does; Export itself is not blocked.
#[test]
fn s2b_c6_a_mill_hook_output_warns_and_names_a_hook_that_is_not_there() {
    let (mut s, op, _) = page_on("grbl");
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    s.set_connector_addons("[]");
    let view = s.cnc_view().unwrap();
    let texts: Vec<&str> = view["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["severity"] == "warn")
        .filter_map(|c| c["text"].as_str())
        .collect();
    assert!(
        texts.contains(
            &"Output 1 runs on a connector hook: a controller that is not a Curvyo connector ignores it"
        ),
        "{texts:?}"
    );
    assert!(
        texts.contains(&"Operation Profile 1: output 1: workshop-pi has no add-on relay"),
        "{texts:?}"
    );
    assert!(s.cnc_export().is_some(), "Export is not blocked");
}

/// UX 1 and 2 (closing round): `LinuxCNC` takes no outputs, and says so first in the pick, in Export's
/// check and on the Outputs group, for a hook and a pin alike.
#[test]
fn s2b_c4_linuxcnc_takes_no_outputs_and_says_so_first() {
    let (mut s, op, id) = page_on("linuxcnc");
    s.machine_config_formats(&id, "[1,2]");
    let said = "LinuxCNC takes no outputs yet";
    let choices = row(&s, op)["choices"].clone();
    assert_eq!(choices[0]["detail"], format!("Hook relay · {said}"));
    assert_eq!(choices[1]["detail"], format!("Pin 3 · {said}"));
    let group: Value =
        serde_json::from_str(&s.machine_outputs_json(&id, "[]", "Idle", "")).unwrap();
    assert_eq!(group["add_greyed"], said, "{group}");
    for r in group["rows"].as_array().unwrap() {
        assert_eq!(r["greyed"], said, "{r}");
    }
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    let view = s.cnc_view().unwrap();
    let line = format!("Operation Profile 1: {said}");
    assert_eq!(view["exportAllowed"], false);
    let check = view["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["text"] == line)
        .unwrap_or_else(|| panic!("{line}: {view}"));
    // the mill's line is a warning, as the laser's (UX 4); Export is greyed through exportAllowed
    assert_eq!(check["severity"], "warn");
}

/// UX 3: two mill operations whose output is missing are two lines of the Output check.
#[test]
fn s2b_c5_every_mill_operation_with_a_missing_output_is_a_line_of_the_check() {
    let (mut s, first, id) = page_on("grbl");
    let o = s.active_cnc().unwrap().page.origin;
    let circle = s
        .document
        .create_ellipse(curvyo_document_core::EllipseFrame {
            center: curvyo_document_core::Point::new(o.x + 90.0, o.y + 50.0),
            rx: curvyo_document_core::Length::from_mm(10.0),
            ry: curvyo_document_core::Length::from_mm(10.0),
        });
    s.selection.set(&[circle]);
    let second = s.press_cnc_profile("inside", true).unwrap();
    assert_eq!(s.set_operation_machine_output(first, 1), Ok(true));
    assert_eq!(s.set_operation_machine_output(second, 1), Ok(true));
    s.connector_config_lost(&id, 0);
    let lines: Vec<String> = s.cnc_view().unwrap()["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["text"].as_str().unwrap().to_owned())
        .collect();
    for name in ["Profile 1", "Profile 2"] {
        let said = format!("Operation {name} switches output 1, which this machine does not have");
        assert_eq!(lines.iter().filter(|t| **t == said).count(), 1, "{lines:?}");
    }
}

/// L7 (b), the mill: an operation's Output on an analog pin of a grblHAL machine writes its level,
/// 60, as `M67 E4 Q60` at Export, and the row shows the level.
#[test]
fn l7_a_mill_operations_analog_output_writes_its_level() {
    let (mut s, op, id) = page_on("grblhal");
    let mut config = config_of(&s, &id);
    config["outputs"] = json!([{"output": 4, "kind": "analog", "target": {"pin": {"number": 4}}}]);
    tell(&mut s, &id, &config);
    assert_eq!(s.set_operation_machine_output(op, 4), Ok(true));
    assert_eq!(s.set_operation_machine_output_level(op, "60"), Ok(true));
    assert_eq!(row(&s, op)["value"], json!({"kind": "level", "pct": 60}));
    let text = String::from_utf8(s.cnc_export().expect("exported").bytes).unwrap();
    assert!(text.lines().any(|l| l.contains("M67 E4 Q60")), "{text}");
}
