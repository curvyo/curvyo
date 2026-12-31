//! Budgets of `specs/bn46-cnc-flat-and-round-operations` criteria 15, 32 and 41 (`adrs.md` FR9),
//! in thread CPU time, asserted in release builds and printed in debug: the Face of a 300 x 300 mm
//! work area with a 6 mm tool at 50 % within 25 ms, a Face of 100 compound shapes of 20 nodes
//! within 150 ms, 1,000 Chamfer items of 20 nodes, 1,000 Dogbone slots and 1,000 Bore circles
//! of 10 mm within 150 ms each.
#![allow(clippy::unwrap_used, missing_docs, clippy::cast_precision_loss)]

mod cpu_time;

use std::time::Duration;

use curvyo_cnc_core::{
    CncJob, ItemOutline, JobOperation, OpKind, OperationSettings, Tool, ToolDiameter, ToolKind,
    build_job,
};
use curvyo_document_core::{Length, Point, Vec2};

const TIMED: bool = !cfg!(debug_assertions);
const K: f64 = 0.552_284_749_830_793_4;

fn check(name: &str, took: Duration, budget: Duration) {
    eprintln!("{name}: {took:?} (thread CPU, budget {budget:?})");
    if TIMED {
        assert!(took <= budget, "{name}: {took:?} > {budget:?}");
    }
}

fn polygon(points: &[(f64, f64)]) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

/// A regular polygon of `n` sides about (`cx`, `cy`).
fn ngon(cx: f64, cy: f64, r: f64, n: u32) -> ItemOutline {
    let pts: Vec<(f64, f64)> = (0..n)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / f64::from(n);
            (cx + r * libm::cos(a), cy + r * libm::sin(a))
        })
        .collect();
    polygon(&pts)
}

fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let k = K * r;
    let at = |x: f64, y: f64, h: Vec2| (Point::new(x, y), Vec2::new(-h.x, -h.y), h);
    ItemOutline {
        anchors: vec![
            at(cx + r, cy, Vec2::new(0.0, k)),
            at(cx, cy + r, Vec2::new(-k, 0.0)),
            at(cx - r, cy, Vec2::new(0.0, -k)),
            at(cx, cy - r, Vec2::new(k, 0.0)),
        ],
        closed: true,
    }
}

fn run(kind: OpKind, tool: Tool, items: Vec<Vec<ItemOutline>>) -> (CncJob, Duration) {
    let op = JobOperation {
        settings: OperationSettings::new(kind, &tool, 60.0),
        tool,
        items,
        own_tabs: Vec::new(),
    };
    cpu_time::cpu_time_of(|| {
        build_job(
            std::slice::from_ref(&op),
            Length::from_mm(400.0),
            Length::from_mm(5.0),
        )
    })
}

fn mill(d: f64) -> Tool {
    let mut tool = Tool::new_of(ToolKind::Flat, "m");
    tool.diameter = ToolDiameter::new(d).unwrap();
    tool
}

#[test]
fn c15_a_face_of_a_300_mm_work_area_within_25_ms() {
    let page = polygon(&[(0.0, 0.0), (300.0, 0.0), (300.0, 300.0), (0.0, 300.0)]);
    let (job, took) = run(OpKind::Face, mill(6.0), vec![vec![page]]);
    assert!(!job.is_empty());
    check("c15 Face 300 x 300 mm", took, Duration::from_millis(25));
}

#[test]
fn c15_a_face_of_100_compound_shapes_of_20_nodes_within_150_ms() {
    let items: Vec<Vec<ItemOutline>> = (0..100)
        .map(|i| {
            let (x, y) = (
                f64::from(i % 10) * 30.0 + 15.0,
                f64::from(i / 10) * 30.0 + 15.0,
            );
            vec![ngon(x, y, 12.0, 20), ngon(x, y, 4.0, 20)]
        })
        .collect();
    let (job, took) = run(OpKind::Face, mill(6.0), items);
    assert!(!job.is_empty());
    check(
        "c15 Face of 100 compound shapes",
        took,
        Duration::from_millis(150),
    );
}

#[test]
fn c32_1000_chamfer_items_of_20_nodes_within_150_ms() {
    let items: Vec<Vec<ItemOutline>> = (0..1000)
        .map(|i| {
            let (x, y) = (
                f64::from(i % 40) * 20.0 + 10.0,
                f64::from(i / 40) * 20.0 + 10.0,
            );
            vec![ngon(x, y, 8.0, 20)]
        })
        .collect();
    let mut bit = Tool::new_of(ToolKind::VBit, "v");
    bit.diameter = ToolDiameter::new(12.7).unwrap();
    let (job, took) = run(OpKind::Chamfer, bit, items);
    assert!(!job.is_empty());
    check("c32 1,000 Chamfer items", took, Duration::from_millis(150));
}

#[test]
fn c41_1000_dogbone_slots_and_1000_bore_circles_within_150_ms_each() {
    let slots: Vec<Vec<ItemOutline>> = (0..1000)
        .map(|i| {
            let (x, y) = (f64::from(i % 40) * 20.0, f64::from(i / 40) * 12.0);
            vec![polygon(&[
                (x, y),
                (x + 15.0, y),
                (x + 15.0, y + 6.0),
                (x, y + 6.0),
            ])]
        })
        .collect();
    let (job, took) = run(OpKind::Dogbone, mill(3.175), slots);
    assert!(!job.is_empty());
    check("c41 1,000 Dogbone slots", took, Duration::from_millis(150));
    let holes: Vec<Vec<ItemOutline>> = (0..1000)
        .map(|i| {
            vec![circle(
                f64::from(i % 40) * 12.0 + 6.0,
                f64::from(i / 40) * 12.0 + 6.0,
                5.0,
            )]
        })
        .collect();
    let (job, took) = run(OpKind::Bore, mill(3.175), holes);
    assert!(!job.is_empty());
    check("c41 1,000 Bore circles", took, Duration::from_millis(150));
}
