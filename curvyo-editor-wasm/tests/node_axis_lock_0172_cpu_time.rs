//! The frame budget of an axis-locked node drag on a path of 5000 nodes with one node selected
//! (`specs/0172-node-edit-overhaul` criterion 9): thread CPU time per frame, never wall time,
//! 20 ms (50 frames per second). Debug builds get twelve times the budget:
//!
//! ```text
//! cargo test --release -p curvyo-editor-wasm --test budget node_axis_lock_0172_cpu_time::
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
fn a_locked_node_drag_frame_stays_within_the_budget_on_five_thousand_nodes() {
    let document = long_path();
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Node);
    // Node 2000 at (4000, 0): select it, then press it again and drag with Shift held.
    let at = Point::new(4000.0, 0.0);
    session.pointer_hover(at, false, false);
    session.pointer_down(at, false);
    session.pointer_up(at, false, false);
    session.pointer_down(at, false);

    let mut worst = Duration::ZERO;
    for step in 1..=60 {
        let to = Point::new(at.x + f64::from(step), at.y + f64::from(step % 7));
        session.pointer_hover(to, true, false);
        let started = CpuInstant::now();
        let list = session.draw_list();
        let _ = session.live_readout();
        // The first frame of a drag reads the document once; the budget is for every frame after.
        if step > 1 {
            worst = worst.max(started.elapsed());
        }
        assert!(list.triangle_count() > 0);
    }
    session.pointer_up(Point::new(at.x + 60.0, at.y), true, false);
    let budget = if cfg!(debug_assertions) {
        FRAME_BUDGET * 12
    } else {
        FRAME_BUDGET
    };
    println!("locked drag frame, worst of 60 (thread CPU): {worst:?} (budget {budget:?})");
    assert!(worst <= budget, "{worst:?}");
}
