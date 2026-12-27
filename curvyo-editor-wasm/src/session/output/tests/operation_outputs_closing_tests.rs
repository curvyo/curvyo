//! `specs/bkdk-canonical-machine-interface` slice 2b, closing round, on a laser page: a controller
//! that takes no outputs says so first (ux-notes 11.5 cause 1), and the Output check names every
//! operation whose output is missing, one line each (11.4).

use serde_json::Value;

use super::operation_outputs_tests::page_on;
use super::{cut, view};
use crate::session::align_test_support::draw_rect;

fn texts(v: &Value) -> Vec<String> {
    v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["text"].as_str().unwrap().to_owned())
        .collect()
}

/// UX 1: on Smoothieware the pick's detail, Send, Export and the Outputs group say "Smoothieware
/// takes no outputs yet", for a hook and a pin alike, before any other cause.
#[test]
fn s2b_c4_a_controller_without_outputs_says_so_first_in_the_pick_and_the_group() {
    let (mut s, op, id) = page_on("smoothie");
    let said = "Smoothieware takes no outputs yet";
    let row = s.operation_machine_output_row(op).unwrap();
    let detail = |n: u16| {
        row.choices
            .iter()
            .find(|c| c.output == n)
            .unwrap()
            .detail
            .clone()
    };
    assert_eq!(detail(1), format!("Hook relay · {said}"));
    assert_eq!(detail(3), format!("Pin 3 · {said}"));
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
    assert!(s.send_job().is_none());
    let v = view(&s);
    let tip = v["export"]["tooltip"].as_str().unwrap();
    assert!(
        tip.starts_with("Operation Cut 1: ") && tip.ends_with(said),
        "{tip}"
    );
    assert_eq!(v["send"]["text"], tip);
    // the Outputs group: Add output and every hand switch
    let group: Value =
        serde_json::from_str(&s.machine_outputs_json(&id, "[]", "Idle", "")).unwrap();
    assert_eq!(group["add_greyed"], said, "{group}");
    for row in group["rows"].as_array().unwrap() {
        assert_eq!(row["greyed"], said, "{row}");
    }
}

/// UX 1: a controller that takes outputs does not say it.
#[test]
fn s2b_c4_a_grbl_laser_does_not_say_it_takes_no_outputs() {
    let (mut s, op, id) = page_on("grbl");
    s.machine_config_formats(&id, "[1,2]");
    let row = s.operation_machine_output_row(op).unwrap();
    assert!(
        row.choices
            .iter()
            .all(|c| !c.detail.contains("takes no outputs"))
    );
    let group: Value =
        serde_json::from_str(&s.machine_outputs_json(&id, "[]", "Idle", "")).unwrap();
    assert!(group["add_greyed"].is_null(), "{group}");
    assert_eq!(s.set_operation_machine_output(op, 1), Ok(true));
}

/// UX 3: two operations whose output the machine lacks are two lines of the Output check, each
/// naming its operation; Export stays greyed with the first.
#[test]
fn s2b_c5_every_operation_with_a_missing_output_is_a_line_of_the_check() {
    let (mut s, first, id) = page_on("grbl");
    let origin = s
        .active_manufacturing()
        .unwrap()
        .page
        .clone()
        .unwrap()
        .origin;
    let square = draw_rect(
        &mut s,
        (origin.x + 40.0, origin.y + 40.0),
        (origin.x + 60.0, origin.y + 60.0),
    );
    let second = cut(&mut s, &[square]);
    assert_eq!(s.set_operation_machine_output(first, 1), Ok(true));
    assert_eq!(s.set_operation_machine_output(second, 1), Ok(true));
    s.connector_config_lost(&id, 0);
    let one = "Operation Cut 1 switches output 1, which this machine does not have";
    let two = "Operation Cut 2 switches output 1, which this machine does not have";
    let v = view(&s);
    let lines = texts(&v);
    assert_eq!(lines.iter().filter(|t| *t == one).count(), 1, "{lines:?}");
    assert_eq!(lines.iter().filter(|t| *t == two).count(), 1, "{lines:?}");
    assert_eq!(v["export"]["enabled"], false);
    assert_eq!(v["export"]["tooltip"], one);
}

/// The lines of `bytes`.
fn text_lines(bytes: &[u8]) -> Vec<String> {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// L7 (a), the customer's word of 2026-12-27 "Die Luftpumpe kann auch ein Wert sein": the air pump
/// driven as an analog output of the machine writes the operation's air flow, here 60 and not the
/// pump's default 50 and not a bare on: the hook's marker carries 60 at Export, the canonical word
/// is `M68 E2 Q60` at Send, (the connector's own end of the job returns it to its safe value).
#[test]
fn l7_the_air_pump_as_a_hook_output_writes_the_operations_flow() {
    let (mut s, op, id) = super::addons_tests::pump_page_with_id();
    let mut config = super::operation_outputs_tests::config_of(&s, &id, true);
    config["laser"]["air"] = serde_json::json!({"output": {"output": 2, "default_flow_pct": 50}});
    config["outputs"][1]["target"] = serde_json::json!({"hook": {"id": "air", "safe": 0}});
    super::operation_outputs_tests::tell(&mut s, &id, &config);
    s.machine_config_formats(&id, "[1,2]");
    let _ = s.machine_config_keep(&id, 21);
    let _ = s.pick_machine_profile(&id);
    s.set_send_link("paired");
    assert_eq!(s.set_operation_air_flow(op, "60"), Ok(true));
    let exported = s.export_job("/a/b.curvyo").unwrap().bytes;
    let text = text_lines(&exported);
    assert!(
        text.contains(&"(curvyo addon air 60)".to_owned()),
        "{text:?}"
    );
    assert!(
        !text
            .iter()
            .any(|l| l.contains("air 50") || l.contains("air 100")),
        "{text:?}"
    );
    let sent = String::from_utf8(s.send_job().expect("sent").bytes).unwrap();
    let words: Vec<&str> = sent.lines().filter(|l| l.starts_with("M68")).collect();
    assert_eq!(words, ["M68 E2 Q60"], "{sent}");
}

/// L7 (b): an operation's Output on an analog output writes its level, 60, at Export and at Send.
#[test]
fn l7_an_operations_analog_output_writes_its_level() {
    let (mut s, op, _) = page_on("grbl");
    assert_eq!(s.set_operation_machine_output(op, 2), Ok(true));
    assert_eq!(s.set_operation_machine_output_level(op, "60"), Ok(true));
    let row = s.operation_machine_output_row(op).unwrap();
    assert_eq!(
        serde_json::to_value(row.value).unwrap(),
        serde_json::json!({"kind": "level", "pct": 60})
    );
    let exported = s.export_job("/a/b.curvyo").unwrap().bytes;
    assert!(text_lines(&exported).contains(&"(curvyo addon dimmer 60)".to_owned()));
    let sent = String::from_utf8(s.send_job().expect("sent").bytes).unwrap();
    let words: Vec<&str> = sent.lines().filter(|l| l.starts_with("M68")).collect();
    assert_eq!(words, ["M68 E2 Q60", "M68 E2 Q0"], "{sent}");
}

/// L7 (a), the analog pin: the air pump on an analog pin of a grblHAL machine writes the
/// operation's flow as `M67 E4 Q60` at Export and at Send.
#[test]
fn l7_the_air_pump_as_an_analog_pin_writes_the_operations_flow() {
    let (mut s, op, id) = super::addons_tests::pump_page_with_id();
    assert_eq!(s.set_machine_value(&id, "output", "grblhal", 4), Ok(None));
    let _ = s.follow_machine();
    let mut config = super::operation_outputs_tests::config_of(&s, &id, true);
    config["laser"]["air"] = serde_json::json!({"output": {"output": 4, "default_flow_pct": 50}});
    super::operation_outputs_tests::tell(&mut s, &id, &config);
    s.machine_config_formats(&id, "[1,2]");
    let _ = s.machine_config_keep(&id, 21);
    let _ = s.pick_machine_profile(&id);
    s.set_send_link("paired");
    assert_eq!(s.set_operation_air_flow(op, "60"), Ok(true));
    let exported = text_lines(&s.export_job("/a/b.curvyo").unwrap().bytes);
    assert!(
        exported.iter().any(|l| l.contains("M67 E4 Q60")),
        "{exported:?}"
    );
    let sent = String::from_utf8(s.send_job().expect("sent").bytes).unwrap();
    assert!(sent.lines().any(|l| l == "M67 E4 Q60"), "{sent}");
}
