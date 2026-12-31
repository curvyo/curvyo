//! Session tests of `specs/0160-embroidery` slice 9 (criteria 106 to 111, 116): the Order block,
//! the item part's Direction, Automatic and fill markers, Trim over, each one step, and the plan
//! sewing them.

use curvyo_document_core::{AnchorId, Direction, NewAnchor, NodeId, Point};
use curvyo_embroidery_core::StitchKind;
use serde_json::Value;

use super::super::Session;
use super::job::PlanBuild;

fn embroidery() -> Session {
    let mut s = Session::new(160_901);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    s
}

/// A path through `points` (offsets from the work-area centre in mm), selected.
fn path(s: &mut Session, points: &[(f64, f64)], closed: bool) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1..)
        .map(|(&(x, y), n)| NewAnchor::corner(AnchorId::new(9, n), Point::new(c.x + x, c.y + y)))
        .collect();
    let id = s.document.create_path(&anchors, closed);
    s.selection.set(&[id]);
    id
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.embroidery_view_json()).unwrap()
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

/// The needle points of the page's file plan, from the work-area centre in mm (Y up).
fn needles(s: &Session) -> Vec<(f64, f64)> {
    let page = s.active_embroidery().unwrap();
    let job = s.embroidery_job(&page, PlanBuild::Export);
    job.plan
        .stitches
        .iter()
        .filter(|st| st.kind == StitchKind::Normal)
        .map(|st| (st.at.x.mm(), st.at.y.mm()))
        .collect()
}

#[test]
fn c110_a_new_fill_travels_and_a_line_does_not() {
    let mut s = embroidery();
    let _ = path(
        &mut s,
        &[(-20.0, -15.0), (20.0, -15.0), (20.0, 15.0), (-20.0, 15.0)],
        true,
    );
    let _ = s.press_embroidery_kind("tatami", false).unwrap();
    let _ = s.press_embroidery_kind("running", false).unwrap();
    let v = view(&s);
    assert_eq!(v["operations"][0]["sewing"]["travel"], true);
    assert_eq!(
        v["operations"][1]["sewing"]["travel"],
        Value::Null,
        "no switch on a line"
    );
    assert_eq!(v["operations"][1]["sewing"]["order"], "nearest");
}

#[test]
fn c109_c111_the_order_block_edits_are_one_step_each() {
    let mut s = embroidery();
    let _ = path(
        &mut s,
        &[(-20.0, -15.0), (20.0, -15.0), (20.0, 15.0), (-20.0, 15.0)],
        true,
    );
    let op = s.press_embroidery_kind("tatami", false).unwrap();
    for (field, text, read) in [
        (
            "order",
            "right_to_left",
            ("order", Value::from("right_to_left")),
        ),
        ("travel", "false", ("travel", Value::from(false))),
        ("trim_after", "always", ("trimAfter", Value::from("always"))),
        ("ties", "false", ("ties", Value::from(false))),
    ] {
        assert_eq!(s.edit_operation_field(op, field, text), Ok(true), "{field}");
        assert_eq!(undo_name(&mut s), "Edit settings");
        assert_eq!(
            view(&s)["operations"][0]["sewing"][read.0],
            read.1,
            "{field}"
        );
    }
    // The numbers keep the order settings (one write carries both).
    assert_eq!(
        s.edit_operation_field(op, "row_spacing_mm", "0.3"),
        Ok(true)
    );
    assert_eq!(
        view(&s)["operations"][0]["sewing"]["order"],
        "right_to_left"
    );
}

#[test]
fn c106_reversed_starts_a_line_at_its_last_node_in_one_step() {
    let mut s = embroidery();
    let _ = path(&mut s, &[(-30.0, 0.0), (30.0, 0.0)], false);
    let op = s.press_embroidery_kind("running", false).unwrap();
    assert_eq!(
        s.edit_operation_field(op, "item_direction", "as_drawn"),
        Ok(true)
    );
    let first = needles(&s)[0];
    assert!((first.0 + 30.0).abs() < 0.11, "{first:?}");
    assert_eq!(
        s.edit_operation_field(op, "item_direction", "reversed"),
        Ok(true)
    );
    assert_eq!(undo_name(&mut s), "Direction");
    let first = needles(&s)[0];
    assert!((first.0 - 30.0).abs() < 0.11, "{first:?}");
    assert_eq!(
        view(&s)["operations"][0]["itemSewing"]["direction"],
        "reversed"
    );
}

#[test]
fn c108_fill_markers_are_set_and_returned_to_automatic() {
    let mut s = embroidery();
    let _ = path(
        &mut s,
        &[(-25.0, -15.0), (25.0, -15.0), (25.0, 15.0), (-25.0, 15.0)],
        true,
    );
    let op = s.press_embroidery_kind("tatami", false).unwrap();
    let c = s.active_embroidery().unwrap().centre();
    let corner = format!("{},{}", c.x - 25.0, c.y + 15.0);
    assert_eq!(
        s.edit_operation_field(op, "item_fill_start", &corner),
        Ok(true)
    );
    assert_eq!(undo_name(&mut s), "Move start point");
    let corner = format!("{},{}", c.x + 25.0, c.y - 15.0);
    assert_eq!(
        s.edit_operation_field(op, "item_fill_end", &corner),
        Ok(true)
    );
    assert_eq!(undo_name(&mut s), "Move end point");
    let points = needles(&s);
    // Y up in the plan: the bottom-left corner is (-25, -15), the top-right (25, 15).
    let (first, last) = (points[0], points[points.len() - 1]);
    assert!(
        libm::hypot(first.0 + 25.0, first.1 + 15.0) <= 0.35,
        "{first:?}"
    );
    assert!(
        libm::hypot(last.0 - 25.0, last.1 - 15.0) <= 0.35,
        "{last:?}"
    );
    let part = &view(&s)["operations"][0]["itemSewing"];
    assert_eq!(part["start"], "Set");
    assert_eq!(part["end"], "Set");
    assert_eq!(
        s.edit_operation_field(op, "item_automatic_end", ""),
        Ok(true)
    );
    assert_eq!(undo_name(&mut s), "Automatic end");
    assert_eq!(
        s.edit_operation_field(op, "item_automatic_start", ""),
        Ok(true)
    );
    assert_eq!(undo_name(&mut s), "Automatic start");
    assert_eq!(view(&s)["operations"][0]["itemSewing"]["anySet"], false);
}

#[test]
fn c111_trim_over_reads_back_and_refuses_values_out_of_range() {
    let mut s = embroidery();
    let _ = path(&mut s, &[(-20.0, 0.0), (20.0, 0.0)], false);
    let op = s.press_embroidery_kind("running", false).unwrap();
    assert_eq!(view(&s)["trimOver"], 5.0);
    assert_eq!(s.edit_operation_field(op, "trim_over_mm", "10"), Ok(true));
    assert_eq!(undo_name(&mut s), "Edit settings");
    assert_eq!(view(&s)["trimOver"], 10.0);
    assert_eq!(
        s.edit_operation_field(op, "trim_over_mm", "0"),
        Err("Trim over is 1 to 50 mm.".to_owned())
    );
}
