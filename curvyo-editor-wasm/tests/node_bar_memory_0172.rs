//! The values the operation bars reopen with (`specs/0172-node-edit-overhaul` criterion 96):
//! kept after Apply and Cancel, with the same preview.

#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::cast_precision_loss)]

use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

fn wavy(document: &Document, base: u64, y: f64, count: u64) {
    let anchors: Vec<NewAnchor> = (0..count)
        .map(|k| {
            NewAnchor::corner(
                AnchorId::new(1, base + k),
                Point::new(10.0 + k as f64 * 0.3, y + 4.0 * libm::sin(k as f64 * 0.05)),
            )
        })
        .collect();
    let _ = document.create_path(&anchors, false);
}

fn session(paths: u64) -> Session {
    let document = Document::new(1);
    for k in 0..paths {
        wavy(&document, 1000 * (k + 1), 20.0 + 40.0 * k as f64, 300);
    }
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Select);
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    session
}

fn run(session: &mut Session) {
    let mut frames = 0;
    while session.smart_step() {
        frames += 1;
        assert!(frames < 10_000);
    }
}

#[test]
fn smart_amount_and_angle_survive_cancel_with_the_same_preview() {
    let mut session = session(1);
    assert!(session.smart_open());
    run(&mut session);
    session.smart_set_amount(55.0);
    session.smart_set_corners(true, 20.0);
    run(&mut session);
    let first = session.smart_state();
    session.smart_cancel();
    assert!(session.smart_open());
    run(&mut session);
    let again = session.smart_state();
    assert!((again.amount_percent - 55.0).abs() < 1e-9);
    assert_eq!(again.corner_degrees, 20.0);
    assert_eq!(again.nodes_after, first.nodes_after);
    assert!(again.keep_corners);
}

#[test]
fn keep_corners_off_and_a_node_count_are_remembered() {
    let mut session = session(1);
    assert!(session.smart_open());
    run(&mut session);
    session.smart_set_corners(false, 30.0);
    run(&mut session);
    session.smart_set_nodes(100);
    session.smart_cancel();
    assert!(session.smart_open());
    run(&mut session);
    let state = session.smart_state();
    assert!(!state.keep_corners);
    assert_eq!(state.nodes_after, 100);
}

#[test]
fn a_remembered_node_count_is_clamped_and_several_paths_use_the_percent() {
    let mut one = session(1);
    assert!(one.smart_open());
    run(&mut one);
    one.smart_set_nodes(1);
    let reached = one.smart_state().nodes_after;
    one.smart_cancel();
    assert!(one.smart_open());
    run(&mut one);
    assert_eq!(one.smart_state().nodes_after, reached);
    assert!(reached >= 2);

    let mut many = session(2);
    assert!(many.smart_open());
    run(&mut many);
    many.smart_set_amount(40.0);
    many.smart_cancel();
    assert!(many.smart_open());
    run(&mut many);
    let state = many.smart_state();
    assert!(!state.single_path);
    assert_eq!(state.amount_percent, 40.0);
}

#[test]
fn simplify_tolerance_and_small_paths_threshold_survive_cancel_and_apply() {
    let mut session = session(1);
    assert!(session.simplify_open());
    session.simplify_set_tolerance(0.25);
    session.simplify_cancel();
    assert!(session.simplify_open());
    assert_eq!(session.simplify_state().tolerance_mm, 0.25);
    session.simplify_set_tolerance(2.0);
    while session.simplify_step() {}
    session.simplify_apply();
    assert!(session.simplify_open());
    assert_eq!(session.simplify_state().tolerance_mm, 2.0);
    session.simplify_cancel();

    assert!(session.small_paths_open());
    session.small_paths_set_threshold(3.0);
    session.small_paths_cancel();
    assert!(session.small_paths_open());
    assert_eq!(session.small_paths_state().threshold_mm, 3.0);
}
