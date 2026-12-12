//! `specs/qg91-machine-heads` slices 2 and 3 in a laser page: the head's watts in the settings
//! view, remembered watts, the mismatch checks with Scale power and Scale all, the machine line,
//! the spot size field and the interval defaults it gives (criteria 13 to 23, 26 to 30, 32).

use curvyo_document_core::NodeId;
use serde_json::Value;

use super::heads_tests::{lm3, picker, s_active_machine};
use super::{laser_with_square, rows, undo_label, view};
use crate::session::Session;

fn head_id(s: &Session, index: usize) -> String {
    picker(s)["rows"][index]["id"].as_str().unwrap().to_owned()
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

fn checks(s: &Session) -> Vec<Value> {
    view(s)["checks"].as_array().unwrap().clone()
}

fn head_checks(s: &Session) -> Vec<Value> {
    checks(s)
        .into_iter()
        .filter(|c| c.get("action").is_some())
        .collect()
}

/// The LM3 page with its Cut set to `power` % while the 10 W head is active, then the 40 W head
/// picked back: the Cut remembers 10 W.
fn set_on_ten(power: f64) -> (Session, NodeId) {
    let (mut s, op, ..) = lm3();
    let ten = head_id(&s, 2);
    assert!(s.pick_machine_head(&ten));
    s.edit_operation_setting(op, "main", "power", power)
        .unwrap();
    let forty = head_id(&s, 0);
    assert!(s.pick_machine_head(&forty));
    (s, op)
}

/// Criteria 13, 14: the settings block carries the active head's watts; a head without watts
/// carries none.
#[test]
fn c13_c14_the_settings_carry_the_active_heads_watts() {
    let (mut s, op, id, _) = lm3();
    assert_eq!(settings(&mut s, op)["head_w"], 40.0);
    let ten = head_id(&s, 2);
    assert!(s.pick_machine_head(&ten));
    assert_eq!(settings(&mut s, op)["head_w"], 10.0);
    assert_eq!(s.set_machine_value(&id, "head.2.power", "", 9), Ok(None));
    assert!(s.follow_machine());
    assert!(settings(&mut s, op).get("head_w").is_none());
    s.edit_operation_setting(op, "main", "power", 30.0).unwrap();
    assert!(head_checks(&s).is_empty(), "no watts, nothing remembered");
}

/// Criteria 15, 18, 22: a typed power remembers the head's watts; the other head shows one warn
/// line with Scale power; picking back makes it go; speed and passes keep what it remembers.
#[test]
fn c15_c18_c22_a_typed_power_remembers_and_the_other_head_warns() {
    let (mut s, op) = set_on_ten(10.0);
    let lines = head_checks(&s);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["severity"], "warn");
    assert_eq!(lines[0]["text"], "Cut 1: set for 10 W, head is 40 W.");
    assert_eq!(lines[0]["button"], "Cut 1");
    assert_eq!(lines[0]["action"]["label"], "Scale power");
    s.edit_operation_setting(op, "main", "speed", 900.0)
        .unwrap();
    assert_eq!(head_checks(&s).len(), 1, "a typed speed keeps the watts");
    let ten = head_id(&s, 2);
    assert!(s.pick_machine_head(&ten));
    assert!(head_checks(&s).is_empty(), "the watts match");
    s.undo();
    assert_eq!(head_checks(&s).len(), 1, "undo brings the line back");
}

/// Criterion 19: Scale power converts the power, remembers the head, one step, no notice; the
/// 160 % case is capped at 100 %.
#[test]
fn c19_scale_power_converts_the_power_in_one_step() {
    let (mut s, op) = set_on_ten(10.0);
    let steps = s.undo_len();
    assert!(s.scale_operation_power(op));
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_label(&mut s), "Scale power");
    let run = settings(&mut s, op)["sets"][0]["run"].clone();
    assert_eq!(run["power_pct"], 2.5);
    assert_eq!(run["speed_mm_min"], 24_000);
    assert!(head_checks(&s).is_empty(), "scaled: the line goes");
    assert_eq!(s.operations.notice, None);
    s.undo();
    assert_eq!(head_checks(&s).len(), 1);

    let (mut s, op, ..) = lm3();
    s.edit_operation_setting(op, "main", "power", 40.0).unwrap();
    let ten = head_id(&s, 2);
    assert!(s.pick_machine_head(&ten));
    assert!(s.scale_operation_power(op));
    assert_eq!(settings(&mut s, op)["sets"][0]["run"]["power_pct"], 100.0);
}

/// Criterion 20: ten mismatching operations fold into one line with Scale all, one step.
#[test]
fn c20_ten_mismatches_fold_into_scale_all() {
    let (mut s, first, _, square) = lm3();
    let ten = head_id(&s, 2);
    assert!(s.pick_machine_head(&ten));
    let mut ops = vec![first];
    for _ in 0..9 {
        ops.push(super::cut(&mut s, &[square]));
    }
    for &op in &ops {
        s.edit_operation_setting(op, "main", "power", 20.0).unwrap();
    }
    let forty = head_id(&s, 0);
    assert!(s.pick_machine_head(&forty));
    let lines = head_checks(&s);
    assert_eq!(lines.len(), 1);
    assert_eq!(
        lines[0]["text"],
        "10 operations: set for other watts, head is 40 W."
    );
    assert_eq!(lines[0]["action"]["label"], "Scale all");
    let steps = s.undo_len();
    assert!(s.scale_all_operation_power());
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_label(&mut s), "Scale all");
    assert!(head_checks(&s).is_empty(), "Scale all leaves none");
    assert_eq!(settings(&mut s, ops[9])["sets"][0]["run"]["power_pct"], 5.0);
}

/// Criterion 21: a mismatch never blocks and never reaches the file: the job file is the same as
/// on a page whose operation remembers nothing.
#[test]
fn c21_the_job_file_is_the_same_with_and_without_remembered_watts() {
    let (mut s, _) = set_on_ten(10.0);
    assert!(view(&s)["export"]["enabled"].as_bool().unwrap());
    let with = String::from_utf8(s.export_job("").unwrap().bytes).unwrap();

    let (mut plain, op, ..) = lm3();
    let id = s_active_machine(&plain);
    assert_eq!(
        plain.set_machine_value(&id, "head.0.power", "", 9),
        Ok(None)
    );
    assert!(plain.follow_machine());
    plain
        .edit_operation_setting(op, "main", "power", 10.0)
        .unwrap();
    assert!(head_checks(&plain).is_empty(), "nothing remembered");
    let without = String::from_utf8(plain.export_job("").unwrap().bytes).unwrap();
    assert_eq!(with, without);
}

/// Criterion 23: the machine line names the active head after the profile.
#[test]
fn c23_the_machine_line_names_the_head() {
    let (s, ..) = lm3();
    let line = view(&s)["machine"].as_str().unwrap().to_owned();
    assert!(
        line.starts_with("Generic laser copy · LU3-40A 40 W · "),
        "{line}"
    );
    let (plain, _) = laser_with_square();
    assert!(!view(&plain)["machine"].as_str().unwrap().contains("Head"));
}

/// Criteria 26, 30: the spot field takes 0.01 to 2 mm, empty is none, the pick's detail adds it;
/// a spot edit offers the pages an update like every head edit.
#[test]
fn c26_c30_the_spot_field_and_the_pick_detail() {
    let (mut s, _, id, _) = lm3();
    assert_eq!(s.set_machine_value(&id, "head.2.spot", "0.08", 5), Ok(None));
    assert_eq!(undo_label(&mut s), "Edit head");
    assert_eq!(
        s.set_machine_value(&id, "head.2.spot", "2.5", 6),
        Err("Spot size is 0.01 to 2 mm.".to_owned())
    );
    assert!(s.follow_machine());
    assert_eq!(picker(&s)["rows"][2]["detail"], "10 W · 0.08 mm");
    assert_eq!(s.set_machine_value(&id, "head.2.spot", "", 7), Ok(None));
    assert!(s.follow_machine());
    assert_eq!(picker(&s)["rows"][2]["detail"], "10 W");
}

/// Criteria 27, 28: a new Engrave takes its interval from the active head's spot; an existing
/// one keeps its interval when the head changes.
#[test]
fn c27_c28_a_new_engrave_takes_the_spot_and_an_old_one_keeps_its_interval() {
    let (mut s, _, id, square) = lm3();
    assert_eq!(s.set_machine_value(&id, "head.2.spot", "0.08", 5), Ok(None));
    assert!(s.follow_machine());
    let before = engrave(&mut s, square);
    assert_eq!(
        settings(&mut s, before)["interval_mm"],
        0.1,
        "40 W has no spot"
    );
    let ten = head_id(&s, 2);
    assert!(s.pick_machine_head(&ten));
    assert_eq!(
        settings(&mut s, before)["interval_mm"],
        0.1,
        "never changed"
    );
    let after = engrave(&mut s, square);
    assert_eq!(settings(&mut s, after)["interval_mm"], 0.08);
}

fn engrave(s: &mut Session, square: NodeId) -> NodeId {
    s.selection.set(&[square]);
    let id = s.press_operation_kind("engrave", true).unwrap();
    s.selection.set(&[]);
    id
}

/// Criterion 19 with a material: Scale power on a linked operation types the power over the link;
/// a later edit of the material refreshes the numbers but keeps the scaled power and what it
/// remembers, so the line does not come back.
#[test]
fn c19_a_material_refresh_keeps_a_scaled_power() {
    let (mut s, op, laser, _) = lm3();
    let ten = head_id(&s, 2);
    assert!(s.pick_machine_head(&ten));
    let birch = s.add_material("Birch 3 mm", 3.0, &[1; 16]).unwrap();
    s.add_material_set(&birch, &laser, "cut", &[2; 16]).unwrap();
    s.edit_material_set(&birch, &laser, "cut", "power", 10.0, &[3; 16])
        .unwrap();
    assert!(s.use_material_on(&[op], &birch));
    let forty = head_id(&s, 0);
    assert!(s.pick_machine_head(&forty));
    assert_eq!(head_checks(&s).len(), 1, "linked at 10 W, head 40 W");
    assert!(s.scale_operation_power(op));
    assert_eq!(settings(&mut s, op)["sets"][0]["run"]["power_pct"], 2.5);
    s.edit_material_set(&birch, &laser, "cut", "speed", 900.0, &[4; 16])
        .unwrap();
    let run = settings(&mut s, op)["sets"][0]["run"].clone();
    assert_eq!(run["speed_mm_min"], 900, "the refresh took the new speed");
    assert_eq!(run["power_pct"], 2.5, "the scaled power stays");
    assert!(head_checks(&s).is_empty(), "no line comes back");
}

/// Criterion 32: a spot set on a head changes nothing in the file of an existing operation.
#[test]
fn c32_a_spot_never_reaches_the_job_file() {
    let (mut s, _, id, _) = lm3();
    let before = s.export_job("").unwrap().bytes;
    assert_eq!(s.set_machine_value(&id, "head.0.spot", "0.08", 5), Ok(None));
    assert!(s.follow_machine());
    assert_eq!(s.export_job("").unwrap().bytes, before);
}
