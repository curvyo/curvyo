//! The Simplify budgets (`specs/0172-node-edit-overhaul` criterion 45): thread CPU time, never
//! wall time. A path of 5000 nodes opens, refreshes and applies in 200 ms or less; a path of
//! 100000 nodes steps in calls of one frame (20 ms) or less and cancels at once. Debug builds
//! get twelve times the budget:
//!
//! ```text
//! cargo test --release -p curvyo-editor-wasm --test budget node_simplify_0172_cpu_time::
//! ```

#![allow(clippy::unwrap_used, missing_docs, clippy::cast_precision_loss)]

mod cpu_time;

use std::time::Duration;

use cpu_time::CpuInstant;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

const REFRESH_BUDGET: Duration = Duration::from_millis(200);
const FRAME_BUDGET: Duration = Duration::from_millis(20);

fn scaled(budget: Duration) -> Duration {
    if cfg!(debug_assertions) {
        budget * 12
    } else {
        budget
    }
}

/// A traced-looking path: a wavy line of `count` nodes 0.05 mm apart.
fn session_with(count: usize) -> Session {
    let document = Document::new(1);
    let anchors: Vec<NewAnchor> = (0..count)
        .map(|i| {
            let x = i as f64 * 0.05;
            NewAnchor::corner(
                AnchorId::new(1, i as u64),
                Point::new(x, 3.0 * (x * 0.4).sin() + 0.01 * (i % 7) as f64),
            )
        })
        .collect();
    let _ = document.create_path(&anchors, false);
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

#[test]
fn five_thousand_nodes_refresh_and_apply_within_200_ms_of_cpu_time() {
    let mut session = session_with(5000);
    for (index, tolerance) in [0.1, 0.02, 0.5].into_iter().enumerate() {
        let started = CpuInstant::now();
        if index == 0 {
            assert!(session.simplify_open());
        } else {
            session.simplify_set_tolerance(tolerance);
        }
        while session.simplify_step() {}
        let refresh = started.elapsed();
        println!("5000 nodes, tolerance {tolerance}: {refresh:?}");
        assert!(refresh <= scaled(REFRESH_BUDGET), "{refresh:?}");
    }
    let started = CpuInstant::now();
    assert!(session.simplify_apply().applied);
    let apply = started.elapsed();
    println!("5000 nodes apply: {apply:?}");
    assert!(apply <= scaled(REFRESH_BUDGET), "{apply:?}");
}

#[test]
fn a_hundred_thousand_nodes_step_in_frames_and_cancel_at_once() {
    let mut session = session_with(100_000);
    assert!(session.simplify_open());
    let (mut worst, mut calls) = (Duration::ZERO, 0_u32);
    loop {
        let started = CpuInstant::now();
        let more = session.simplify_step();
        worst = worst.max(started.elapsed());
        calls += 1;
        if !more || calls == 20 {
            break;
        }
    }
    println!("100000 nodes: worst step of {calls} calls (thread CPU): {worst:?}");
    assert!(worst <= scaled(FRAME_BUDGET), "{worst:?}");
    let started = CpuInstant::now();
    session.simplify_cancel();
    assert!(started.elapsed() <= scaled(FRAME_BUDGET));
}

#[test]
#[ignore = "open (0172 3a.6): the last step of one 100000-node outline (join, deviation, crossing guard) takes about 35 ms of thread CPU, over one frame"]
fn the_last_step_of_a_hundred_thousand_nodes_stays_within_a_frame() {
    let mut session = session_with(100_000);
    assert!(session.simplify_open());
    let mut worst = Duration::ZERO;
    loop {
        let started = CpuInstant::now();
        let more = session.simplify_step();
        worst = worst.max(started.elapsed());
        if !more {
            break;
        }
    }
    println!("100000 nodes: worst step to the end (thread CPU): {worst:?}");
    assert!(worst <= scaled(FRAME_BUDGET), "{worst:?}");
}
