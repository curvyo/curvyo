//! Edge pan of an object drag (`specs/0004-canvas-navigation-and-selection` criterion 20a):
//! the view follows a Select move whose pointer rests at or past the canvas edge.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{Document, Point, Shape};
use curvyo_editor_wasm::{Session, Tool};

fn document_of(session: &Session) -> Document {
    let bytes = session.pack("0.1.0").expect("pack");
    curvyo_document_core::unpack(99, &bytes).expect("unpack")
}

fn rect_x(session: &Session) -> f64 {
    let document = document_of(session);
    let id = document.object_ids()[0];
    let Shape::Rect { bounds, .. } = document.primitive(id).expect("exists").shape else {
        panic!("expected rect");
    };
    bounds.origin.x
}

/// A session with one 20 mm square at the document origin, Select active, nothing selected.
fn session_with_square() -> Session {
    let mut session = Session::new(1);
    session.resize_viewport(800.0, 600.0);
    session.set_tool(Tool::Rectangle);
    session.pointer_down(Point::new(0.0, 0.0), false);
    session.pointer_up(Point::new(20.0, 20.0), false, false);
    session.set_tool(Tool::Select);
    session
}

/// Presses on the square, drags the pointer to screen `(x, y)`.
fn grab_and_drag_to(session: &mut Session, x: f64, y: f64) {
    session.pointer_down(Point::new(10.0, 10.0), false);
    let target = session.screen_to_document(x, y);
    session.pointer_hover(target, false, false);
}

#[test]
fn a_move_held_past_the_edge_scrolls_the_view_and_the_object_follows() {
    let mut session = session_with_square();
    let origin_before = session.screen_to_document(0.0, 0.0);
    grab_and_drag_to(&mut session, 830.0, 300.0);
    let origin_at_edge = session.screen_to_document(0.0, 0.0);
    assert!(
        (origin_at_edge.x - origin_before.x).abs() < 1e-9,
        "the plain drag does not pan"
    );

    let mut moved_ticks = 0;
    for _ in 0..10 {
        if session.edge_pan_tick(1.0) {
            moved_ticks += 1;
        }
    }
    assert_eq!(moved_ticks, 10, "a resting pointer keeps ticking");
    let origin_after = session.screen_to_document(0.0, 0.0);
    assert!(
        origin_after.x > origin_before.x + 1.0,
        "the view scrolled right"
    );

    session.pointer_up(session.screen_to_document(830.0, 300.0), false, false);
    // The pointer is still at screen x = 830: the square moved by the drag plus the panned span.
    let pointer_doc = session.screen_to_document(830.0, 300.0);
    assert!((rect_x(&session) - (pointer_doc.x - 10.0)).abs() < 1e-6);
    assert!(
        rect_x(&session) > origin_at_edge.x + 800.0 / 3.78,
        "further than the visible span"
    );
}

#[test]
fn release_ends_the_pan_and_one_undo_restores_the_object() {
    let mut session = session_with_square();
    grab_and_drag_to(&mut session, 830.0, 300.0);
    for _ in 0..5 {
        assert!(session.edge_pan_tick(1.0));
    }
    session.pointer_up(session.screen_to_document(830.0, 300.0), false, false);
    assert!(!session.edge_pan_tick(1.0), "no drag, no pan");
    let origin = session.screen_to_document(0.0, 0.0);
    assert!(!session.edge_pan_tick(1.0));
    assert_eq!(session.screen_to_document(0.0, 0.0), origin);

    let _ = session.undo();
    assert!(rect_x(&session).abs() < 1e-9, "one undo puts it back");
}

#[test]
fn the_pointer_inside_the_band_or_no_drag_does_not_pan() {
    let mut session = session_with_square();
    assert!(!session.edge_pan_tick(1.0), "idle");
    grab_and_drag_to(&mut session, 400.0, 300.0);
    assert!(!session.edge_pan_tick(1.0), "pointer well inside");
    session.pointer_up(session.screen_to_document(400.0, 300.0), false, false);
}

#[test]
fn escape_cancels_the_drag_and_ends_the_pan() {
    let mut session = session_with_square();
    grab_and_drag_to(&mut session, 830.0, 300.0);
    assert!(session.edge_pan_tick(1.0));
    let _ = session.escape();
    assert!(!session.edge_pan_tick(1.0));
    assert!(rect_x(&session).abs() < 1e-9);
}
