//! Insert nodes with Divide into (`specs/0172-node-edit-overhaul` criteria 85, 96, 98).

#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{Session, Tool};

fn session(count: u64) -> Session {
    let document = Document::new(1);
    let anchors: Vec<NewAnchor> = (0..count)
        .map(|k| NewAnchor::corner(AnchorId::new(1, k + 1), Point::new(30.0 * k as f64, 50.0)))
        .collect();
    let _ = document.create_path(&anchors, false);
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

#[test]
fn two_segments_with_three_parts_add_four_nodes_in_one_step() {
    let mut session = session(4);
    click(&mut session, Point::new(0.0, 50.0), false);
    click(&mut session, Point::new(30.0, 50.0), true);
    click(&mut session, Point::new(60.0, 50.0), true);
    assert_eq!(session.node_divide_set("3"), "ok");
    assert!(session.node_toolbar_state().can_insert);
    let steps = session.undo_len();
    assert_eq!(session.node_insert_nodes(), 4);
    assert_eq!(session.undo_len(), steps + 1);
    assert_eq!(session.node_toolbar_state().selected_nodes, 3 + 4);
    session.undo();
    assert_eq!(session.undo_len(), steps);
}

#[test]
fn bad_input_changes_nothing_and_a_lone_node_does_nothing() {
    let mut session = session(3);
    assert_eq!(session.node_divide_set("2.5"), "invalid:number");
    assert_eq!(session.node_divide_set("21"), "invalid:range");
    assert_eq!(session.node_divide_set("1"), "invalid:range");
    assert_eq!(session.node_divide_parts(), 2);
    click(&mut session, Point::new(30.0, 50.0), false);
    assert!(!session.node_toolbar_state().can_insert);
    assert_eq!(session.node_insert_nodes(), 0);
}

/// Criterion 98: with an operation bar open Insert nodes does nothing.
#[test]
fn an_open_operation_bar_refuses_insert_nodes() {
    let mut session = session(3);
    click(&mut session, Point::new(0.0, 50.0), false);
    click(&mut session, Point::new(30.0, 50.0), true);
    assert!(session.simplify_open());
    let steps = session.undo_len();
    assert_eq!(session.node_insert_nodes(), 0);
    assert_eq!(session.undo_len(), steps);
    session.simplify_cancel();
}
