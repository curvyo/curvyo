//! Tester budget tests for `specs/bn46-cnc-flat-and-round-operations` criteria 15, 32 and 41:
//! the CNC job builder of the Face, Bore, Chamfer and Dogbone slot kinds within their CPU-time
//! budgets (thread CPU time through `cpu_time_of`, never wall time). The page sizes follow the
//! criteria; the 300 x 300 mm work area of criterion 15 is measured as a 300 x 300 mm rectangle
//! Face (the same area, drawn as shapes; the work-area item is a separate path).
#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

mod cpu_time;

use std::f64::consts::TAU;

use cpu_time::cpu_time_of;
use curvyo_cnc_core::{
    AngleDeg, CncJob, Depth, ItemOutline, JobOperation, OpKind, OperationSettings, Side, StepDown,
    Style, TipMm, Tool, ToolDiameter, ToolKind, build_job,
};
use curvyo_document_core::{Length, Point, Vec2};

/// The page height used by the job (work Y is `H - page Y`).
const H: f64 = 400.0;

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    ItemOutline {
        anchors: corners
            .iter()
            .map(|&(px, py)| (Point::new(px, py), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

/// A closed regular polygon of `n` straight sides, radius `r`, centred on `(cx, cy)`.
fn polygon(cx: f64, cy: f64, r: f64, n: usize) -> ItemOutline {
    ItemOutline {
        anchors: (0..n)
            .map(|k| {
                let a = TAU * k as f64 / n as f64;
                (
                    Point::new(cx + r * libm::cos(a), cy + r * libm::sin(a)),
                    Vec2::ZERO,
                    Vec2::ZERO,
                )
            })
            .collect(),
        closed: true,
    }
}

/// A closed four-cubic circle in page mm.
fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let k = 0.552_284_749_830_793_4;
    let at = |x: f64, y: f64, h: Vec2| (Point::new(x, y), Vec2::new(-h.x, -h.y), h);
    ItemOutline {
        anchors: vec![
            at(cx + r, cy, Vec2::new(0.0, k * r)),
            at(cx, cy + r, Vec2::new(-k * r, 0.0)),
            at(cx - r, cy, Vec2::new(0.0, -k * r)),
            at(cx, cy - r, Vec2::new(k * r, 0.0)),
        ],
        closed: true,
    }
}

fn mill(diameter: f64, step_down: f64) -> Tool {
    let mut tool = Tool::default_with_id("mill");
    tool.diameter = ToolDiameter::new(diameter).unwrap();
    tool.step_down = StepDown::new(step_down).unwrap();
    tool
}

fn vbit(angle: f64, tip: f64) -> Tool {
    let mut tool = Tool::new_of(ToolKind::VBit, "vbit");
    tool.angle = AngleDeg::new(angle).unwrap();
    tool.tip = TipMm::new(tip).unwrap();
    tool.diameter = ToolDiameter::new(12.7).unwrap();
    tool
}

/// One operation of `kind` on `tool` over `items`, with `edit` applied to its settings.
fn op(
    kind: OpKind,
    tool: Tool,
    items: Vec<Vec<ItemOutline>>,
    edit: impl Fn(&mut OperationSettings),
) -> JobOperation {
    let mut settings = OperationSettings::new(kind, &tool, 60.0);
    edit(&mut settings);
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

fn build(op: &JobOperation) -> CncJob {
    build_job(
        std::slice::from_ref(op),
        Length::from_mm(H),
        Length::from_mm(5.0),
    )
}

/// Criterion 41: 1,000 Dogbone slot rectangles (a finger-joint sheet) build within 150 ms, and
/// 1,000 Bore circles of 10 mm with a 3.175 mm tool within 150 ms.
#[test]
fn c41_a_thousand_dogbone_slots_and_a_thousand_bores_build_within_150_ms() {
    let slots: Vec<Vec<ItemOutline>> = (0..1000)
        .map(|i| {
            let (col, row) = (f64::from(i % 40), f64::from(i / 40));
            vec![rect(col * 12.0, row * 9.0, 10.0, 6.0)]
        })
        .collect();
    let dogbone = op(OpKind::Dogbone, mill(3.175, 3.0), slots, |s| {
        s.flat.style = Style::Inline;
        s.depth = Depth::new(3.0).unwrap();
    });
    let (job, cost) = cpu_time_of(|| build(&dogbone));
    assert!(!job.moves.is_empty(), "the dogbone job is empty");
    assert!(
        cost.as_secs_f64() * 1000.0 <= 150.0,
        "1,000 dogbone slots took {cost:?}"
    );

    let holes: Vec<Vec<ItemOutline>> = (0..1000)
        .map(|i| {
            let (col, row) = (f64::from(i % 40), f64::from(i / 40));
            vec![circle(5.0 + col * 12.0, 5.0 + row * 12.0, 5.0)]
        })
        .collect();
    let bore = op(OpKind::Bore, mill(3.175, 1.0), holes, |s| {
        s.depth = Depth::new(3.0).unwrap();
    });
    let (job, cost) = cpu_time_of(|| build(&bore));
    assert!(!job.moves.is_empty(), "the bore job is empty");
    assert!(
        cost.as_secs_f64() * 1000.0 <= 150.0,
        "1,000 bores took {cost:?}"
    );
}

/// Criterion 32: 1,000 Chamfer items of 20 nodes each build within 150 ms.
/// The budget is a release-build check (`docs/guides/test-suite.md`, the `performance-budgets`
/// job); a debug build only prints the time (it measured 240 to 448 ms of CPU there).
#[test]
fn c32_a_thousand_chamfer_items_of_twenty_nodes_build_within_150_ms() {
    let items: Vec<Vec<ItemOutline>> = (0..1000)
        .map(|i| {
            let (col, row) = (f64::from(i % 40), f64::from(i / 40));
            vec![polygon(10.0 + col * 9.0, 10.0 + row * 9.0, 4.0, 20)]
        })
        .collect();
    let chamfer = {
        let tool = vbit(60.0, 0.1);
        let tools = vec![tool.clone()];
        let mut settings = OperationSettings::new(OpKind::Chamfer, &tool, 60.0);
        settings = settings
            .edit("width_mm", "0.5", &tools, 60.0)
            .unwrap()
            .edit("side", Side::Outside.key(), &tools, 60.0)
            .unwrap();
        JobOperation {
            settings,
            tool,
            items,
            own_tabs: Vec::new(),
        }
    };
    let (job, cost) = cpu_time_of(|| build(&chamfer));
    assert!(!job.moves.is_empty(), "the chamfer job is empty");
    println!("1,000 chamfer items: {cost:?}");
    if !cfg!(debug_assertions) {
        assert!(
            cost.as_secs_f64() * 1000.0 <= 150.0,
            "1,000 chamfer items took {cost:?}"
        );
    }
}

/// Criterion 15: the Face of a 300 x 300 mm area with a 6 mm tool at 50 % builds within 25 ms,
/// and a Face of 100 compound shapes of 20 nodes each within 150 ms.
#[test]
fn c15_a_300_mm_face_builds_within_25_ms_and_a_hundred_compound_shapes_within_150_ms() {
    let big = op(
        OpKind::Face,
        mill(6.0, 3.0),
        vec![vec![rect(0.0, 0.0, 300.0, 300.0)]],
        |s| s.depth = Depth::new(1.0).unwrap(),
    );
    let (job, cost) = cpu_time_of(|| build(&big));
    assert!(!job.moves.is_empty(), "the 300 mm face is empty");
    assert!(
        cost.as_secs_f64() * 1000.0 <= 25.0,
        "a 300 x 300 mm face took {cost:?}"
    );

    let shapes: Vec<Vec<ItemOutline>> = (0..100)
        .map(|i| {
            let (col, row) = (f64::from(i % 10), f64::from(i / 10));
            vec![polygon(15.0 + col * 28.0, 15.0 + row * 28.0, 12.0, 20)]
        })
        .collect();
    let many = op(OpKind::Face, mill(6.0, 3.0), shapes, |s| {
        s.depth = Depth::new(1.0).unwrap();
    });
    let (job, cost) = cpu_time_of(|| build(&many));
    assert!(!job.moves.is_empty(), "the compound face is empty");
    assert!(
        cost.as_secs_f64() * 1000.0 <= 150.0,
        "100 compound shapes took {cost:?}"
    );
}
