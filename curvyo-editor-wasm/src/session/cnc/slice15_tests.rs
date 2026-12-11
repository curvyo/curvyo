//! Session tests of `specs/0161-cnc-output` slice 15 (criteria 151 to 155, 158; UX 30): the pass
//! edits and their steps, the pass rows, line 3 and the output line, the units in the job with
//! their tool changes, the readout naming the pass, the warn checks.

#![allow(clippy::many_single_char_names)]

use curvyo_document_core::{NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;
use super::material_tests::undo_name;

const CNC: &str = "curvyo.cnc";

fn cnc() -> Session {
    let mut s = Session::new(161_515);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

fn rect(s: &mut Session, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + x, o.y + y),
        Point::new(o.x + x + w, o.y + y + h),
    ))
}

fn row(s: &Session, id: NodeId) -> Value {
    view(s)["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == serde_json::to_value(id).unwrap())
        .cloned()
        .unwrap()
}

/// A page with a 40 x 40 mm Pocket 10 mm deep and a 6 mm ball end mill: the Pocket and the
/// ball's id.
fn pocket() -> (Session, NodeId, String) {
    let mut s = cnc();
    let a = rect(&mut s, 20.0, 20.0, 40.0, 40.0);
    s.selection.set(&[a]);
    let id = s.press_operation_kind("pocket", false).unwrap();
    s.selection.set(&[]);
    assert_eq!(s.edit_cnc_setting(id, "depth_mm", "10"), Ok(true));
    let ball = s.add_cnc_tool("ball", [9; 16]).unwrap();
    assert_eq!(s.edit_cnc_tool(&ball, "diameter_mm", "6"), Ok(true));
    (s, id, ball)
}

/// Criterion 153's three passes: Rough (Offset -0.5, Leave 0.3), Floor, Edge radius on the ball.
fn three(s: &mut Session, id: NodeId, ball: &str) {
    for (field, text) in [
        ("offset_mm", "-0.5"),
        ("leave_mm", "0.3"),
        ("pass_add", ""),
        ("pass.1.offset_mm", "0"),
        ("pass.1.leave_mm", "0"),
        ("pass_add", ""),
        ("pass.2.kind", "edge"),
        ("pass.2.tool", ball),
    ] {
        assert_eq!(s.edit_cnc_setting(id, field, text), Ok(true), "{field}");
    }
}

#[test]
fn c151_each_pass_edit_is_its_own_step() {
    let (mut s, id, _) = pocket();
    assert_eq!(s.edit_cnc_setting(id, "pass_add", ""), Ok(true));
    assert_eq!(undo_name(&mut s), "Add pass");
    assert_eq!(s.edit_cnc_setting(id, "pass.1.name", "Finish"), Ok(true));
    assert_eq!(undo_name(&mut s), "Rename pass");
    assert_eq!(s.edit_cnc_setting(id, "pass.1.offset_mm", "-1"), Ok(true));
    assert_eq!(undo_name(&mut s), "Edit pass");
    assert_eq!(s.edit_cnc_setting(id, "pass_move", "1:0"), Ok(true));
    assert_eq!(undo_name(&mut s), "Move pass");
    assert_eq!(s.edit_cnc_setting(id, "pass_delete", "1"), Ok(true));
    assert_eq!(undo_name(&mut s), "Delete pass");
    let r = row(&s, id);
    let list = r["numbers"]["passList"].as_array().unwrap().clone();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["name"], "Finish");
    // The last pass has no delete.
    assert_eq!(
        s.edit_cnc_setting(id, "pass_delete", "0"),
        Err(String::new())
    );
}

#[test]
fn c151_c153_c158_the_pass_rows_line_3_and_the_output_line() {
    let (mut s, id, ball) = pocket();
    three(&mut s, id, &ball);
    let r = row(&s, id);
    assert_eq!(r["line3"], "3 passes, 2 tools, 10 mm deep");
    let list = r["numbers"]["passList"].as_array().unwrap().clone();
    let names: Vec<&str> = list.iter().map(|p| p["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Rough", "Floor", "Edge"]);
    assert_eq!(list[0]["detail"], "Flat 3.175 mm · \u{2212}0.5 mm");
    assert_eq!(list[2]["tool"], ball.as_str());
    assert_eq!(list[2]["detail"], "Ball 6 mm · R 3 mm");
    assert_eq!(list[2]["edgeLine"], "Edge radius R 3 mm, from the tool");
    assert_eq!(list[2]["edgeDepth"], "Depth 3 mm, from the tool");
    // Criterion 158: the Edge radius pass picks ball end mills only, each with its radius.
    let picks = list[2]["tools"].as_array().unwrap();
    assert!(picks.iter().all(|t| t["kind"] == "ball"), "{picks:?}");
    let mine = picks.iter().find(|t| t["id"] == ball.as_str()).unwrap();
    assert_eq!(mine["line2"], "R 3");
    assert_eq!(
        (list[0]["depthOwn"].clone(), list[1]["depthOwn"].clone()),
        (false.into(), true.into())
    );
    let v = view(&s);
    let notes: Vec<&str> = v["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert_eq!(notes, ["Pocket 1: 3 passes, 2 tools"]);
    // A larger ball changes the shown radius at once.
    assert_eq!(s.edit_cnc_tool(&ball, "diameter_mm", "8"), Ok(true));
    let list = row(&s, id)["numbers"]["passList"].clone();
    assert_eq!(list[2]["edgeLine"], "Edge radius R 4 mm, from the tool");
}

#[test]
fn c152_c154_c155_the_passes_export_with_a_tool_change_and_the_readout_names_them() {
    let (mut s, id, ball) = pocket();
    three(&mut s, id, &ball);
    let text = String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    assert_eq!(text.matches("\nM0\n").count(), 1);
    assert!(text.contains("(Tool change: T2 Ball 6 mm)"), "{text}");
    let v = view(&s);
    assert_eq!(v["exportAllowed"], true);
    // The play position at the end: the head is in the Edge radius pass.
    let total = v["play"]["length"].as_f64().unwrap();
    let readout: Value = serde_json::from_str(&s.set_cnc_play(total - 0.5)).unwrap();
    let text = readout["text"].as_str().unwrap();
    assert!(text.ends_with(" · Pocket 1, Edge"), "{text}");
    assert_eq!(v["total"]["runs"], "Runs 1 operation, 1 item.");
    // N59: the total counts step-down levels, never "passes" next to the tool passes.
    let lengths = v["total"]["lengths"].as_str().unwrap();
    assert!(lengths.ends_with(" levels"), "{lengths}");
}

#[test]
fn c153_n65_an_edge_pass_without_a_ball_and_a_floor_after_the_edge_warn() {
    let (mut s, id, ball) = pocket();
    three(&mut s, id, &ball);
    assert_eq!(s.edit_cnc_setting(id, "pass_move", "1:2"), Ok(true));
    let texts = |s: &Session| -> Vec<String> {
        view(s)["checks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["text"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(
        texts(&s).contains(&"Pocket 1, Floor cuts into the 3 mm edge radius.".to_owned()),
        "{:?}",
        texts(&s)
    );
    // The ball is removed from the page: the stored pass keeps its tool, warns and is skipped.
    assert!(s.remove_cnc_tool(&ball));
    assert!(
        texts(&s).contains(&"Pocket 1, Edge: needs a ball end mill.".to_owned()),
        "{:?}",
        texts(&s)
    );
    assert_eq!(view(&s)["exportAllowed"], true, "warned, never refused");
}

#[test]
fn ux30_4_the_pass_name_of_a_pass_check_is_its_button() {
    let (mut s, id, ball) = pocket();
    three(&mut s, id, &ball);
    assert_eq!(s.edit_cnc_setting(id, "pass_move", "1:2"), Ok(true));
    let checks = serde_json::to_value(s.output_group_view().unwrap()).unwrap()["checks"].clone();
    let check = checks
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["text"] == "Pocket 1, Floor cuts into the 3 mm edge radius.")
        .unwrap()
        .clone();
    assert_eq!(check["before"], "Pocket 1, ");
    assert_eq!(check["button"], "Floor");
    assert_eq!(check["after"], " cuts into the 3 mm edge radius.");
    assert_eq!(check["target"]["kind"], "operations");
    assert_eq!(check["target"]["ids"], serde_json::json!([id]));
}

#[test]
fn c151_add_pass_at_sixteen_passes_adds_nothing_and_makes_no_step() {
    let (mut s, id, _) = pocket();
    for _ in 1..curvyo_cnc_core::MAX_PASSES {
        assert_eq!(s.edit_cnc_setting(id, "pass_add", ""), Ok(true));
    }
    s.edit_cnc_setting(id, "pass.1.name", "Last").unwrap();
    assert_ne!(s.edit_cnc_setting(id, "pass_add", ""), Ok(true));
    assert_eq!(
        row(&s, id)["numbers"]["passList"].as_array().unwrap().len(),
        16
    );
    assert_eq!(undo_name(&mut s), "Rename pass");
}

#[test]
fn c151_a_one_pass_pocket_exports_as_before() {
    let (mut s, id, _) = pocket();
    let before = String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    assert_eq!(s.edit_cnc_setting(id, "pass_add", ""), Ok(true));
    assert_eq!(s.edit_cnc_setting(id, "pass_delete", "1"), Ok(true));
    let after = String::from_utf8(s.cnc_export().unwrap().bytes).unwrap();
    assert!(before == after, "a one-pass Pocket is byte-identical");
}
