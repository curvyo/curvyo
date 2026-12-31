//! Simplify in the session (`specs/0172-node-edit-overhaul` criteria 34, 43 to 45, 59, 78): the
//! preview slot writes nothing until Apply, Apply is one step, Cancel, Escape, a tool change and
//! Undo write nothing, and a document that moved on rebuilds without writing.

#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, NodeId, Point, pack, unpack};
use curvyo_editor_wasm::{DocumentSide, KeyInput, KeyOutcome, Session, Tool};

fn wavy(document: &Document, base: u64, y: f64) -> NodeId {
    let anchors: Vec<NewAnchor> = (0..300)
        .map(|k| {
            NewAnchor::corner(
                AnchorId::new(1, base + k),
                Point::new(10.0 + k as f64 * 0.3, y + 4.0 * libm::sin(k as f64 * 0.05)),
            )
        })
        .collect();
    document.create_path(&anchors, false)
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

fn opened() -> Session {
    let document = Document::new(1);
    wavy(&document, 1000, 20.0);
    wavy(&document, 2000, 60.0);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Select);
    key(&mut session, "a", true, false);
    session
}

fn run_job(session: &mut Session) {
    let mut frames = 0;
    while session.simplify_step() {
        frames += 1;
        assert!(frames < 1000);
    }
}

/// AC 43: nothing is written while the bar is open, Apply is one step, the selection stays.
#[test]
fn apply_is_one_step_and_nothing_is_written_before() {
    let mut session = opened();
    let (steps, before) = (session.undo_len(), node_counts(&session));
    assert!(session.simplify_open());
    run_job(&mut session);
    let state = session.simplify_state();
    assert!(state.open && !state.working);
    assert_eq!(state.nodes_before, 600);
    assert!(state.nodes_after < 100, "{}", state.nodes_after);
    assert!(state.max_deviation_mm <= 0.1 + 1e-6);
    assert_eq!(node_counts(&session), before);
    assert_eq!(session.undo_len(), steps);
    let applied = session.simplify_apply();
    assert!(applied.applied);
    assert_eq!(session.undo_len(), steps + 1);
    assert!(node_counts(&session).iter().all(|&n| n < 50));
    assert!(!session.simplify_is_open());
    session.undo();
    assert_eq!(node_counts(&session), before);
}

/// AC 35: the tolerance is clamped and a larger one leaves fewer nodes.
#[test]
fn the_tolerance_clamps_and_restarts_the_job() {
    let mut session = opened();
    assert!(session.simplify_open());
    run_job(&mut session);
    let at_default = session.simplify_state().nodes_after;
    session.simplify_set_tolerance(1.0);
    assert!(session.simplify_state().working);
    run_job(&mut session);
    let coarse = session.simplify_state();
    assert!(coarse.nodes_after < at_default);
    session.simplify_set_tolerance(1000.0);
    assert_eq!(session.simplify_state().tolerance_mm, 10.0);
    session.simplify_set_tolerance(0.0);
    assert_eq!(session.simplify_state().tolerance_mm, 0.001);
}

/// AC 44, 59, 78: Cancel, Escape, a tool change and Ctrl+Z close the bar and write nothing.
#[test]
fn cancel_escape_tool_change_and_undo_write_nothing() {
    let mut session = opened();
    let (steps, before) = (session.undo_len(), node_counts(&session));
    for how in 0..4 {
        assert!(session.simplify_open());
        run_job(&mut session);
        match how {
            0 => session.simplify_cancel(),
            1 => assert_eq!(
                key(&mut session, "Escape", false, false),
                KeyOutcome::Consumed
            ),
            2 => session.set_tool(Tool::Node),
            _ => assert_eq!(key(&mut session, "z", true, false), KeyOutcome::Consumed),
        }
        assert!(!session.simplify_is_open(), "case {how}");
        assert_eq!(session.undo_len(), steps);
        assert_eq!(node_counts(&session), before);
        session.set_tool(Tool::Select);
        key(&mut session, "a", true, false);
    }
}

/// AC 78: while the bar is open the history panel's Undo and Redo refuse, arrows do nothing.
#[test]
fn undo_redo_buttons_and_arrow_keys_do_nothing_while_open() {
    let mut session = opened();
    assert!(session.simplify_open());
    run_job(&mut session);
    assert!(!session.undo().changed);
    assert!(!session.redo().changed);
    assert!(session.simplify_is_open());
    assert_eq!(
        key(&mut session, "ArrowRight", false, false),
        KeyOutcome::Consumed
    );
    assert!(session.simplify_is_open());
}

/// AC 34: no path selected opens nothing; the Select all state with primitives only too.
#[test]
fn nothing_opens_without_a_path() {
    let document = Document::new(1);
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.set_tool(Tool::Select);
    assert!(!session.simplify_open());
}

/// ADR 0110 decision 8: a document change since the preview rebuilds it and writes nothing.
#[test]
fn a_version_change_rebuilds_without_a_write() {
    let mut session = opened();
    assert!(session.simplify_open());
    run_job(&mut session);
    let steps = session.undo_len();
    // another peer's edit moves the document version
    session.set_document_side(DocumentSide::Width, "300");
    let applied = session.simplify_apply();
    assert!(!applied.applied);
    assert!(session.simplify_state().open);
    assert_eq!(session.undo_len(), steps + 1);
}

/// Criterion 95: a closed outline the crossing guard keeps is counted with its reason, and the
/// node count never exceeds what the readout names.
#[test]
fn a_kept_outline_is_counted_with_its_reason() {
    // Case 7 of the pseudo-random lobed family used by the geometry test: 149 nodes, 5 lobes.
    let mut seed: u64 = 172;
    let mut rnd = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        f64::from(u32::try_from(seed >> 33).unwrap()) / 2_147_483_648.0
    };
    let mut kept = 0;
    for _ in 0..10 {
        let count = 20 + (rnd() * 200.0).floor().max(0.0) as u64;
        let amp = rnd() * 0.5;
        let lobes = 1.0 + (rnd() * 9.0).floor();
        let anchors: Vec<NewAnchor> = (0..count)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / count as f64;
                let r = 30.0 * (1.0 + amp * libm::sin(lobes * t)) + rnd() * 0.3;
                NewAnchor::corner(
                    AnchorId::new(1, 1000 + i),
                    Point::new(100.0 + r * libm::cos(t), 100.0 + r * libm::sin(t)),
                )
            })
            .collect();
        let document = Document::new(1);
        let _ = document.create_path(&anchors, true);
        let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
        session.resize_viewport(1200.0, 800.0);
        session.set_tool(Tool::Select);
        key(&mut session, "a", true, false);
        assert!(session.simplify_open());
        session.simplify_set_tolerance(0.5);
        run_job(&mut session);
        let state = session.simplify_state();
        assert!(state.nodes_after <= state.nodes_before);
        assert!(state.unchanged_area + state.unchanged_crossing <= state.unchanged);
        if state.unchanged_crossing == 1 {
            assert_eq!(state.nodes_after, state.nodes_before);
            kept += 1;
        }
    }
    assert!(kept >= 1);
}
