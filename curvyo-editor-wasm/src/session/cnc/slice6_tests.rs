//! Session tests of `specs/0161-cnc-output` slice 6 (criteria 71 to 77): tool numbers on the
//! rows, Group by tool and the Tool order with their steps, the stick-out line, the total and
//! the play bar's stops at each tool change.
#![allow(clippy::many_single_char_names)]

use curvyo_document_core::{Direction, EllipseFrame, Length, NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::Session;

const CNC: &str = "curvyo.cnc";
const DRILL: &str = "builtin-drill-3";
const FLAT: &str = "builtin-flat-3-175";

fn cnc() -> Session {
    let mut s = Session::new(161_601);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind(CNC, None).unwrap();
    s
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

fn group(s: &Session) -> Value {
    serde_json::to_value(s.output_group_view().unwrap()).unwrap()
}

fn rect(s: &mut Session, x: f64, y: f64, w: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_rect(RectBounds::from_corners(
        Point::new(o.x + x, o.y + y),
        Point::new(o.x + x + w, o.y + y + w),
    ))
}

fn circle(s: &mut Session, x: f64, y: f64) -> NodeId {
    let o = s.active_cnc().unwrap().page.origin;
    s.document.create_ellipse(EllipseFrame {
        center: Point::new(o.x + x, o.y + y),
        rx: Length::from_mm(1.5),
        ry: Length::from_mm(1.5),
    })
}

fn press(s: &mut Session, button: &str, items: &[NodeId]) -> NodeId {
    s.selection.set(items);
    let id = s.press_operation_kind(button, false).unwrap();
    s.selection.set(&[]);
    id
}

/// Criterion 73's list: Profile 1 (Flat 3.175 mm), Drill 1 (Drill 3 mm), Pocket 1 (Flat).
fn three() -> Session {
    let mut s = cnc();
    let part = rect(&mut s, 20.0, 20.0, 40.0);
    press(&mut s, "profile_outside", &[part]);
    let hole = circle(&mut s, 120.0, 40.0);
    let drill = press(&mut s, "drill", &[hole]);
    assert_eq!(s.edit_cnc_setting(drill, "tool", DRILL), Ok(true));
    let pocket = rect(&mut s, 30.0, 100.0, 20.0);
    press(&mut s, "pocket", &[pocket]);
    s
}

fn line3(s: &Session) -> Vec<String> {
    view(s)["operations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["line3"].as_str().unwrap().to_owned())
        .collect()
}

fn file(s: &Session) -> String {
    String::from_utf8(s.cnc_export().unwrap().bytes).unwrap()
}

/// Undoes the last step; its name.
fn undo_name(s: &mut Session) -> String {
    let name = s.history_target_name(Direction::Undo).unwrap_or_default();
    s.undo();
    name
}

#[test]
fn c71_c72_two_tools_run_in_list_order_with_numbers_on_line_3() {
    let s = three();
    let lines = line3(&s);
    assert!(lines[0].starts_with("T1 · Flat 3.175 mm, "), "{lines:?}");
    assert!(lines[1].starts_with("T2 · Drill 3 mm, "), "{lines:?}");
    assert!(lines[2].starts_with("T1 · Flat 3.175 mm, "), "{lines:?}");
    assert_eq!(file(&s).matches("\nM0\n").count(), 2);
    let tools = &group(&s)["tools"];
    assert_eq!(tools["group"], false);
    let rows: Vec<&str> = tools["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["text"].as_str().unwrap())
        .collect();
    assert_eq!(
        rows,
        [
            "T1 Flat 3.175 mm · 2 operations",
            "T2 Drill 3 mm · 1 operation"
        ]
    );
    // One tool: no number and no tool list.
    let mut one = cnc();
    let part = rect(&mut one, 20.0, 20.0, 40.0);
    press(&mut one, "profile_outside", &[part]);
    assert!(line3(&one)[0].starts_with("Ø 3.175 mm"));
    assert_eq!(group(&one)["tools"], Value::Null);
}

#[test]
fn c73_c74_group_by_tool_and_the_tool_order_are_one_step_each() {
    let mut s = three();
    assert!(
        !s.move_cnc_tool(DRILL, 0),
        "the order is read-only while off"
    );
    assert!(s.set_cnc_group_by_tool(true));
    assert!(!s.set_cnc_group_by_tool(true));
    assert_eq!(file(&s).matches("\nM0\n").count(), 1);
    assert_eq!(group(&s)["tools"]["group"], true);
    assert_eq!(undo_name(&mut s), "Group by tool");
    assert_eq!(file(&s).matches("\nM0\n").count(), 2);
    s.redo();
    assert!(s.move_cnc_tool(DRILL, 0));
    let lines = line3(&s);
    assert!(lines[1].starts_with("T1 · Drill 3 mm"), "{lines:?}");
    let text = file(&s);
    assert!(text.contains("(T1: Drill 3 mm)\n(T2: Flat 3.175 mm, 2 flutes)"));
    assert_eq!(undo_name(&mut s), "Tool order");
    assert!(line3(&s)[1].starts_with("T2 · Drill 3 mm"));
    s.redo();
    let page = s.active_cnc().unwrap();
    assert_eq!(page.tool_order, [DRILL, FLAT]);
    assert!(page.group_by_tool);
}

#[test]
fn c76_c77_the_stick_out_line_the_total_and_play_stopping_at_each_change() {
    let mut s = three();
    let tools = &group(&s)["tools"];
    assert_eq!(
        tools["stick_out"],
        "2 tool changes without probe: tools need the same stick-out."
    );
    let time = view(&s)["total"]["time"].as_str().unwrap().to_owned();
    assert!(time.ends_with(" + 2 tool changes"), "{time}");
    let page = s.active_cnc().unwrap().page.id;
    assert!(s.toggle_toolpath_view(&page));
    s.set_play_position(0.0);
    assert_eq!(
        s.play_view().unwrap().tool_line.as_deref(),
        Some("Load: T1 Flat 3.175 mm.")
    );
    let mut stops = Vec::new();
    for clock in [0.0, 1.0e7, 2.0e7] {
        assert!(s.toggle_play(clock));
        assert!(!s.play_tick(clock + 5.0e6), "stops");
        stops.push(s.play_view().unwrap().tool_line.unwrap());
    }
    assert_eq!(
        stops,
        [
            "Tool change: put in T2 Drill 3 mm.",
            "Tool change: put in T1 Flat 3.175 mm.",
            "",
        ]
    );
    // Probe on: no stick-out line, and the change says "then probe".
    let mut s = three();
    let id = s.save_cnc_profile([7; 16], 1).unwrap();
    assert!(s.set_machine_value(&id, "probe", "on", 2).is_ok());
    assert!(s.follow_machine(), "the page takes the machine's Probe");
    assert_eq!(group(&s)["tools"]["stick_out"], Value::Null);
    assert_eq!(file(&s).matches("\nM0\n").count(), 4);
}
