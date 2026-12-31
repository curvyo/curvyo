//! `specs/bkdk-canonical-machine-interface` S1-C1 (second half) and S1-C14: the generator stands
//! at its safe height before every drill cycle, because a canned cycle's `G98` returns to the Z
//! the program had before it. A Drill written without canned cycles (plain rapids and plunges)
//! relies on the same height.
#![allow(clippy::unwrap_used)]

use curvyo_cnc_core::{
    Depth, ItemOutline, JobOperation, MoveKind, OpKind, OperationSettings, Peck, Tool, ToolKind,
    build_job,
};
use curvyo_document_core::{Length, Point, Vec2};

const SAFE_MM: f64 = 5.0;

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    ItemOutline {
        anchors: [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn drill_op(tool: &Tool, depth: f64, peck: f64, holes: &[(f64, f64)]) -> JobOperation {
    let mut settings = OperationSettings::new(OpKind::Drill, tool, 60.0);
    settings.depth = Depth::new(depth).unwrap();
    settings.peck = Peck::new(peck).unwrap();
    JobOperation {
        settings,
        tool: tool.clone(),
        items: holes
            .iter()
            .map(|&(x, y)| vec![rect(x, y, 2.0, 2.0)])
            .collect(),
        own_tabs: Vec::new(),
    }
}

fn profile_op(tool: &Tool) -> JobOperation {
    let mut settings = OperationSettings::new(OpKind::Profile, tool, 60.0);
    settings.depth = Depth::new(2.0).unwrap();
    JobOperation {
        settings,
        tool: tool.clone(),
        items: vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
        own_tabs: Vec::new(),
    }
}

/// Asserts that the head arrives over every hole of every Drill of `ops` at the safe height: the
/// rapid that first reaches the hole's X and Y is at Z `SAFE_MM`, whatever clearance height the
/// plunges start from after that.
fn assert_safe_before_every_hole(ops: &[JobOperation], name: &str) {
    let job = build_job(ops, Length::from_mm(150.0), Length::from_mm(SAFE_MM));
    let moves = &job.moves;
    let same_xy = |a: usize, b: usize| {
        let (p, q) = (moves[a].to, moves[b].to);
        libm::hypot(p.x() - q.x(), p.y() - q.y()) < 1e-6
    };
    let mut holes = 0;
    for k in 1..moves.len() {
        let drills = job
            .drills
            .get(moves[k].operation)
            .copied()
            .flatten()
            .is_some();
        if !drills || moves[k].kind != MoveKind::Rapid || same_xy(k - 1, k) {
            continue;
        }
        // The moves over this point: from the arrival up to the next XY change.
        let over = (k..moves.len()).take_while(|&i| same_xy(k, i));
        if !over.into_iter().any(|i| moves[i].kind == MoveKind::Plunge) {
            continue;
        }
        holes += 1;
        assert!(
            (moves[k].to.z() - SAFE_MM).abs() < 1e-9,
            "{name}: hole {holes} (move {k}) is reached at Z {} and not at the safe height",
            moves[k].to.z()
        );
    }
    assert!(holes > 0, "{name}: no hole found");
}

#[test]
fn s1_c1_s1_c14_the_generator_stands_at_its_safe_height_before_every_drill_cycle() {
    let tool = Tool::new_of(ToolKind::Drill, "5a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b");
    let holes = [(100.0, 30.0), (120.0, 30.0), (140.0, 45.0)];
    assert_safe_before_every_hole(
        &[drill_op(&tool, 3.0, 0.0, &holes)],
        "a single plunge, first",
    );
    assert_safe_before_every_hole(&[drill_op(&tool, 6.0, 2.0, &holes)], "pecked holes, first");
    assert_safe_before_every_hole(
        &[profile_op(&tool), drill_op(&tool, 6.0, 2.0, &holes)],
        "pecked holes after a profile",
    );
    assert_safe_before_every_hole(
        &[
            drill_op(&tool, 3.0, 0.0, &holes[..1]),
            profile_op(&tool),
            drill_op(&tool, 3.0, 0.0, &holes[1..]),
        ],
        "two drills around a profile",
    );
}
