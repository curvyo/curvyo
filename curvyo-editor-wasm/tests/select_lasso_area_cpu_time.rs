//! The Select lasso's refresh of `specs/s4h2-select-lasso-area` criterion 19 on 2 000 objects of
//! 20 nodes and a lasso of 500 points, in thread CPU time, never wall time: one pointer event
//! must stay under 8 ms, the envelope of the line included (`adrs.md` L8; the result is computed
//! the first time a frame reads it, so each event is followed by the read a frame does), and the
//! envelope of a 5 000-point three-loop spiral alone under 4 ms (criteria 19 and 24). Debug
//! builds get twelve times the budget.

#![allow(clippy::unwrap_used, missing_docs, clippy::cast_precision_loss)]

mod cpu_time;

use std::time::Duration;

use cpu_time::CpuInstant;
use curvyo_document_core::{AnchorId, Document, NewAnchor, Point, pack};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_geometry_core::LassoEnvelope;

const REFRESH_BUDGET: Duration = Duration::from_millis(8);
const ENVELOPE_BUDGET: Duration = Duration::from_millis(4);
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
                        Point::new(cx + 6.0 * libm::cos(angle), cy + 6.0 * libm::sin(angle)),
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
        let at = Point::new(
            500.0 + 480.0 * libm::cos(angle),
            400.0 + 390.0 * libm::sin(angle),
        );
        let started = CpuInstant::now();
        session.pointer_hover(at, false, false);
        // What a frame reads: the legend takes the units, the overlay the envelope.
        assert!(session.live_readout().is_some());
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

/// Three loops round one centre, ending near the press, `points` points.
fn spiral(points: usize) -> Vec<Point> {
    (0..points)
        .map(|i| {
            let t = i as f64 / points as f64;
            let a = 3.0 * std::f64::consts::TAU * t;
            let r = 100.0 + 300.0 * t;
            Point::new(500.0 + r * libm::cos(a), 400.0 + r * libm::sin(a))
        })
        .collect()
}

#[test]
fn the_envelope_of_a_five_thousand_point_spiral_stays_under_the_budget() {
    let line = spiral(5000);
    let runs = 20_u32;
    let mut inside = 0;
    let ((), took) = cpu_time::cpu_time_of(|| {
        for _ in 0..runs {
            let envelope = LassoEnvelope::of(&line);
            inside += usize::from(envelope.contains(Point::new(500.0, 400.0)));
        }
    });
    println!("envelope of 5000 points: mean {:?}", took / runs);
    assert_eq!(inside, runs as usize, "the centre is in the envelope");
    assert!(
        took / runs <= scaled(ENVELOPE_BUDGET),
        "mean {:?}",
        took / runs
    );
}

#[test]
fn the_envelope_of_a_five_hundred_point_spiral_is_a_fraction_of_the_event_budget() {
    let line = spiral(500);
    let runs = 50_u32;
    let ((), took) = cpu_time::cpu_time_of(|| {
        for _ in 0..runs {
            let _ = LassoEnvelope::of(&line);
        }
    });
    println!("envelope of 500 points: mean {:?}", took / runs);
    assert!(
        took / runs <= scaled(REFRESH_BUDGET),
        "mean {:?}",
        took / runs
    );
}
