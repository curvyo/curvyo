//! `specs/0161-cnc-output` slice 4 (criteria 50, 52, 53, 57): tab lifts on a Profile's passes,
//! V-carve depths and passes, and the GRBL goldens `cnc_grbl_tabs.nc`, `cnc_grbl_vcarve_rect.nc`
//! and `cnc_grbl_vcarve_ring.nc`. `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

#[path = "support/one_tool.rs"]
mod one_tool;

use curvyo_cnc_core::{
    CncJob, Depth, ItemOutline, JobOperation, MAX_LINE, MoveKind, OpKind, OperationSettings, Side,
    StepDown, TabCount, Tool, ToolKind,
};
use curvyo_document_core::{Point, Vec2};

const K: f64 = 0.552_284_749_830_793_4;
const H: f64 = 150.0;

fn polygon(points: &[(f64, f64)]) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

/// A `w` x `h` rectangle drawn from its bottom-left corner (page y points down), along the bottom
/// first.
fn rect_from_bottom_left(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    polygon(&[(x, y + h), (x + w, y + h), (x + w, y), (x, y)])
}

fn circle(cx: f64, cy: f64, r: f64, reverse: bool) -> ItemOutline {
    let k = K * r;
    let mut anchors = vec![
        (
            Point::new(cx + r, cy),
            Vec2::new(0.0, -k),
            Vec2::new(0.0, k),
        ),
        (
            Point::new(cx, cy + r),
            Vec2::new(k, 0.0),
            Vec2::new(-k, 0.0),
        ),
        (
            Point::new(cx - r, cy),
            Vec2::new(0.0, k),
            Vec2::new(0.0, -k),
        ),
        (
            Point::new(cx, cy - r),
            Vec2::new(-k, 0.0),
            Vec2::new(k, 0.0),
        ),
    ];
    if reverse {
        anchors.reverse();
        anchors = anchors.into_iter().map(|(p, i, o)| (p, o, i)).collect();
    }
    ItemOutline {
        anchors,
        closed: true,
    }
}

fn job_of(op: JobOperation) -> (CncJob, String) {
    one_tool::one_tool_gcode("Slice 4", &[op], H)
}

fn profile(items: Vec<Vec<ItemOutline>>, count: u64, depth: f64, step: f64) -> JobOperation {
    let mut tool = Tool::default_with_id("default");
    tool.step_down = StepDown::new(step).unwrap();
    let mut settings = OperationSettings::new(OpKind::Profile, &tool, 60.0);
    settings.side = Side::Outside;
    settings.depth = Depth::new(depth).unwrap();
    settings.tab_count = TabCount::new(count).unwrap();
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

fn carve(items: Vec<Vec<ItemOutline>>, max_depth: f64) -> JobOperation {
    let tool = Tool::new_of(ToolKind::VBit, "v");
    let mut settings = OperationSettings::new(OpKind::VCarve, &tool, 60.0);
    settings.depth = Depth::new(max_depth).unwrap();
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

/// Per pass, the Z values of its moves after the plunge, and the XY length of each stretch at
/// `top`.
fn passes(job: &CncJob, top: f64) -> Vec<(Vec<f64>, Vec<f64>)> {
    let mut out: Vec<(Vec<f64>, Vec<f64>)> = Vec::new();
    let mut at = job.moves[0].to;
    let mut run = 0.0;
    for m in &job.moves {
        if m.pass > 0 {
            let k = m.pass as usize;
            if out.len() < k {
                out.resize(k, (Vec::new(), Vec::new()));
            }
            let (zs, stretches) = &mut out[k - 1];
            if !zs.contains(&m.to.z()) {
                zs.push(m.to.z());
            }
            let lifted = (at.z() - top).abs() < 1e-9 && (m.to.z() - top).abs() < 1e-9;
            if lifted {
                run += libm::hypot(m.to.x() - at.x(), m.to.y() - at.y());
            } else if run > 0.0 {
                stretches.push(run);
                run = 0.0;
            }
        }
        at = m.to;
    }
    out
}

#[test]
fn c50_the_deepest_pass_rises_to_the_tab_top_over_width_plus_the_tool_at_each_tab() {
    let op = profile(
        vec![vec![rect_from_bottom_left(20.0, 50.0, 100.0, 30.0)]],
        2,
        6.0,
        2.0,
    );
    let (job, _) = job_of(op);
    let found = passes(&job, -4.5);
    assert_eq!(found.len(), 3);
    assert_eq!(found[0].0, [-2.0]);
    assert_eq!(found[1].0, [-4.0]);
    let mut zs = found[2].0.clone();
    zs.sort_by(f64::total_cmp);
    assert_eq!(zs, [-6.0, -4.5]);
    assert_eq!(found[2].1.len(), 2, "two tabs");
    for &length in &found[2].1 {
        assert!((length - 8.175).abs() <= 0.01, "{length}");
    }
    // The lifts lie at 65 and 195 mm along the outline: on the long sides, x 85 and x 55.
    let lifted: Vec<(f64, f64)> = job
        .moves
        .iter()
        .filter(|m| m.pass == 3 && (m.to.z() + 4.5).abs() < 1e-9 && m.kind == MoveKind::Cut)
        .map(|m| (m.to.x(), m.to.y()))
        .collect();
    assert!(lifted.iter().any(|p| (p.0 - (85.0 + 4.0875)).abs() < 0.02));
    assert!(
        lifted
            .iter()
            .any(|p| (p.0 - (55.0 - 4.0875)).abs() < 0.02 || (p.0 - (55.0 + 4.0875)).abs() < 0.02)
    );
}

#[test]
fn c52_c57_v_carve_passes_clamp_at_the_step_down_and_reach_the_middle_s_depth() {
    let (job, _) = job_of(carve(
        vec![vec![rect_from_bottom_left(20.0, 50.0, 100.0, 10.0)]],
        10.0,
    ));
    let deepest = job.moves.iter().map(|m| -m.to.z()).fold(0.0, f64::max);
    assert!((deepest - 5.0).abs() <= 0.15, "{deepest}");
    // Pass k never goes below k mm (the V-bit's 1 mm step-down).
    for m in job.moves.iter().filter(|m| m.pass > 0) {
        assert!(-m.to.z() <= f64::from(m.pass) + 1e-9, "{m:?}");
    }
    let (job, _) = job_of(carve(
        vec![vec![
            circle(60.0, 60.0, 20.0, false),
            circle(60.0, 60.0, 15.0, true),
        ]],
        10.0,
    ));
    let cut: Vec<f64> = job
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Cut && m.pass == 3)
        .map(|m| -m.to.z())
        .collect();
    assert_ne!(cut.len(), 0);
    assert!(cut.iter().all(|d| (d - 2.5).abs() <= 0.075), "{cut:?}");
    assert_eq!(job.reports[0].uncut, Vec::<usize>::new());
}

#[test]
fn c53_a_30_mm_strip_with_a_5_mm_cap_reports_its_uncut_middle() {
    let (job, _) = job_of(carve(
        vec![vec![rect_from_bottom_left(20.0, 50.0, 100.0, 30.0)]],
        5.0,
    ));
    assert_eq!(job.reports[0].uncut, [0]);
}

#[test]
fn c57_the_goldens_are_written_byte_identical_and_pass_the_line_rules() {
    let ring = vec![
        circle(60.0, 60.0, 20.0, false),
        circle(60.0, 60.0, 15.0, true),
    ];
    for (name, op) in [
        (
            "cnc_grbl_tabs.nc",
            profile(
                vec![vec![rect_from_bottom_left(20.0, 50.0, 50.0, 30.0)]],
                4,
                6.0,
                2.0,
            ),
        ),
        (
            "cnc_grbl_vcarve_rect.nc",
            carve(
                vec![vec![rect_from_bottom_left(20.0, 50.0, 100.0, 10.0)]],
                10.0,
            ),
        ),
        ("cnc_grbl_vcarve_ring.nc", carve(vec![ring.clone()], 10.0)),
    ] {
        let (_, text) = job_of(op.clone());
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        if std::env::var_os("CURVYO_BLESS").is_some() {
            std::fs::write(&path, &text).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap();
        assert!(want == text, "{name} differs from its golden");
        assert_eq!(job_of(op).1, text, "{name}: byte-identical");
        for line in text.lines() {
            assert!(line.len() <= MAX_LINE, "{line}");
            assert!(line.is_ascii(), "{line}");
            let code = line.split('(').next().unwrap();
            assert!(!code.contains(['?', '!', '~']), "{line}");
            assert!(!code.contains("M6") && !code.contains("G8") && !code.contains("G43"));
        }
    }
}
