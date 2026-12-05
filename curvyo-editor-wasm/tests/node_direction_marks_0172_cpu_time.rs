//! The pan-frame budget of the path direction view on a path of 5000 nodes
//! (`specs/0172-node-edit-overhaul` criterion 24): thread CPU time per frame, never wall time,
//! 20 ms (50 frames per second). Debug builds get twelve times the budget:
//!
//! ```text
//! cargo test --release -p curvyo-editor-wasm --test budget node_direction_marks_0172_cpu_time::
//! ```

#![allow(clippy::unwrap_used, missing_docs, clippy::cast_precision_loss)]

mod cpu_time;

use std::time::Duration;

use cpu_time::CpuInstant;
use curvyo_document_core::{AnchorId, AnchorKind, Document, NewAnchor, Point, Vec2, pack};
use curvyo_editor_wasm::{Session, Tool};

const NODES: usize = 5000;
const FRAME_BUDGET: Duration = Duration::from_millis(20);

fn long_path() -> Document {
    let document = Document::new(1);
    let anchors: Vec<NewAnchor> = (0..NODES)
        .map(|i| NewAnchor {
            id: AnchorId::new(1, i as u64),
            point: Point::new(i as f64 * 2.0, if i % 2 == 0 { 0.0 } else { 3.0 }),
            handle_in: Vec2::new(-0.5, 0.0),
            handle_out: Vec2::new(0.5, 0.0),
            kind: AnchorKind::Corner,
        })
        .collect();
    let _ = document.create_path(&anchors, false);
    document
}

#[test]
fn a_pan_frame_with_direction_marks_stays_within_the_budget_on_five_thousand_nodes() {
    let document = long_path();
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Node);
    session.set_show_direction(true);
    session.begin_pan(600.0, 400.0);
    let mut worst = Duration::ZERO;
    for step in 0..60 {
        session.pan_to(600.0 - f64::from(step) * 3.0, 400.0);
        let started = CpuInstant::now();
        let list = session.draw_list();
        if step > 0 {
            worst = worst.max(started.elapsed());
        }
        assert!(list.triangle_count() > 0);
    }
    let budget = if cfg!(debug_assertions) {
        FRAME_BUDGET * 12
    } else {
        FRAME_BUDGET
    };
    println!("direction view pan frame, worst of 60 (thread CPU): {worst:?} (budget {budget:?})");
    assert!(worst <= budget, "{worst:?}");
}
