//! The Reference marks of a laser page in the session (`specs/x0k2-continue-job` criteria 35, 36
//! and 38; adrs X14; UX notes 18.2): default on for a new page, the switch, a moved mark, the
//! reason line and the job map that goes to the connector.

use super::{cut, laser_with_square, undo_label, view};
use crate::session::Session;

fn new_page_with_square() -> (Session, curvyo_document_core::NodeId) {
    let mut s = Session::new(290_002);
    s.add_page_of_kind("curvyo.laser", None).unwrap();
    let origin = s
        .active_manufacturing()
        .unwrap()
        .page
        .clone()
        .unwrap()
        .origin;
    let at = |x: f64, y: f64| (origin.x + x, origin.y + y);
    let square = super::draw_rect(&mut s, at(40.0, 40.0), at(60.0, 60.0));
    s.selection.set(&[]);
    (s, square)
}

#[test]
fn c35_a_new_laser_page_has_the_marks_on_and_the_job_makes_them() {
    let (mut s, square) = new_page_with_square();
    cut(&mut s, &[square]);
    let row = &view(&s)["referenceMarks"];
    assert_eq!(row["on"], true);
    assert!(row.get("reason").is_none());
    let at = row["at"].as_array().unwrap();
    assert_eq!(at.len(), 2, "{row}");
}

#[test]
fn c35_off_and_on_are_two_named_steps_and_off_makes_no_marks() {
    let (mut s, square) = new_page_with_square();
    cut(&mut s, &[square]);
    assert!(s.set_reference_marks(false));
    assert_eq!(undo_label(&mut s), "Reference marks off");
    assert_eq!(view(&s)["referenceMarks"]["on"], false);
    assert!(view(&s)["referenceMarks"].get("at").is_none());
    assert!(!s.set_reference_marks(false), "no change writes no step");
    assert!(s.set_reference_marks(true));
    assert_eq!(undo_label(&mut s), "Reference marks on");
}

#[test]
fn c35_head_position_makes_no_marks_and_says_why_while_the_switch_stays_on() {
    let (mut s, square) = new_page_with_square();
    cut(&mut s, &[square]);
    assert!(s.set_start("head_position"));
    let row = &view(&s)["referenceMarks"];
    assert_eq!(row["on"], true);
    assert_eq!(row["reason"], "No marks: Start is Head position");
    assert!(row.get("at").is_none());
}

#[test]
fn c36_a_dragged_mark_is_one_step_and_the_pair_keeps_ten_millimetres() {
    let (mut s, square) = new_page_with_square();
    cut(&mut s, &[square]);
    let first = view(&s)["referenceMarks"]["at"].clone();
    assert!(s.move_reference_mark(0, 20.0, 150.0));
    assert_eq!(undo_label(&mut s), "Move reference mark");
    let moved = view(&s)["referenceMarks"]["at"].clone();
    assert_ne!(first, moved);
    assert_eq!(moved[0][0], 20.0);
    assert_eq!(moved[0][1], 150.0);
    assert_eq!(moved[1], first[1], "the other mark stays");
    assert!(
        !s.move_reference_mark(0, 20.0, 150.0),
        "same place, no step"
    );
    assert!(!s.move_reference_mark(2, 20.0, 150.0), "only two marks");
    let other = (moved[1][0].as_f64().unwrap(), moved[1][1].as_f64().unwrap());
    assert!(s.move_reference_mark(0, other.0 + 1.0, other.1));
    let at = view(&s)["referenceMarks"]["at"].clone();
    let (dx, dy) = (
        at[0][0].as_f64().unwrap() - other.0,
        at[0][1].as_f64().unwrap() - other.1,
    );
    assert!(libm::hypot(dx, dy) >= 10.0 - 1e-6, "{at}");
}

#[test]
fn c38_the_job_for_the_connector_carries_the_marks_as_its_map() {
    let (mut s, square) = new_page_with_square();
    cut(&mut s, &[square]);
    let profile = super::send_tests::connector_profile_id(&mut s);
    assert!(s.pick_machine_profile(&profile));
    s.set_send_link("paired");
    let sent = s.send_job().expect("send is enabled");
    let map = sent.map.expect("a laser job with marks has a map");
    assert_eq!(map.operations.len(), 0, "a laser map names no operations");
    let marks = map.marks.unwrap();
    let text = String::from_utf8(sent.bytes).unwrap();
    assert!(marks[0] >= 1 && marks[0] <= marks[1], "{marks:?}");
    assert!(usize::try_from(marks[1]).unwrap() < text.lines().count());
    assert!(map.references.is_some());
}

#[test]
fn c38_without_marks_a_job_has_no_map() {
    let (mut s, square) = laser_with_square();
    cut(&mut s, &[square]);
    let profile = super::send_tests::connector_profile_id(&mut s);
    assert!(s.pick_machine_profile(&profile));
    s.set_send_link("paired");
    assert!(s.send_job().unwrap().map.is_none());
}

/// The marks on the canvas, in screen px, after the job was built by the view (criterion 36,
/// ux-notes 18.3).
#[test]
fn c36_the_canvas_draws_two_crosses_in_the_look_of_the_operation_that_burns_them() {
    let (mut s, square) = new_page_with_square();
    let _ = cut(&mut s, &[square]);
    let _ = view(&s);
    let drawn = s.reference_marks_canvas(None).expect("marks are drawn");
    assert!(drawn.cut, "a Cut operation burns them: the red line");
    assert!(drawn.half >= 6.0, "never smaller than 12 px across");
    assert_ne!(drawn.marks[0], drawn.marks[1]);
    let json: serde_json::Value =
        serde_json::from_str(&s.reference_marks_canvas_json(-1, 0.0, 0.0)).unwrap();
    assert_eq!(json["marks"].as_array().unwrap().len(), 2);
    assert!(s.set_reference_marks(false));
    let _ = view(&s);
    assert_eq!(
        s.reference_marks_canvas_json(-1, 0.0, 0.0),
        "null",
        "off draws nothing"
    );
}

#[test]
fn c36_a_press_grabs_a_cross_only_in_the_select_tool_and_only_where_no_object_is() {
    let (mut s, square) = new_page_with_square();
    let _ = cut(&mut s, &[square]);
    let _ = view(&s);
    s.set_tool(crate::session::Tool::Select);
    let drawn = s.reference_marks_canvas(None).unwrap();
    for (index, [x, y]) in drawn.marks.into_iter().enumerate() {
        assert_eq!(s.reference_mark_at(x, y), i32::try_from(index).unwrap());
        assert_eq!(
            s.reference_mark_at(x + 7.0, y),
            i32::try_from(index).unwrap(),
            "within 8 px"
        );
        assert_eq!(s.reference_mark_at(x + 30.0, y + 30.0), -1);
    }
    s.set_tool(crate::session::Tool::Pen);
    assert_eq!(
        s.reference_mark_at(drawn.marks[0][0], drawn.marks[0][1]),
        -1,
        "another tool does not move them"
    );
    s.set_tool(crate::session::Tool::Select);
    // An object with its outline through mark 1 wins: the press is the work's.
    let origin = s
        .active_manufacturing()
        .unwrap()
        .page
        .clone()
        .unwrap()
        .origin;
    let [x, y] = drawn.marks[0];
    let at = s.screen_to_document(x, y);
    let _ = (
        origin,
        super::draw_rect(&mut s, (at.x - 4.0, at.y - 4.0), (at.x, at.y + 4.0)),
    );
    s.selection.set(&[]);
    s.set_tool(crate::session::Tool::Select);
    assert_eq!(s.reference_mark_at(x, y), -1, "objects win");
}

#[test]
fn c36_a_held_mark_shows_where_it_would_drop_and_a_drop_is_one_step() {
    let (mut s, square) = new_page_with_square();
    let _ = cut(&mut s, &[square]);
    let _ = view(&s);
    let first = s.reference_marks_canvas(None).unwrap();
    let to = (first.marks[0][0] + 40.0, first.marks[0][1] - 20.0);
    let held = s.reference_marks_canvas(Some((0, to.0, to.1))).unwrap();
    assert_ne!(held.marks[0], first.marks[0], "the preview moves it");
    assert_eq!(held.marks[1], first.marks[1]);
    assert_eq!(
        s.reference_marks_canvas(None).unwrap(),
        first,
        "nothing is stored by a preview"
    );
    assert!(s.drop_reference_mark(0, to.0, to.1));
    assert_eq!(undo_label(&mut s), "Move reference mark");
    let _ = view(&s);
    let dropped = s.reference_marks_canvas(None).unwrap();
    assert!(
        (dropped.marks[0][0] - held.marks[0][0]).abs() < 0.01,
        "{dropped:?} {held:?}"
    );
    assert!((dropped.marks[0][1] - held.marks[0][1]).abs() < 0.01);
}
