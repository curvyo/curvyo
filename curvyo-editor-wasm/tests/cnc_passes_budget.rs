//! Budgets of `specs/0161-cnc-output` criterion 157 (`adrs.md` CN59), in thread CPU time: the
//! Edge radius pass of a 100 x 100 mm pocket's wall with a 6 mm ball (R 3 mm) at its tool's
//! step-down, and the full build of a three-pass pocket (Rough Adaptive at 15 % with a 6 mm flat
//! mill, Floor in Rings, Edge radius with the ball), each from its loops to its moves. Asserted
//! in release builds (`--release`), printed in debug.
#![allow(clippy::unwrap_used, missing_docs)]

mod cpu_time;

use std::time::Duration;

use curvyo_cnc_core::{
    Depth, ItemOutline, JobOperation, OpKind, OperationSettings, Tool, ToolDiameter, ToolKind,
    build_job, pass_operations, pass_units,
};
use curvyo_document_core::{Length, Point, Vec2};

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

fn tool(kind: ToolKind, id: &str) -> Tool {
    let mut t = Tool::new_of(kind, id);
    t.diameter = ToolDiameter::new(6.0).unwrap();
    t
}

/// The job operations of a 100 x 100 mm Pocket 10 mm deep with `edits` (pass, field, text;
/// `usize::MAX` adds a pass).
fn operations(edits: &[(usize, &str, &str)]) -> Vec<JobOperation> {
    let tools = vec![tool(ToolKind::Flat, "flat"), tool(ToolKind::Ball, "ball")];
    let mut s = OperationSettings::new(OpKind::Pocket, &tools[0], 60.0);
    s.depth = Depth::new(10.0).unwrap();
    for &(pass, field, text) in edits {
        s = if pass == usize::MAX {
            s.add_pass()
        } else {
            s.edit_pass(pass, field, text, &tools, 60.0).unwrap()
        };
    }
    let passes: Vec<(OperationSettings, Tool)> = (0..=s.passes.len())
        .map(|k| {
            let p = s.pass_settings(k).unwrap();
            let t = tools.iter().find(|t| t.id == p.tool).unwrap().clone();
            (p, t)
        })
        .collect();
    let units = pass_units(&passes, s.depth);
    let whole = JobOperation {
        settings: s,
        tool: tools[0].clone(),
        items: vec![square()],
        own_tabs: Vec::new(),
    };
    pass_operations(&whole, &units, false)
        .into_iter()
        .map(|p| p.operation)
        .collect()
}

fn build(ops: &[JobOperation]) -> usize {
    build_job(ops, Length::from_mm(200.0), Length::from_mm(5.0))
        .moves
        .len()
}

#[test]
fn c157_the_edge_radius_path_of_a_100_mm_pocket_within_300_ms() {
    let ops = operations(&[(0, "kind", "edge"), (0, "tool", "ball")]);
    assert_eq!(ops.len(), 1);
    let (moves, took) = cpu_time::cpu_time_of(|| build(&ops));
    assert!(moves > 0);
    check(
        "c157 Edge radius R 3 mm, 100 x 100 mm",
        took,
        Duration::from_millis(300),
    );
}

#[test]
fn c157_a_three_pass_pocket_builds_within_1_5_s() {
    let ops = operations(&[
        (0, "clearing", "adaptive"),
        (0, "leave_mm", "0.3"),
        (usize::MAX, "", ""),
        (1, "clearing", "rings"),
        (1, "leave_mm", "0"),
        (usize::MAX, "", ""),
        (2, "kind", "edge"),
    ]);
    let (moves, took) = cpu_time::cpu_time_of(|| build(&ops));
    eprintln!("c157 three passes: {} units, {moves} moves", ops.len());
    check(
        "c157 three-pass pocket 100 x 100 mm",
        took,
        Duration::from_millis(1_500),
    );
}
