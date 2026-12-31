//! The Node tool's lasso refresh of `specs/0175-editing-basics` on 5 000 nodes, in thread CPU
//! time, never wall time: every pointer event of an armed lasso counts the enclosed anchors of
//! the whole editing set, which must stay under 20 ms. Debug builds get twelve times the budget.

#![allow(clippy::unwrap_used, missing_docs, clippy::cast_precision_loss)]

mod cpu_time;

use std::time::Duration;

use cpu_time::CpuInstant;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{Session, Tool};

const REFRESH_BUDGET: Duration = Duration::from_millis(20);

fn scaled(budget: Duration) -> Duration {
    if cfg!(debug_assertions) {
        budget * 12
    } else {
        budget
    }
}

/// 50 open paths of 100 nodes, each path a row 5 mm apart in x and 10 mm below the last.
fn session_with_5000_nodes() -> Session {
    let document = Document::new(1);
    let mut next = 1_u64;
    for row in 0..50 {
        let anchors: Vec<NewAnchor> = (0..100)
            .map(|i| {
                next += 1;
                NewAnchor::corner(
                    AnchorId::new(1, next),
                    Point::new(f64::from(i) * 5.0, f64::from(row) * 10.0),
                )
            })
            .collect();
        let _ = document.create_path(&anchors, false);
    }
    let mut session = Session::open(2, &pack(&document, "0.1.0").unwrap()).unwrap();
    session.resize_viewport(1200.0, 800.0);
    session.set_tool(Tool::Node);
    session
}

#[test]
fn a_lasso_refresh_over_five_thousand_nodes_stays_under_the_budget() {
    let mut session = session_with_5000_nodes();
    session.modifiers_changed(false, false, true);
    session.pointer_hover(Point::new(-5.0, -5.0), false, false);
    session.pointer_down(Point::new(-5.0, -5.0), false);
    // A wide loop that keeps growing: 200 pointer events around most of the nodes.
    let mut worst = Duration::ZERO;
    let mut total = Duration::ZERO;
    for step in 0..200 {
        let angle = f64::from(step) / 200.0 * std::f64::consts::TAU;
        let at = Point::new(
            250.0 + 260.0 * libm::cos(angle),
            245.0 + 250.0 * libm::sin(angle),
        );
        let started = CpuInstant::now();
        session.pointer_hover(at, false, false);
        let took = started.elapsed();
        total += took;
        worst = worst.max(took);
    }
    println!(
        "lasso refresh over 5000 nodes: mean {:?}, worst {worst:?}",
        total / 200
    );
    assert!(
        total / 200 <= scaled(REFRESH_BUDGET),
        "mean {:?}, worst {worst:?}",
        total / 200
    );
    session.pointer_up(Point::new(250.0, 245.0), false, false);
}
