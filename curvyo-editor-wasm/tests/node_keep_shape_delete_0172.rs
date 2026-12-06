//! Delete, keep shape (`specs/0172-node-edit-overhaul` criteria 86, 98), through the key table.

#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{KeyInput, KeyOutcome, Session, Tool};

fn session(points: &[(f64, f64)], closed: bool) -> Session {
    let document = Document::new(1);
    let anchors: Vec<NewAnchor> = points
        .iter()
        .enumerate()
        .map(|(k, &(x, y))| NewAnchor::corner(AnchorId::new(1, k as u64 + 1), Point::new(x, y)))
        .collect();
    let _ = document.create_path(&anchors, closed);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Node);
    session
}

fn click(session: &mut Session, at: Point, shift: bool) {
    session.pointer_hover(at, shift, false);
    session.pointer_down(at, shift);
    session.pointer_up(at, shift, false);
}

fn press(session: &mut Session, key: &str, ctrl: bool, repeat: bool) -> KeyOutcome {
    session.key_down(KeyInput {
        key,
        ctrl,
        repeat,
        ..KeyInput::default()
    })
}

const LINE: [(f64, f64); 4] = [(0.0, 50.0), (30.0, 50.0), (60.0, 50.0), (90.0, 50.0)];

/// A held key deletes once; a plain Delete is unchanged and keeps no shape.
#[test]
fn ctrl_delete_deletes_once_and_a_repeat_does_nothing() {
    let mut s = session(&LINE, false);
    click(&mut s, Point::new(30.0, 50.0), false);
    let steps = s.undo_len();
    assert_eq!(press(&mut s, "Delete", true, true), KeyOutcome::Ignored);
    assert_eq!(s.undo_len(), steps);
    assert_eq!(
        press(&mut s, "Backspace", true, false),
        KeyOutcome::DeletedKeepShape
    );
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(
        s.take_node_delete_notice(),
        "",
        "a straight run fits exactly"
    );
}

/// Ctrl+Delete outside the Node tool or without nodes is not handled.
#[test]
fn it_needs_the_node_tool_and_selected_nodes() {
    let mut s = session(&LINE, false);
    assert_eq!(press(&mut s, "Delete", true, false), KeyOutcome::Ignored);
    s.set_tool(Tool::Select);
    assert_eq!(press(&mut s, "Delete", true, false), KeyOutcome::Ignored);
}

/// A path never drops below 2 nodes: the whole delete is refused with its notice.
#[test]
fn the_floor_refuses_with_a_notice() {
    let mut s = session(&LINE[..2], false);
    click(&mut s, Point::new(0.0, 50.0), false);
    let steps = s.undo_len();
    press(&mut s, "Delete", true, false);
    assert_eq!(s.undo_len(), steps);
    assert_eq!(s.take_node_delete_notice(), "refused:open");
    assert_eq!(s.take_node_delete_notice(), "", "told once");
}

/// A square corner cannot be fitted: the notice carries the deviation.
#[test]
fn a_square_corner_says_the_deviation() {
    let mut s = session(&[(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)], true);
    click(&mut s, Point::new(40.0, 0.0), false);
    assert!(s.node_delete_keep_shape());
    let notice = s.take_node_delete_notice();
    assert!(notice.starts_with("deviation:"), "{notice}");
}

/// Criterion 98: with an operation bar open the key is consumed and nothing is written.
#[test]
fn an_open_bar_consumes_the_key() {
    let mut s = session(&LINE, false);
    click(&mut s, Point::new(30.0, 50.0), false);
    assert!(s.simplify_open());
    let steps = s.undo_len();
    assert_eq!(press(&mut s, "Delete", true, false), KeyOutcome::Consumed);
    assert_eq!(s.undo_len(), steps);
    s.simplify_cancel();
}
