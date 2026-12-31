//! Session tests of `specs/x0k2-continue-job` criterion 39 (adrs X14, Frage ftcn A): the reference
//! spots of a mill page in the job, the file, the sent map, the frame box, the time, the switch
//! and the dragged places.

#![allow(clippy::many_single_char_names)]

use curvyo_cnc_core::MoveKind;
use curvyo_document_core::{NodeId, Point, RectBounds};
use serde_json::Value;

use super::super::{Session, Tool};
use super::job::CncBuild;
use super::stock_commands::StockToggle;

const BALL: &str = "builtin-ball-3-175";

/// A CNC page (300 x 300 mm) with a 50 x 30 mm rectangle cut outside 2 mm deep by the end mill.
fn page() -> (Session, NodeId) {
    let mut s = Session::new(5_111);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.cnc", None).unwrap();
    let a = rect(&s, (20.0, 70.0), (70.0, 100.0));
    s.selection.set(&[a]);
    let op = s.press_cnc_profile("outside", false).unwrap();
    s.selection.set(&[]);
    assert_eq!(s.edit_cnc_setting(op, "depth_mm", "2"), Ok(true));
    (s, op)
}

fn rect(s: &Session, a: (f64, f64), b: (f64, f64)) -> NodeId {
    let page = s.active_cnc().unwrap().page;
    let (o, h) = (page.origin, page.size.height.as_mm());
    let at = |(x, y): (f64, f64)| Point::new(o.x + x, o.y + h - y);
    s.document
        .create_rect(RectBounds::from_corners(at(a), at(b)))
}

/// The stock: a 200 x 150 mm board at the page's front-left corner.
fn board(s: &mut Session) -> NodeId {
    let b = rect(s, (0.0, 0.0), (200.0, 150.0));
    s.set_tool(Tool::Select);
    s.selection.set(&[b]);
    assert_eq!(s.stock_toggle(), StockToggle::Off);
    assert!(s.toggle_stock());
    s.selection.set(&[]);
    b
}

fn text(s: &Session) -> String {
    String::from_utf8(s.cnc_export().unwrap().bytes).unwrap()
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.cnc_view_json()).unwrap()
}

fn spots(file: &str) -> usize {
    file.lines().filter(|l| l.contains("Z-0.3")).count()
}

#[test]
fn a_new_mill_page_has_the_marks_on_and_says_why_it_makes_none_without_stock() {
    let (s, _) = page();
    let row = &view(&s)["referenceMarks"];
    assert_eq!(row["on"], true, "{row}");
    assert_eq!(row["reason"], "No marks: no stock on the page", "{row}");
    assert!(row.get("at").is_none());
    assert_eq!(spots(&text(&s)), 0);
}

#[test]
fn converting_a_shape_to_stock_makes_the_two_spots_and_removes_the_reason() {
    let (mut s, _) = page();
    let before = text(&s);
    board(&mut s);
    let row = view(&s)["referenceMarks"].clone();
    assert_eq!(row["on"], true);
    assert!(row.get("reason").is_none(), "{row}");
    let at = row["at"].as_array().unwrap();
    // The cutting box is 18.4 to 71.6 by 68.4 to 101.6 (page mm, Y down: 198.4 to 231.6 here),
    // the gap 1.5875 + 2: one spot beyond each corner.
    assert_eq!(at.len(), 2);
    let file = text(&s);
    assert_eq!(spots(&file), 2, "{file}");
    assert_ne!(file, before);
    let lines: Vec<&str> = file.lines().collect();
    let spindle = lines.iter().position(|l| l.starts_with("M3 S")).unwrap();
    let first_spot = lines.iter().position(|l| l.contains("Z-0.3")).unwrap();
    let first_cut = lines
        .iter()
        .position(|l| l.starts_with("G1") && l.contains("Z-") && !l.contains("Z-0.3"))
        .unwrap();
    assert!(
        spindle < first_spot && first_spot < first_cut,
        "after the start, before the first cut"
    );
}

#[test]
fn switching_the_marks_off_gives_the_job_it_had_before_and_one_undo_step_brings_them_back() {
    let (mut s, _) = page();
    board(&mut s);
    let marked = text(&s);
    assert!(s.set_reference_marks(false));
    assert_eq!(view(&s)["referenceMarks"]["on"], false);
    let plain = text(&s);
    assert_eq!(spots(&plain), 0);
    assert!(plain.len() < marked.len());
    assert!(!s.set_reference_marks(false), "nothing changes");
    s.undo();
    assert_eq!(text(&s), marked);
    assert!(s.set_reference_marks(false));
    assert!(s.set_reference_marks(true));
    assert_eq!(
        text(&s),
        marked,
        "on again: both back at their default places"
    );
}

#[test]
fn a_ball_nose_first_makes_no_marks_and_says_so_before_the_stock() {
    let (mut s, op) = page();
    assert_eq!(s.edit_cnc_setting(op, "tool", BALL), Ok(true));
    assert_eq!(
        view(&s)["referenceMarks"]["reason"],
        "No marks: the first tool is a ball nose"
    );
    board(&mut s);
    assert_eq!(
        view(&s)["referenceMarks"]["reason"],
        "No marks: the first tool is a ball nose"
    );
    assert_eq!(spots(&text(&s)), 0);
}

#[test]
fn a_stock_too_small_for_the_corners_leaves_no_room() {
    let (mut s, _) = page();
    let b = rect(&s, (0.0, 0.0), (72.0, 150.0));
    s.set_tool(Tool::Select);
    s.selection.set(&[b]);
    assert!(s.toggle_stock());
    s.selection.set(&[]);
    assert_eq!(
        view(&s)["referenceMarks"]["reason"],
        "No marks: no room beside the work"
    );
    assert_eq!(spots(&text(&s)), 0);
}

#[test]
fn the_spots_add_to_the_time_and_to_the_box_frame_traces() {
    let (mut s, _) = page();
    board(&mut s);
    let page = s.active_cnc().unwrap();
    let with = s.cnc_job(&page, CncBuild::Cached);
    let frame_with = s
        .cnc_frame_bytes(curvyo_laser_core::job::FrameShape::Rectangle)
        .unwrap();
    assert!(s.set_reference_marks(false));
    let page = s.active_cnc().unwrap();
    let without = s.cnc_job(&page, CncBuild::Cached);
    assert!(with.total.get() > without.total.get());
    assert_eq!(
        with.job
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Mark)
            .count(),
        2
    );
    let frame_without = s
        .cnc_frame_bytes(curvyo_laser_core::job::FrameShape::Rectangle)
        .unwrap();
    assert_ne!(frame_with, frame_without, "the box reaches the marks");
}

#[test]
fn the_sent_job_carries_the_marks_in_its_map() {
    let (mut s, _) = page();
    board(&mut s);
    let id = s.save_cnc_profile([9; 16], 1).unwrap();
    s.set_machine_value(&id, "connector", "127.0.0.1:7447", 2)
        .unwrap();
    s.set_send_link("paired");
    let sent = s.cnc_send_job().unwrap();
    let map = sent.map.unwrap();
    let [first, last] = map.marks.unwrap();
    let file = String::from_utf8(sent.bytes).unwrap();
    let lines: Vec<&str> = file.lines().collect();
    assert!(
        lines[first as usize - 1].starts_with('G') || lines[first as usize - 1].starts_with('M')
    );
    assert!(lines[last as usize - 1].starts_with("G0 Z"));
    assert!(first < last);
    assert!(
        map.operations[0].passes[0] > last,
        "the spots are no pass: the first pass starts after them"
    );
    // The map's points are where the file puts the spots: the XY of the rapid before each `Z-0.3`.
    let at = |line: &str, c: char| -> f64 {
        let i = line.find(c).unwrap() + 1;
        let end = line[i..].find(' ').map_or(line.len(), |e| i + e);
        line[i..end].parse().unwrap()
    };
    let before_spot: Vec<[f64; 2]> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains("Z-0.3"))
        .map(|(i, _)| {
            let rapid = lines[..i].iter().rev().find(|l| l.contains(" X")).unwrap();
            [at(rapid, 'X'), at(rapid, 'Y')]
        })
        .collect();
    let [a, b] = map.references.unwrap();
    for (want, got) in [a, b].iter().zip(&before_spot) {
        assert!(
            (want[0].0 - got[0]).abs() < 0.001 && (want[1].0 - got[1]).abs() < 0.001,
            "{want:?} {got:?}"
        );
    }
    assert!(libm::hypot(a[0].0 - b[0].0, a[1].0 - b[1].0) >= 10.0);
}

#[test]
fn a_moved_mark_is_stored_in_one_step_and_cut_there_without_a_stock() {
    let (mut s, _) = page();
    // Without a stock nothing is drawn or cut, so there is nothing to drag.
    assert!(!s.move_reference_mark(0, 10.0, 290.0));
    let b = board(&mut s);
    let default = text(&s);
    // Page mm, Y down: work (30, 20) is page (30, 280).
    assert!(s.move_reference_mark(0, 30.0, 280.0));
    let moved = text(&s);
    assert_ne!(moved, default);
    assert!(moved.contains("X30 Y20"), "{moved}");
    assert_eq!(spots(&moved), 2);
    s.undo();
    assert_eq!(text(&s), default, "one undo step");
    s.redo();
    // Removing the stock keeps the moved pair (ux-notes X51): the spots are still cut there.
    let moved = text(&s);
    s.set_tool(Tool::Select);
    s.selection.set(&[b]);
    assert_eq!(s.stock_toggle(), StockToggle::Pressed);
    assert!(s.toggle_stock());
    s.selection.set(&[]);
    let released = text(&s);
    assert_eq!(spots(&released), 2, "{released}");
    assert!(released.contains("X30 Y20"), "{released}");
    assert_eq!(released, moved);
}

#[test]
fn a_page_of_a_document_saved_before_has_no_register_and_no_marks() {
    let (mut s, _) = page();
    board(&mut s);
    let id = s.active_cnc().unwrap().id;
    s.document
        .set_process_register(id, "reference_marks", None, "Reference marks off")
        .unwrap();
    assert_eq!(spots(&text(&s)), 0);
    assert_eq!(view(&s)["referenceMarks"]["on"], false);
}

#[test]
fn the_output_group_has_the_row_and_the_canvas_draws_discs_that_can_be_grabbed_and_dropped() {
    let (mut s, _) = page();
    let group = |s: &Session| -> Value { serde_json::from_str(&s.output_group_json()).unwrap() };
    assert_eq!(group(&s)["referenceMarks"]["on"], true);
    assert_eq!(
        group(&s)["referenceMarks"]["reason"],
        "No marks: no stock on the page"
    );
    assert_eq!(s.reference_marks_canvas_json(-1, 0.0, 0.0), "null");
    board(&mut s);
    assert!(group(&s)["referenceMarks"].get("reason").is_none());
    let drawn: Value = serde_json::from_str(&s.reference_marks_canvas_json(-1, 0.0, 0.0)).unwrap();
    assert!(drawn["disc"].as_f64().unwrap() >= 4.0, "{drawn}");
    let marks = drawn["marks"].as_array().unwrap();
    let (x, y) = (marks[0][0].as_f64().unwrap(), marks[0][1].as_f64().unwrap());
    s.set_tool(Tool::Select);
    assert_eq!(s.reference_mark_at(x, y), 0);
    assert_eq!(s.reference_mark_at(x + 200.0, y + 200.0), -1);
    // A disc is grabbed within 8 px all round, also on a diagonal the cross-shaped test would miss.
    let disc = drawn["disc"].as_f64().unwrap();
    let diagonal = (disc + 6.0) / 2.0_f64.sqrt();
    assert!(diagonal > 8.0, "{diagonal}");
    assert_eq!(s.reference_mark_at(x + diagonal, y + diagonal), 0);
    assert_eq!(s.reference_mark_at(x + disc + 9.0, y), -1);
    // A drop 20 px to the right moves mark 1 in one step.
    let before = text(&s);
    assert!(s.drop_reference_mark(0, x + 20.0, y));
    assert_ne!(text(&s), before);
    assert_eq!(spots(&text(&s)), 2);
    s.undo();
    assert_eq!(text(&s), before);
}

/// Criterion 39: only a dialect that sends carries marks. The register stays on the page, the file of a
/// dialect that cannot send has no spot, and the page view has no row for it.
#[test]
fn a_dialect_that_cannot_send_makes_no_spots_and_shows_no_row() {
    use curvyo_cnc_core::{CncCopy, OutputFormat, resize_anchor, write_copy};
    use curvyo_document_core::ProfileChange;

    for format in OutputFormat::ALL {
        let (mut s, _) = page();
        board(&mut s);
        let active = s.active_cnc().unwrap();
        let mut copy: CncCopy = active.copy.clone();
        copy.values.output_format = format;
        let map = write_copy(&copy);
        let contents = s.page_contents().unwrap_or_default();
        let ok = s.recording_unguarded(|this| {
            this.document
                .set_manufacturing_profile(
                    active.id,
                    &map,
                    active.page.size,
                    resize_anchor(&active.copy),
                    ProfileChange::Pick,
                    &contents,
                )
                .unwrap_or(false)
        });
        // Picking the format the page already has changes nothing and says so.
        let _ = ok;
        let marks = spots(&text(&s));
        if format.can_send() {
            assert_eq!(marks, 2, "{format:?} carries the marks");
        } else {
            assert_eq!(marks, 0, "{format:?} cannot send, so it carries none");
            assert!(
                view(&s)["referenceMarks"].is_null() || view(&s).get("referenceMarks").is_none(),
                "{format:?}"
            );
        }
    }
}
