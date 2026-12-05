//! Axis lock of node and handle drags in the Node tool (`specs/0172-node-edit-overhaul`
//! criteria 1 to 8): the locked commit, the origin axes, the Lock badge and the readout while
//! Shift is held after the drag threshold, and their end at Shift up, Escape and the release.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

use curvyo_document_core::{
    AnchorId, AnchorKind, Document, NewAnchor, NodeId, Point, Vec2, pack, unpack,
};
use curvyo_editor_wasm::{KeyInput, Session, Tool};
use curvyo_ui_core::Axis;

const AXIS_GUIDE_ALPHA: u8 = 128;
const AXIS_GUIDE_IDLE_ALPHA: u8 = 51;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn id(n: u64) -> AnchorId {
    AnchorId::new(1, n)
}

fn corner(n: u64, x: f64, y: f64, handle_out: Vec2, kind: AnchorKind) -> NewAnchor {
    NewAnchor {
        id: id(n),
        point: pt(x, y),
        handle_in: Vec2::new(-handle_out.x, -handle_out.y),
        handle_out,
        kind,
    }
}

/// A Node-tool session on an open path A (50, 50), B (150, 50), C (150, 150), A selected.
fn session_with_a_selected(kind: AnchorKind, handle_out: Vec2) -> (Session, NodeId) {
    let document = Document::new(1);
    let path = document.create_path(
        &[
            corner(1, 50.0, 50.0, handle_out, kind),
            corner(2, 150.0, 50.0, Vec2::ZERO, AnchorKind::Corner),
            corner(3, 150.0, 150.0, Vec2::ZERO, AnchorKind::Corner),
        ],
        false,
    );
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Node);
    session.pointer_hover(pt(50.0, 50.0), false, false);
    session.pointer_down(pt(50.0, 50.0), false);
    session.pointer_up(pt(50.0, 50.0), false, false);
    (session, path)
}

fn hold(session: &mut Session, at: Point, shift: bool) {
    session.pointer_hover(at, shift, false);
}

fn anchor(session: &Session, n: u64) -> NewAnchorView {
    let document = unpack(9, &session.pack("0.1.0").unwrap()).unwrap();
    let path = document.object_ids()[0];
    let a = document
        .path(path)
        .unwrap()
        .anchors
        .iter()
        .find(|a| a.id == id(n))
        .unwrap()
        .clone();
    NewAnchorView {
        point: a.point,
        handle_in: a.handle_in,
        handle_out: a.handle_out,
    }
}

struct NewAnchorView {
    point: Point,
    handle_in: Vec2,
    handle_out: Vec2,
}

fn guides(session: &Session) -> (usize, usize) {
    let list = session.draw_list();
    let count = |alpha: u8| {
        list.triangles
            .iter()
            .filter(|v| (v.color.r, v.color.g, v.color.b, v.color.a) == (0x2F, 0x6F, 0xEE, alpha))
            .count()
    };
    (count(AXIS_GUIDE_ALPHA), count(AXIS_GUIDE_IDLE_ALPHA))
}

fn escape(session: &mut Session) {
    session.key_down(KeyInput {
        key: "Escape",
        ..KeyInput::default()
    });
}

/// Criteria 1, 6, 7: a locked node drag shows the badge, the readout and the axes, ends them at
/// Shift up, and a release commits the locked displacement in one history step.
#[test]
fn a_locked_node_drag_shows_its_indicators_and_commits_once() {
    let (mut session, _) = session_with_a_selected(AnchorKind::Corner, Vec2::ZERO);
    let steps = session.undo_len();
    session.pointer_down(pt(50.0, 50.0), false);
    hold(&mut session, pt(80.0, 53.0), false);
    let idle = guides(&session);
    assert_eq!(session.live_readout().unwrap().text, "Δ 30.0, 3.0 mm");
    assert_eq!(session.move_indicators().lock, None);

    hold(&mut session, pt(80.0, 53.0), true);
    assert_eq!(session.live_readout().unwrap().text, "Δ 30.0, 0.0 mm");
    assert_eq!(session.move_indicators().lock, Some(Axis::X));
    let locked = guides(&session);
    assert!(
        locked.0 >= idle.0 + 6 && locked.1 >= idle.1 + 6,
        "two axis quads"
    );

    hold(&mut session, pt(82.0, 90.0), true);
    assert_eq!(session.move_indicators().lock, Some(Axis::Y));
    assert_eq!(session.live_readout().unwrap().text, "Δ 0.0, 40.0 mm");

    hold(&mut session, pt(82.0, 90.0), false);
    assert_eq!(session.move_indicators().lock, None);
    assert_eq!(guides(&session), idle, "gone with Shift");

    hold(&mut session, pt(82.0, 90.0), true);
    session.pointer_up(pt(82.0, 90.0), true, false);
    assert_eq!(anchor(&session, 1).point, pt(50.0, 90.0));
    assert_eq!(session.undo_len(), steps + 1, "one history step");
    assert!(session.live_readout().is_none());
    assert_eq!(session.move_indicators().lock, None);
}

/// Criterion 7: Escape ends the locked drag and writes nothing.
#[test]
fn escape_ends_the_lock_and_writes_nothing() {
    let (mut session, _) = session_with_a_selected(AnchorKind::Corner, Vec2::ZERO);
    let steps = session.undo_len();
    session.pointer_down(pt(50.0, 50.0), false);
    hold(&mut session, pt(80.0, 53.0), true);
    assert_eq!(session.move_indicators().lock, Some(Axis::X));
    escape(&mut session);
    assert_eq!(session.move_indicators().lock, None);
    assert!(session.live_readout().is_none());
    session.pointer_up(pt(80.0, 53.0), true, false);
    assert_eq!(anchor(&session, 1).point, pt(50.0, 50.0));
    assert_eq!(session.undo_len(), steps);
}

/// Criterion 4: a Symmetric node's handle dragged with Shift moves on one axis and the other
/// handle mirrors it.
#[test]
fn a_locked_handle_drag_moves_the_handle_end_on_one_axis() {
    let (mut session, _) = session_with_a_selected(AnchorKind::Symmetric, Vec2::new(10.0, 10.0));
    let steps = session.undo_len();
    session.pointer_hover(pt(60.0, 60.0), false, false);
    session.pointer_down(pt(60.0, 60.0), false);
    hold(&mut session, pt(75.0, 62.0), true);
    assert_eq!(session.move_indicators().lock, Some(Axis::X));
    assert_eq!(session.live_readout().unwrap().text, "Δ 15.0, 0.0 mm");
    session.pointer_up(pt(75.0, 62.0), true, false);
    let a = anchor(&session, 1);
    assert_eq!(a.handle_out, Vec2::new(25.0, 10.0));
    assert_eq!(a.handle_in, Vec2::new(-25.0, -10.0));
    assert_eq!(session.undo_len(), steps + 1);
}

/// Criterion 3: a Shift press adds to the selection and does not lock; the lock needs Shift on
/// a move past the drag threshold.
#[test]
fn shift_at_the_press_is_add_to_selection_not_a_lock() {
    let (mut session, _) = session_with_a_selected(AnchorKind::Corner, Vec2::ZERO);
    session.pointer_hover(pt(150.0, 50.0), true, false);
    session.pointer_down(pt(150.0, 50.0), true);
    assert_eq!(session.move_indicators().lock, None);
    hold(&mut session, pt(150.1, 50.0), true);
    assert_eq!(session.move_indicators().lock, None, "inside the threshold");
    hold(&mut session, pt(170.0, 53.0), true);
    assert_eq!(session.move_indicators().lock, Some(Axis::X));
    session.pointer_up(pt(170.0, 53.0), true, false);
    assert_eq!(
        anchor(&session, 1).point,
        pt(70.0, 50.0),
        "both selected nodes moved"
    );
    assert_eq!(anchor(&session, 2).point, pt(170.0, 50.0));
    assert_eq!(anchor(&session, 3).point, pt(150.0, 150.0));
}
