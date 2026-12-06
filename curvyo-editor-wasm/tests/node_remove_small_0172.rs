//! Remove small paths in the session (`specs/0172-node-edit-overhaul` criteria 47, 48, 50, 55,
//! 59): the preview writes nothing until Apply, Apply is one step that leaves the survivors
//! selected, and Cancel, Escape, a tool change and Undo write nothing.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, NodeId, Point, pack, unpack};
use curvyo_editor_wasm::{DocumentSide, KeyInput, KeyOutcome, Session, Tool};

fn square(document: &Document, first: u64, x: f64, size: f64) -> NodeId {
    let corners = [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)];
    let anchors: Vec<NewAnchor> = corners
        .iter()
        .zip(first..)
        .map(|(&(cx, cy), n)| NewAnchor::corner(AnchorId::new(1, n), Point::new(x + cx, 20.0 + cy)))
        .collect();
    document.create_path(&anchors, true)
}

/// Two specks (0.2 mm), one in a group with a 30 mm square, a 0.3 mm one in a group of its own,
/// and two 20 mm squares: 6 paths, 3 small.
fn opened() -> Session {
    let document = Document::new(1);
    let speck = square(&document, 100, 10.0, 0.2);
    let big = square(&document, 200, 30.0, 30.0);
    let _ = (speck, big);
    square(&document, 300, 70.0, 20.0);
    let lone = square(&document, 400, 100.0, 0.3);
    let twin = square(&document, 500, 110.0, 0.3);
    document.group_objects(&[lone, twin]).unwrap();
    let mixed = document.group_objects(&[speck, big]).unwrap();
    let _ = mixed;
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Select);
    key(&mut session, "a", true);
    session
}

fn key(session: &mut Session, key: &str, ctrl: bool) -> KeyOutcome {
    session.key_down(KeyInput {
        key,
        ctrl,
        ..KeyInput::default()
    })
}

fn leaf_count(session: &Session) -> usize {
    let document = unpack(9, &session.pack("0.1.0").unwrap()).unwrap();
    document
        .object_ids()
        .into_iter()
        .filter(|&id| document.path(id).is_some())
        .count()
}

/// AC 47: an empty selection opens nothing.
#[test]
fn nothing_selected_opens_nothing() {
    let document = Document::new(1);
    square(&document, 100, 10.0, 0.2);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Select);
    assert!(!session.small_paths_open());
}

/// AC 48, 50, 55: the preview counts live, writes nothing, Apply is one step, survivors stay
/// selected, one Undo brings everything back.
#[test]
fn apply_is_one_step_and_nothing_is_written_before() {
    let mut session = opened();
    let (steps, before) = (session.undo_len(), leaf_count(&session));
    assert_eq!(before, 5);
    assert!(session.small_paths_open());
    let state = session.small_paths_state();
    assert!(state.open);
    assert_eq!(state.threshold_mm, 0.5);
    assert_eq!((state.removed, state.total), (3, 5));
    assert_eq!(state.groups_emptied, 1, "the group of two specks goes");
    assert_eq!(leaf_count(&session), before);
    assert_eq!(session.undo_len(), steps);
    // a smaller threshold (diagonal 0.283 mm) takes only the 0.2 mm speck
    session.small_paths_set_threshold(0.3);
    assert_eq!(session.small_paths_state().removed, 1);
    session.small_paths_set_threshold(0.5);
    let applied = session.small_paths_apply();
    assert!(applied.applied);
    assert_eq!(applied.groups_emptied, 1);
    assert_eq!(session.undo_len(), steps + 1);
    assert_eq!(leaf_count(&session), 2);
    assert!(!session.small_paths_is_open());
    assert_eq!(
        session.selected_object_count(),
        2,
        "the survivors stay selected"
    );
    session.undo();
    assert_eq!(leaf_count(&session), before);
}

/// AC 48: the threshold is clamped to 0.001 to 1000 mm.
#[test]
fn the_threshold_clamps() {
    let mut session = opened();
    assert!(session.small_paths_open());
    session.small_paths_set_threshold(5000.0);
    assert_eq!(session.small_paths_state().threshold_mm, 1000.0);
    assert_eq!(session.small_paths_state().removed, 5);
    session.small_paths_set_threshold(0.0);
    assert_eq!(session.small_paths_state().threshold_mm, 0.001);
    assert_eq!(session.small_paths_state().removed, 0);
}

/// AC 59: Cancel, Escape, a tool change and Ctrl+Z close the bar and write nothing; the history
/// panel's Undo refuses.
#[test]
fn cancel_escape_tool_change_and_undo_write_nothing() {
    let mut session = opened();
    let (steps, before) = (session.undo_len(), leaf_count(&session));
    for how in 0..4 {
        assert!(session.small_paths_open());
        match how {
            0 => session.small_paths_cancel(),
            1 => assert_eq!(key(&mut session, "Escape", false), KeyOutcome::Consumed),
            2 => session.set_tool(Tool::Node),
            _ => assert_eq!(key(&mut session, "z", true), KeyOutcome::Consumed),
        }
        assert!(!session.small_paths_is_open(), "case {how}");
        assert_eq!(session.undo_len(), steps);
        assert_eq!(leaf_count(&session), before);
        session.set_tool(Tool::Select);
        key(&mut session, "a", true);
    }
    assert!(session.small_paths_open());
    assert!(!session.undo().changed);
    assert!(session.small_paths_is_open());
}

/// A document change since the preview rebuilds it and writes nothing.
#[test]
fn a_version_change_rebuilds_without_a_write() {
    let mut session = opened();
    assert!(session.small_paths_open());
    let steps = session.undo_len();
    session.set_document_side(DocumentSide::Width, "300");
    assert!(!session.small_paths_apply().applied);
    assert!(session.small_paths_state().open);
    assert_eq!(session.undo_len(), steps + 1);
}

/// Opening one operation bar closes the other.
#[test]
fn one_bar_at_a_time() {
    let mut session = opened();
    assert!(session.small_paths_open());
    assert!(session.simplify_open());
    assert!(!session.small_paths_is_open());
    assert!(session.small_paths_open());
    assert!(!session.simplify_is_open());
}

/// UX 6.1: Enter on the canvas asks the host to apply the open bar; in a field the key is the
/// DOM's; nothing is written by the key itself.
#[test]
fn enter_on_the_canvas_asks_for_apply_and_in_a_field_is_ignored() {
    let mut session = opened();
    assert!(session.small_paths_open());
    let steps = session.undo_len();
    let in_field = KeyInput {
        key: "Enter",
        dom_blocked: true,
        ..KeyInput::default()
    };
    assert_eq!(session.key_down(in_field), KeyOutcome::Ignored);
    assert_eq!(key(&mut session, "Enter", false), KeyOutcome::ApplyBar);
    assert_eq!(KeyOutcome::ApplyBar.code(), "apply-bar");
    assert_eq!(session.undo_len(), steps);
    assert!(session.small_paths_is_open());
    assert!(session.small_paths_apply().applied);
    assert_eq!(session.undo_len(), steps + 1);
}
