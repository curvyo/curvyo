//! The Smart simplify budgets (`specs/0172-node-edit-overhaul` criteria 64, 75): thread CPU time,
//! never wall time. The order of a path of 5000 nodes is built in 500 ms or less, a slider move
//! replays in 50 ms or less, 200 paths of 100 nodes open in 2 s or less and a single step call
//! stays within a frame. Debug builds get twelve times the budget:
//!
//! ```text
//! cargo test --release -p curvyo-editor-wasm --test budget node_smart_simplify_0172_cpu_time::
//! ```

#![allow(clippy::unwrap_used, missing_docs, clippy::cast_precision_loss)]

mod cpu_time;

use std::time::Duration;

use cpu_time::CpuInstant;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

const ORDER_BUDGET: Duration = Duration::from_millis(500);
const MOVE_BUDGET: Duration = Duration::from_millis(50);
const OPEN_BUDGET: Duration = Duration::from_millis(2000);
const FRAME_BUDGET: Duration = Duration::from_millis(20);

fn scaled(budget: Duration) -> Duration {
    if cfg!(debug_assertions) {
        budget * 12
    } else {
        budget
    }
}

/// `paths` wavy lines of `count` nodes 0.05 mm apart.
fn session_with(paths: usize, count: usize) -> Session {
    let document = Document::new(1);
    for p in 0..paths {
        let anchors: Vec<NewAnchor> = (0..count)
            .map(|i| {
                let x = i as f64 * 0.05;
                NewAnchor::corner(
                    AnchorId::new(1, (p * count + i) as u64),
                    Point::new(
                        x,
                        p as f64 * 8.0 + 3.0 * libm::sin(x * 0.4) + 0.01 * (i % 7) as f64,
                    ),
                )
            })
            .collect();
        let _ = document.create_path(&anchors, false);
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

/// Steps to the end; the total and the worst single call, in thread CPU time.
fn run(session: &mut Session) -> (Duration, Duration) {
    let (mut total, mut worst) = (Duration::ZERO, Duration::ZERO);
    loop {
        let started = CpuInstant::now();
        let more = session.smart_step();
        let took = started.elapsed();
        total += took;
        worst = worst.max(took);
        if !more {
            return (total, worst);
        }
    }
}

#[test]
fn five_thousand_nodes_build_in_500_ms_and_replay_in_50_ms() {
    let mut session = session_with(1, 5000);
    assert!(session.smart_open());
    let (total, worst) = run(&mut session);
    println!("5000 nodes order: {total:?}, worst call {worst:?}");
    assert!(total <= scaled(ORDER_BUDGET), "{total:?}");
    assert!(worst <= scaled(FRAME_BUDGET), "{worst:?}");
    for percent in [10.0, 90.0, 40.0, 100.0, 0.0, 70.0] {
        let started = CpuInstant::now();
        session.smart_set_amount(percent);
        let took = started.elapsed();
        println!("5000 nodes, {percent} %: {took:?}");
        assert!(took <= scaled(MOVE_BUDGET), "{percent} %: {took:?}");
    }
    let started = CpuInstant::now();
    assert!(session.smart_apply().applied);
    let apply = started.elapsed();
    println!("5000 nodes apply: {apply:?}");
    assert!(apply <= scaled(MOVE_BUDGET * 4), "{apply:?}");
}

#[test]
fn two_hundred_paths_of_a_hundred_nodes_open_in_2_s_and_cancel_at_once() {
    let mut session = session_with(200, 100);
    assert!(session.smart_open());
    let (total, worst) = run(&mut session);
    println!("200 x 100 nodes: {total:?}, worst call {worst:?}");
    assert!(total <= scaled(OPEN_BUDGET), "{total:?}");
    assert!(worst <= scaled(FRAME_BUDGET), "{worst:?}");
    let started = CpuInstant::now();
    session.smart_cancel();
    assert!(started.elapsed() <= scaled(FRAME_BUDGET));
    // cancel in the middle of the build
    assert!(session.smart_open());
    for _ in 0..3 {
        session.smart_step();
    }
    let started = CpuInstant::now();
    session.smart_cancel();
    assert!(started.elapsed() <= scaled(FRAME_BUDGET));
}

#[test]
fn a_hundred_thousand_nodes_step_within_a_frame() {
    let mut session = session_with(1, 100_000);
    assert!(session.smart_open());
    let (mut worst, mut calls) = (Duration::ZERO, 0_u32);
    loop {
        let started = CpuInstant::now();
        let more = session.smart_step();
        worst = worst.max(started.elapsed());
        calls += 1;
        if !more {
            break;
        }
    }
    println!("100000 nodes: worst of {calls} calls (thread CPU): {worst:?}");
    assert!(worst <= scaled(FRAME_BUDGET), "{worst:?}");
    let started = CpuInstant::now();
    session.smart_cancel();
    assert!(started.elapsed() <= scaled(FRAME_BUDGET));
}
