//! Budgets of `specs/0161-cnc-output` criterion 146 (`adrs.md` CN59), in thread CPU time: the
//! Adaptive path of a 100 x 100 mm pocket with a 6 mm tool at 15 % engagement, the Plunge holes
//! with their finish of the same pocket, and a rebuild at a changed Spacing. Asserted in release
//! builds (`--release`), printed in debug. A curved Adaptive (a 100 mm circle with a 30 mm
//! island) is printed only, with each Adaptive's steps, restarts and trials.
#![allow(clippy::unwrap_used, missing_docs)]

mod cpu_time;

use std::time::Duration;

use curvyo_cnc_core::{ClearPlan, Clearing, ItemLoops, ItemOutline, Pattern, pocket_item};
use curvyo_document_core::{Point, Vec2};

const TIMED: bool = !cfg!(debug_assertions);

fn check(name: &str, took: Duration, budget: Duration) {
    eprintln!("{name}: {took:?} (thread CPU, budget {budget:?})");
    if TIMED {
        assert!(took <= budget, "{name}: {took:?} > {budget:?}");
    }
}

fn square() -> Vec<ItemOutline> {
    let p = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
    vec![ItemOutline {
        anchors: p
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }]
}

/// A circle of radius `r` about (`cx`, `cy`) from four cubic arcs, counter-clockwise.
fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
    // The handle length of a quarter arc, as a share of the radius.
    const K: f64 = 0.552_284_749_8;
    let quarter = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
    ItemOutline {
        anchors: quarter
            .iter()
            .map(|&(ux, uy)| {
                let handle = Vec2::new(-uy * K * r, ux * K * r);
                (
                    Point::new(cx + ux * r, cy + uy * r),
                    Vec2::new(-handle.x, -handle.y),
                    handle,
                )
            })
            .collect(),
        closed: true,
    }
}

fn walk_line(loops: &ItemLoops) -> String {
    let ItemLoops::Cleared(cleared) = loops else {
        panic!("not cleared: {loops:?}");
    };
    let w = cleared.walk;
    format!(
        "{} steps, {} restarts, {} trials",
        w.steps, w.restarts, w.trials
    )
}

fn plan(clearing: Clearing, spacing_pct: f64) -> ClearPlan {
    ClearPlan {
        clearing,
        radius: 3.0,
        step: 2.4,
        offset: 0.0,
        leave: 0.0,
        engagement: 0.15,
        spacing: 6.0 * spacing_pct / 100.0,
        pattern: Pattern::Grid,
        finish: true,
        climb: false,
    }
}

#[test]
fn c146_adaptive_of_a_100_mm_pocket_within_800_ms() {
    let (loops, took) =
        cpu_time::cpu_time_of(|| pocket_item(&square(), &plan(Clearing::Adaptive, 90.0)));
    eprintln!("c146 Adaptive 100 x 100 mm: {}", walk_line(&loops));
    check(
        "c146 Adaptive 100 x 100 mm",
        took,
        Duration::from_millis(800),
    );
}

#[test]
fn c146_adaptive_of_a_100_mm_circle_with_an_island_is_printed() {
    let outlines = [circle(50.0, 50.0, 50.0), circle(50.0, 50.0, 15.0)];
    let (loops, took) =
        cpu_time::cpu_time_of(|| pocket_item(&outlines, &plan(Clearing::Adaptive, 90.0)));
    eprintln!(
        "c146 Adaptive 100 mm circle with a 30 mm island: {took:?} (thread CPU, printed only), {}",
        walk_line(&loops)
    );
}

#[test]
fn c146_plunge_with_its_finish_within_400_ms_and_a_new_spacing_within_200_ms() {
    let (loops, took) =
        cpu_time::cpu_time_of(|| pocket_item(&square(), &plan(Clearing::Plunge, 90.0)));
    assert!(matches!(loops, ItemLoops::Cleared(_)));
    check(
        "c146 Plunge and finish 100 x 100 mm",
        took,
        Duration::from_millis(400),
    );
    let (_, took) = cpu_time::cpu_time_of(|| pocket_item(&square(), &plan(Clearing::Plunge, 80.0)));
    check(
        "c146 Plunge at a new Spacing",
        took,
        Duration::from_millis(200),
    );
}
