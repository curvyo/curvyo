//! Round corners (`specs/0172-node-edit-overhaul` criteria 90 to 94, 96, 98).

#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

/// A closed square of the given side with its corner at (10, 10), anchors 1 to 4.
fn session(side: f64) -> Session {
    let document = Document::new(1);
    let corners = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)];
    let anchors: Vec<NewAnchor> = corners
        .iter()
        .zip(1..)
        .map(|(&(x, y), n)| NewAnchor::corner(AnchorId::new(1, n), Point::new(10.0 + x, 10.0 + y)))
        .collect();
    let _ = document.create_path(&anchors, true);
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

fn select_corners(session: &mut Session, side: f64) {
    click(session, Point::new(10.0, 10.0), false);
    for (x, y) in [(side, 0.0), (side, side), (0.0, side)] {
        click(session, Point::new(10.0 + x, 10.0 + y), true);
    }
}

fn key(session: &mut Session, name: &str) {
    session.key_down(KeyInput {
        key: name,
        ..KeyInput::default()
    });
}

/// AC 90, 91: the readout of a 10 mm square at r = 8 says the radius is limited to 5 at 4 corners.
#[test]
fn a_square_reports_the_limited_radius() {
    let mut session = session(10.0);
    assert!(!session.corner_round_open(), "nothing selected");
    select_corners(&mut session, 10.0);
    assert!(session.corner_round_available());
    assert!(session.corner_round_open());
    session.corner_round_set_amount(8.0);
    let state = session.corner_round_state();
    assert_eq!((state.rounded, state.limited), (4, 4));
    assert!((state.smallest_limited_mm - 5.0).abs() < 1e-9);
    assert!((state.amount_mm - 8.0).abs() < 1e-12);
}

/// AC 90, 93: Escape writes nothing, Apply is one step, Undo takes it back.
#[test]
fn apply_is_one_step_and_escape_writes_nothing() {
    let mut session = session(40.0);
    select_corners(&mut session, 40.0);
    let steps = session.undo_len();
    assert!(session.corner_round_open());
    session.corner_round_set_amount(4.0);
    assert_eq!(session.undo_len(), steps, "the preview writes nothing");
    key(&mut session, "Escape");
    assert!(!session.corner_round_is_open());
    assert_eq!(session.undo_len(), steps);
    assert!(session.corner_round_open());
    session.corner_round_set_amount(4.0);
    let done = session.corner_round_apply();
    assert!(done.applied);
    assert_eq!(done.rounded, 4);
    assert_eq!(session.undo_len(), steps + 1);
    assert!(!session.corner_round_is_open());
    session.undo();
    assert_eq!(session.undo_len(), steps);
}

/// AC 93: Chamfer needs no more nodes than the corners it cuts.
#[test]
fn chamfer_is_its_own_step() {
    let mut session = session(40.0);
    select_corners(&mut session, 40.0);
    assert!(session.corner_round_open());
    session.corner_round_set_chamfer(true);
    session.corner_round_set_amount(5.0);
    let steps = session.undo_len();
    assert!(session.corner_round_apply().applied);
    assert_eq!(session.undo_len(), steps + 1);
}

/// AC 96: radius and Chamfer are remembered after Cancel.
#[test]
fn the_value_and_the_switch_are_remembered() {
    let mut session = session(40.0);
    select_corners(&mut session, 40.0);
    assert!(session.corner_round_open());
    assert!((session.corner_round_state().amount_mm - 2.0).abs() < 1e-12);
    session.corner_round_set_amount(7.5);
    session.corner_round_set_chamfer(true);
    session.corner_round_cancel();
    assert!(session.corner_round_open());
    let state = session.corner_round_state();
    assert!((state.amount_mm - 7.5).abs() < 1e-12 && state.chamfer);
}

/// AC 98: Delete and the arrows are consumed under the bar, Undo closes it without writing.
#[test]
fn keys_that_write_are_consumed_and_undo_closes() {
    let mut session = session(40.0);
    select_corners(&mut session, 40.0);
    assert!(session.corner_round_open());
    let steps = session.undo_len();
    for name in ["Delete", "ArrowRight", "ArrowUp"] {
        key(&mut session, name);
    }
    assert_eq!(session.undo_len(), steps);
    assert!(session.corner_round_is_open());
    session.key_down(KeyInput {
        key: "z",
        ctrl: true,
        ..KeyInput::default()
    });
    assert!(!session.corner_round_is_open());
    assert_eq!(session.undo_len(), steps);
}

/// AC 98: a tool change closes the bar.
#[test]
fn a_tool_change_closes_the_bar() {
    let mut session = session(40.0);
    select_corners(&mut session, 40.0);
    assert!(session.corner_round_open());
    session.set_tool(Tool::Select);
    assert!(!session.corner_round_is_open());
}
