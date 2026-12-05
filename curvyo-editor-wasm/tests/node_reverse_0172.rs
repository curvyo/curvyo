//! Reverse direction and the path direction view in the session (`specs/0172-node-edit-overhaul`
//! criteria 20, 25, 27 to 29, 31, 33): one step for many paths, the disabled state, Ctrl+Z, and the
//! view flag that is never written.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::cast_possible_truncation
)]

use curvyo_document_core::{
    AnchorId, Document, Length, NewAnchor, NodeId, Point, RectBounds, pack, unpack,
};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn open_path(document: &Document, base: u64, y: f64) -> NodeId {
    document.create_path(
        &[
            NewAnchor::corner(AnchorId::new(1, base), pt(10.0, y)),
            NewAnchor::corner(AnchorId::new(1, base + 1), pt(60.0, y)),
            NewAnchor::corner(AnchorId::new(1, base + 2), pt(110.0, y)),
        ],
        false,
    )
}

fn first_ids(session: &Session) -> Vec<u64> {
    let document = unpack(9, &session.pack("0.1.0").unwrap()).unwrap();
    document
        .object_ids()
        .into_iter()
        .filter_map(|id| document.path(id))
        .map(|p| p.anchors[0].id.as_u128() as u64)
        .collect()
}

fn select_all(session: &mut Session) {
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
}

/// AC 28, 29, 33: two paths reverse in one step and Ctrl+Z restores them.
#[test]
fn reversing_many_paths_is_one_undoable_step() {
    let document = Document::new(1);
    open_path(&document, 1, 10.0);
    open_path(&document, 10, 40.0);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Select);
    select_all(&mut session);
    assert!(session.reverse_enabled());
    let steps = session.undo_len();
    let before = first_ids(&session);
    let outcome = session.reverse_direction();
    assert_eq!((outcome.reversed, outcome.locked), (2, 0));
    assert_eq!(first_ids(&session), vec![3, 12]);
    assert_eq!(session.undo_len(), steps + 1);
    session.undo();
    assert_eq!(first_ids(&session), before);
}

/// AC 28: only primitives selected: dimmed, and a press writes nothing.
#[test]
fn only_primitives_give_no_write_and_a_disabled_state() {
    let document = Document::new(1);
    let _ = document.create_rect(RectBounds {
        origin: pt(0.0, 0.0),
        width: Length::from_mm(10.0),
        height: Length::from_mm(10.0),
    });
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Select);
    select_all(&mut session);
    assert!(!session.reverse_enabled());
    let steps = session.undo_len();
    let outcome = session.reverse_direction();
    assert_eq!(outcome.reversed, 0);
    assert_eq!(session.undo_len(), steps);
}

/// AC 33: a locked path inside the selection is skipped and counted.
#[test]
fn a_locked_path_is_skipped_and_counted() {
    let document = Document::new(1);
    let a = open_path(&document, 1, 10.0);
    let b = open_path(&document, 10, 40.0);
    document.group_objects(&[a, b]).unwrap();
    document.set_node_locked(&[b], true).unwrap();
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Select);
    session.resize_viewport(1200.0, 800.0);
    select_all(&mut session);
    let outcome = session.reverse_direction();
    assert_eq!((outcome.reversed, outcome.locked), (1, 1));
}

/// AC 20, 25, 27: the view is off at start, a toggle writes nothing and adds no history step, and
/// the marks are drawn while it is on.
#[test]
fn the_direction_view_is_session_only_and_draws_marks() {
    let document = Document::new(1);
    open_path(&document, 1, 10.0);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Node);
    assert!(!session.show_direction());
    let steps = session.undo_len();
    let packed = session.pack("0.1.0").unwrap();
    let off = session.draw_list().triangle_count();
    session.set_show_direction(true);
    assert!(session.show_direction());
    assert!(
        session.draw_list().triangle_count() > off,
        "marks are drawn"
    );
    session.set_show_direction(false);
    assert_eq!(session.draw_list().triangle_count(), off);
    assert_eq!(session.undo_len(), steps);
    assert_eq!(session.pack("0.1.0").unwrap(), packed, "no document diff");
}
