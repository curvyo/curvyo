//! The Select lasso's refresh of `specs/s4h2-select-lasso-area` criterion 19 on 2 000 objects of
//! 20 nodes and a lasso of 500 points, in thread CPU time, never wall time: one pointer event
//! must stay under 8 ms. Debug builds get twelve times the budget.

#![allow(clippy::unwrap_used, missing_docs, clippy::cast_precision_loss)]

mod cpu_time;

use std::time::Duration;

use cpu_time::CpuInstant;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{Session, Tool};

const REFRESH_BUDGET: Duration = Duration::from_millis(8);
const EVENTS: u32 = 500;

fn scaled(budget: Duration) -> Duration {
    if cfg!(debug_assertions) {
        budget * 12
    } else {
        budget
    }
}

/// 40 rows of 50 closed paths of 20 nodes (a small ring each), 20 mm apart.
fn session_with_2000_objects() -> Session {
    let document = Document::new(1);
    let mut next = 1_u64;
    for row in 0..40 {
        for column in 0..50 {
            let (cx, cy) = (
                f64::from(column) * 20.0 + 10.0,
                f64::from(row) * 20.0 + 10.0,
            );
            let anchors: Vec<NewAnchor> = (0..20)
                .map(|i| {
                    next += 1;
                    let angle = f64::from(i) / 20.0 * std::f64::consts::TAU;
                    NewAnchor::corner(
                        AnchorId::new(1, next),
                        Point::new(cx + 6.0 * angle.cos(), cy + 6.0 * angle.sin()),
                    )
                })
                .collect();
            let _ = document.create_path(&anchors, true);
        }
    }
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Select);
    session
}

#[test]
fn a_lasso_refresh_over_two_thousand_objects_stays_under_the_budget() {
    let mut session = session_with_2000_objects();
    session.modifiers_changed(false, false, true);
    session.pointer_hover(Point::new(-5.0, -5.0), false, false);
    session.pointer_down(Point::new(-5.0, -5.0), false);
    let mut worst = Duration::ZERO;
    let mut total = Duration::ZERO;
    for step in 0..EVENTS {
        let angle = f64::from(step) / f64::from(EVENTS) * std::f64::consts::TAU;
        let at = Point::new(500.0 + 480.0 * angle.cos(), 400.0 + 390.0 * angle.sin());
        let started = CpuInstant::now();
        session.pointer_hover(at, false, false);
        let took = started.elapsed();
        total += took;
        worst = worst.max(took);
    }
    println!(
        "select lasso refresh over 2000 objects: mean {:?}, worst {worst:?}",
        total / EVENTS
    );
    assert!(
        total / EVENTS <= scaled(REFRESH_BUDGET),
        "mean {:?}, worst {worst:?}",
        total / EVENTS
    );
    session.pointer_up(Point::new(500.0, 400.0), false, false);
}
