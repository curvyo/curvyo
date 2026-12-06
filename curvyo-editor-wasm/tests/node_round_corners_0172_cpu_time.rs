//! The Round corners budget (`specs/0172-node-edit-overhaul` criterion 90): the preview of 200
//! selected corners is planned in 50 ms or less thread CPU time, never wall time. Debug builds
//! get twelve times the budget:
//!
//! ```text
//! cargo test --release -p curvyo-editor-wasm --test budget node_round_corners_0172_cpu_time::
//! ```

#![allow(clippy::unwrap_used, missing_docs, clippy::cast_precision_loss)]

mod cpu_time;

use std::time::Duration;

use cpu_time::CpuInstant;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{KeyInput, Session, Tool};

const PREVIEW_BUDGET: Duration = Duration::from_millis(50);

fn scaled(budget: Duration) -> Duration {
    if cfg!(debug_assertions) {
        budget * 12
    } else {
        budget
    }
}

/// An open staircase of 202 nodes: 200 right-angle corners, every segment 2 mm.
fn session_with_corners() -> Session {
    let document = Document::new(1);
    let anchors: Vec<NewAnchor> = (0..202_u64)
        .map(|i| {
            let x = i.div_ceil(2) as f64 * 2.0;
            let y = if (i / 2) % 2 == 0 { 0.0 } else { 2.0 };
            NewAnchor::corner(AnchorId::new(1, i), Point::new(x, y))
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
    session.set_tool(Tool::Node);
    session.key_down(KeyInput {
        key: "a",
        ctrl: true,
        ..KeyInput::default()
    });
    session
}

#[test]
fn the_preview_of_200_corners_takes_50_ms_of_cpu_time() {
    let mut session = session_with_corners();
    let started = CpuInstant::now();
    assert!(session.corner_round_open());
    let opened = started.elapsed();
    assert_eq!(session.corner_round_state().rounded, 200);
    println!("200 corners open: {opened:?}");
    assert!(opened <= scaled(PREVIEW_BUDGET), "{opened:?}");
    for mm in [0.3, 5.0, 0.05, 40.0] {
        let started = CpuInstant::now();
        session.corner_round_set_amount(mm);
        let took = started.elapsed();
        println!("200 corners at {mm} mm: {took:?}");
        assert!(took <= scaled(PREVIEW_BUDGET), "{mm} mm: {took:?}");
    }
    session.corner_round_set_chamfer(true);
    let started = CpuInstant::now();
    session.corner_round_set_amount(0.7);
    assert!(started.elapsed() <= scaled(PREVIEW_BUDGET));
}
