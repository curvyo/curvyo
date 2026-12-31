//! Smart simplify in the session (`specs/0172-node-edit-overhaul` criteria 61 to 65, 72 to 73,
//! 76 to 78): the order is built in frames, the slider replays a prefix, nothing is written until
//! Apply, Apply is one step, and the closing rules are those of the other operation bars.

#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss
)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, NodeId, Point, pack, unpack};
use curvyo_editor_wasm::{DocumentSide, KeyInput, KeyOutcome, Session, Tool};

fn wavy(document: &Document, base: u64, y: f64, count: u64, closed: bool) -> NodeId {
    let anchors: Vec<NewAnchor> = (0..count)
        .map(|k| {
            NewAnchor::corner(
                AnchorId::new(1, base + k),
                Point::new(10.0 + k as f64 * 0.3, y + 4.0 * libm::sin(k as f64 * 0.05)),
            )
        })
        .collect();
    document.create_path(&anchors, closed)
}

fn node_counts(session: &Session) -> Vec<usize> {
    let document = unpack(9, &session.pack("0.1.0").unwrap()).unwrap();
    document
        .object_ids()
        .into_iter()
        .filter_map(|id| document.path(id))
        .map(|p| p.anchors.len())
        .collect()
}

fn key(session: &mut Session, key: &str, ctrl: bool, shift: bool) -> KeyOutcome {
    session.key_down(KeyInput {
        key,
        ctrl,
        shift,
        ..KeyInput::default()
    })
}

fn open_with(document: &Document) -> Session {
    let mut session = Session::open(2, &pack(document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Select);
    key(&mut session, "a", true, false);
    session
}

fn one_path(count: u64) -> Session {
    let document = Document::new(1);
    wavy(&document, 1000, 20.0, count, false);
    open_with(&document)
}

fn two_paths() -> Session {
    let document = Document::new(1);
    wavy(&document, 1000, 20.0, 300, false);
    wavy(&document, 2000, 60.0, 300, false);
    open_with(&document)
}

fn run(session: &mut Session) {
    let mut frames = 0;
    while session.smart_step() {
        frames += 1;
        assert!(frames < 10_000);
    }
}

/// AC 61, 62, 73: 30 % of 300 nodes leaves 210, nothing is written before Apply, Apply is one step.
#[test]
fn thirty_percent_leaves_210_and_apply_is_one_step() {
    let mut session = one_path(300);
    let (steps, before) = (session.undo_len(), node_counts(&session));
    assert!(session.smart_open());
    assert!(session.smart_state().working);
    run(&mut session);
    let state = session.smart_state();
    assert!(state.open && !state.working && state.single_path);
    assert_eq!((state.nodes_before, state.nodes_after), (300, 210));
    assert_eq!(state.amount_percent, 30.0);
    assert!(state.max_deviation_mm > 0.0 && state.keep_corners);
    assert_eq!(node_counts(&session), before);
    assert_eq!(session.undo_len(), steps);
    let applied = session.smart_apply();
    assert!(applied.applied && applied.corners_removed == 0);
    assert_eq!(session.undo_len(), steps + 1);
    assert_eq!(node_counts(&session), vec![210]);
    assert!(!session.smart_is_open());
    session.undo();
    assert_eq!(node_counts(&session), before);
}

/// AC 62, 63: the Nodes field and the amount agree; 0 % is nothing to do and writes nothing.
#[test]
fn nodes_and_amount_agree_and_zero_does_nothing() {
    let mut session = one_path(300);
    assert!(session.smart_open());
    run(&mut session);
    session.smart_set_nodes(100);
    let state = session.smart_state();
    assert_eq!(state.nodes_after, 100);
    assert!((state.amount_percent - 200.0 / 3.0).abs() < 1e-9);
    session.smart_set_amount(0.0);
    let state = session.smart_state();
    assert_eq!((state.nodes_after, state.nodes_before), (300, 300));
    let steps = session.undo_len();
    assert!(!session.smart_apply().applied);
    assert_eq!(session.undo_len(), steps);
    assert!(!session.smart_is_open());
}

/// AC 65: the survivors at a higher amount are a subset (the count falls monotonically and the
/// preview replays without a new job); a prefix replay needs no frames.
#[test]
fn the_slider_replays_the_order() {
    let mut session = one_path(300);
    assert!(session.smart_open());
    run(&mut session);
    let mut previous = 301;
    for percent in [10.0, 30.0, 50.0, 70.0, 90.0, 100.0] {
        session.smart_set_amount(percent);
        let state = session.smart_state();
        assert!(!state.working, "no frames after the order is built");
        assert!(state.nodes_after < previous);
        assert!(state.nodes_after >= state.reachable_nodes);
        previous = state.nodes_after;
    }
    assert_eq!(previous, session.smart_state().reachable_nodes);
}

/// AC 66, 67: Keep corners changes the order; the corner angle is clamped.
#[test]
fn keep_corners_and_the_angle_rebuild_the_order() {
    let mut session = one_path(300);
    assert!(session.smart_open());
    run(&mut session);
    session.smart_set_corners(false, 1.0);
    assert!(session.smart_state().working);
    assert_eq!(session.smart_state().corner_degrees, 5.0);
    run(&mut session);
    session.smart_set_corners(true, 500.0);
    assert_eq!(session.smart_state().corner_degrees, 90.0);
    assert!(session.smart_state().keep_corners);
}

/// AC 62: several paths get the rule each; the total shows and the Nodes field is read only.
#[test]
fn several_paths_each_take_their_share() {
    let mut session = two_paths();
    assert!(session.smart_open());
    run(&mut session);
    let state = session.smart_state();
    assert!(!state.single_path);
    assert_eq!((state.nodes_before, state.nodes_after), (600, 420));
    session.smart_set_nodes(10);
    assert_eq!(session.smart_state().nodes_after, 420);
    assert!(session.smart_apply().applied);
    assert_eq!(node_counts(&session), vec![210, 210]);
}

/// AC 76: a path with fewer than 4 nodes has no node to spare; a 4-node closed path snaps to 25 %.
#[test]
fn small_paths_are_too_few_or_snap() {
    let document = Document::new(1);
    wavy(&document, 1000, 20.0, 3, true);
    let mut session = open_with(&document);
    assert!(session.smart_open());
    run(&mut session);
    assert!(session.smart_state().too_few);
    assert!(!session.smart_apply().applied);

    let document = Document::new(1);
    wavy(&document, 1000, 20.0, 4, true);
    let mut session = open_with(&document);
    assert!(session.smart_open());
    run(&mut session);
    session.smart_set_amount(100.0);
    let state = session.smart_state();
    assert!(!state.too_few);
    assert_eq!((state.nodes_after, state.amount_percent), (3, 25.0));
}

/// AC 77, 59, 78: Cancel, Escape, a tool change and Ctrl+Z close the bar and write nothing; the
/// history buttons and arrows do nothing while it is open.
#[test]
fn cancel_escape_tool_change_and_undo_write_nothing() {
    let mut session = two_paths();
    let (steps, before) = (session.undo_len(), node_counts(&session));
    for how in 0..4 {
        assert!(session.smart_open());
        run(&mut session);
        if how == 0 {
            assert!(!session.undo().changed && !session.redo().changed);
            assert_eq!(
                key(&mut session, "ArrowRight", false, false),
                KeyOutcome::Consumed
            );
            assert!(session.smart_is_open());
            session.smart_cancel();
        } else if how == 1 {
            assert_eq!(
                key(&mut session, "Escape", false, false),
                KeyOutcome::Consumed
            );
        } else if how == 2 {
            session.set_tool(Tool::Node);
        } else {
            assert_eq!(key(&mut session, "z", true, false), KeyOutcome::Consumed);
        }
        assert!(!session.smart_is_open(), "case {how}");
        assert_eq!(session.undo_len(), steps);
        assert_eq!(node_counts(&session), before);
        session.set_tool(Tool::Select);
        key(&mut session, "a", true, false);
    }
}

/// AC 61: with no path selected nothing opens.
#[test]
fn nothing_opens_without_a_path() {
    let document = Document::new(1);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Select);
    assert!(!session.smart_open());
}

/// ADR 0110 decision 8: a document change since the preview rebuilds it and writes nothing.
#[test]
fn a_version_change_rebuilds_without_a_write() {
    let mut session = one_path(300);
    assert!(session.smart_open());
    run(&mut session);
    let steps = session.undo_len();
    session.set_document_side(DocumentSide::Width, "300");
    let applied = session.smart_apply();
    assert!(!applied.applied);
    assert!(session.smart_state().open);
    assert_eq!(session.undo_len(), steps + 1);
}
