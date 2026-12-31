//! `specs/0161-cnc-output` slice 3 (criteria 34, 36 to 39, 44): Profile on the line, Pocket and
//! Drill moves, checks (a) to (c) of criterion 36 on a 0.1 mm grid, and the GRBL goldens
//! `cnc_grbl_profile_on_line.nc`, `cnc_grbl_pocket.nc` and `cnc_grbl_drill_peck.nc`.
//! `CURVYO_BLESS=1` rewrites the goldens.
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

#[path = "support/one_tool.rs"]
mod one_tool;

use curvyo_cnc_core::{
    CncJob, Depth, ItemOutline, JobOperation, MAX_LINE, MoveKind, OpKind, OperationSettings, Peck,
    Side, Tool, ToolDiameter, ToolKind, WorkPoint,
};
use curvyo_document_core::{Point, Vec2};

const TOL: f64 = 0.01;
const K: f64 = 0.552_284_749_830_793_4;
/// The page height: page y maps to work y = 150 - y.
const H: f64 = 150.0;
const R: f64 = 3.175 / 2.0;

fn polygon(points: &[(f64, f64)], closed: bool) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed,
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    polygon(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true)
}

fn circle(cx: f64, cy: f64, r: f64) -> ItemOutline {
    let k = K * r;
    ItemOutline {
        anchors: vec![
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
        ],
        closed: true,
    }
}

fn op(kind: OpKind, tool: Tool, items: Vec<Vec<ItemOutline>>) -> JobOperation {
    let settings = OperationSettings::new(kind, &tool, 60.0);
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

fn gcode(page: &str, ops: &[JobOperation]) -> (CncJob, String) {
    one_tool::one_tool_gcode(page, ops, H)
}

fn golden(name: &str, text: &str) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap();
    assert!(want == text, "{name} differs from its golden");
}

fn on_line() -> Vec<JobOperation> {
    let mut o = op(
        OpKind::Profile,
        Tool::default_with_id("default"),
        vec![
            vec![rect(20.0, 20.0, 50.0, 30.0)],
            vec![polygon(&[(20.0, 80.0), (120.0, 80.0)], false)],
        ],
    );
    o.settings.side = Side::OnLine;
    o.settings.depth = Depth::new(2.0).unwrap();
    vec![o]
}

fn pocket_with_island() -> Vec<JobOperation> {
    let mut o = op(
        OpKind::Pocket,
        Tool::default_with_id("default"),
        vec![vec![rect(20.0, 20.0, 50.0, 50.0), circle(45.0, 45.0, 10.0)]],
    );
    o.settings.depth = Depth::new(2.0).unwrap();
    vec![o]
}

fn drill() -> Tool {
    let mut tool = Tool::new_of(ToolKind::Drill, "drill");
    tool.diameter = ToolDiameter::new(5.0).unwrap();
    tool
}

fn three_holes() -> Vec<JobOperation> {
    let mut o = op(
        OpKind::Drill,
        drill(),
        [30.0, 60.0, 90.0]
            .iter()
            .map(|&x| vec![circle(x, 40.0, 2.5)])
            .collect(),
    );
    o.settings.depth = Depth::new(6.0).unwrap();
    o.settings.peck = Peck::new(2.0).unwrap();
    vec![o]
}

/// The XY segments of the cutting moves (plunges are vertical) in page mm.
fn cuts(job: &CncJob, pass: u32) -> Vec<(Point, Point)> {
    let mut out = Vec::new();
    let mut from = WorkPoint::mm(0.0, 0.0, 0.0);
    for m in &job.moves {
        if m.kind == MoveKind::Cut && m.pass == pass {
            out.push((
                Point::new(from.x(), H - from.y()),
                Point::new(m.to.x(), H - m.to.y()),
            ));
        }
        from = m.to;
    }
    out
}

fn segment_distance(p: Point, (a, b): (Point, Point)) -> f64 {
    let ab = a.vector_to(b);
    let len2 = ab.x * ab.x + ab.y * ab.y;
    let t = if len2 <= 0.0 {
        0.0
    } else {
        ((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / len2
    };
    let t = t.clamp(0.0, 1.0);
    p.vector_to(Point::new(a.x + ab.x * t, a.y + ab.y * t))
        .length()
}

/// Points every `step` mm along each segment.
fn samples(segments: &[(Point, Point)], step: f64) -> Vec<Point> {
    let mut out = Vec::new();
    for &(a, b) in segments {
        let n = (a.vector_to(b).length() / step).ceil().max(1.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            out.push(Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
        }
    }
    out
}

#[test]
fn c34_on_the_line_mills_the_rectangle_and_the_open_line_themselves() {
    let (job, _) = gcode("On the line", &on_line());
    let segments = cuts(&job, 1);
    for p in samples(&segments, 0.5) {
        let on_rect = (20.0..=70.0).contains(&p.x)
            && ((p.y - 20.0).abs() < TOL || (p.y - 50.0).abs() < TOL)
            || (20.0..=50.0).contains(&p.y)
                && ((p.x - 20.0).abs() < TOL || (p.x - 70.0).abs() < TOL);
        let on_line = (p.y - 80.0).abs() < TOL && (20.0 - TOL..=120.0 + TOL).contains(&p.x);
        assert!(on_rect || on_line, "{p:?}");
    }
    assert_eq!(job.reports[0].open, 0, "open paths are milled On the line");
    assert_eq!(job.reports[0].loops, 2);
}

#[test]
fn c36_a_20_mm_square_pocket_meets_checks_a_to_c() {
    let mut o = op(
        OpKind::Pocket,
        Tool::default_with_id("default"),
        vec![vec![rect(0.0, 0.0, 20.0, 20.0)]],
    );
    o.settings.depth = Depth::new(1.0).unwrap();
    let (job, _) = gcode("Pocket", &[o]);
    let segments = cuts(&job, 1);
    // (a) no gouge: every tool-centre point at least r - 0.01 from the outline.
    for p in samples(&segments, 0.1) {
        let d = p.x.min(20.0 - p.x).min(p.y).min(20.0 - p.y);
        assert!(d >= R - TOL, "gouge at {p:?}: {d}");
    }
    // (b) no material left: every reachable point within r + 0.01 of a cutting move.
    for i in 0..=200 {
        for j in 0..=200 {
            let p = Point::new(f64::from(i) * 0.1, f64::from(j) * 0.1);
            let dx = (R - p.x).max(p.x - (20.0 - R)).max(0.0);
            let dy = (R - p.y).max(p.y - (20.0 - R)).max(0.0);
            if libm::hypot(dx, dy) > R {
                continue;
            }
            let near = segments
                .iter()
                .map(|&s| segment_distance(p, s))
                .fold(f64::INFINITY, f64::min);
            assert!(near <= R + TOL, "left at {p:?}: {near}");
        }
    }
    // (c) neighbouring rings at most Step-over + 0.01 apart; the first a 16.825 mm square.
    let ItemLoopsRings(rings) = rings_of(&[rect(0.0, 0.0, 20.0, 20.0)]);
    let width = |ring: &[Point]| {
        let xs = ring.iter().map(|p| p.x);
        xs.clone().fold(f64::NEG_INFINITY, f64::max) - xs.fold(f64::INFINITY, f64::min)
    };
    assert!((width(&rings[0]) - 16.825).abs() <= TOL);
    for pair in rings.windows(2) {
        let n = pair[0].len();
        let prev: Vec<(Point, Point)> =
            (0..n).map(|i| (pair[0][i], pair[0][(i + 1) % n])).collect();
        for &p in &pair[1] {
            let d = prev
                .iter()
                .map(|&s| segment_distance(p, s))
                .fold(f64::INFINITY, f64::min);
            assert!(d <= 1.27 + TOL, "{d}");
        }
    }
}

struct ItemLoopsRings(Vec<Vec<Point>>);

fn rings_of(item: &[ItemOutline]) -> ItemLoopsRings {
    match curvyo_cnc_core::pocket_rings(item, R, 1.27) {
        curvyo_cnc_core::ItemLoops::Rings(r) => {
            ItemLoopsRings(r.rings.into_iter().map(|l| l.points).collect())
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn c36_the_island_of_a_50_mm_square_stays_standing() {
    let (job, _) = gcode("Pocket", &pocket_with_island());
    for pass in [1, 2] {
        for p in samples(&cuts(&job, pass), 0.1) {
            let to_hole = p.vector_to(Point::new(45.0, 45.0)).length() - 10.0;
            assert!(to_hole >= R - TOL, "into the island at {p:?}: {to_hole}");
            let to_edge = (p.x - 20.0).min(70.0 - p.x).min(p.y - 20.0).min(70.0 - p.y);
            assert!(to_edge >= R - TOL, "gouge at {p:?}");
        }
    }
}

#[test]
fn c38_pecks_are_plain_g0_and_g1_lines_ending_at_the_depth() {
    let (job, text) = gcode("Drill", &three_holes());
    let plunges: Vec<f64> = job
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge)
        .map(|m| m.to.z())
        .collect();
    assert_eq!(plunges, [-2.0, -4.0, -6.0].repeat(3));
    let lines: Vec<&str> = text.lines().collect();
    let first = lines.iter().position(|l| l.contains("Z-2")).unwrap();
    assert_eq!(
        &lines[first..first + 7],
        [
            "G1 Z-2 F300",
            "G0 Z0.5",
            "G0 Z-1.8",
            "G1 Z-4",
            "G0 Z0.5",
            "G0 Z-3.8",
            "G1 Z-6"
        ]
    );
    assert!(!text.contains("G8"), "no canned cycle");
}

#[test]
fn c37_c39_three_circles_are_drilled_at_their_centres_nearest_next() {
    let (job, _) = gcode("Drill", &three_holes());
    let points: Vec<(f64, f64)> = job
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge && m.pass == 1)
        .map(|m| (m.to.x(), H - m.to.y()))
        .collect();
    assert_eq!(points.len(), 3);
    for (p, x) in points.iter().zip([30.0, 60.0, 90.0]) {
        assert!((p.0 - x).abs() < TOL && (p.1 - 40.0).abs() < TOL, "{p:?}");
    }
    assert_eq!(job.reports[0].larger, Vec::<usize>::new());
}

#[test]
fn c39_every_pocket_item_finishes_before_the_next() {
    let mut o = op(
        OpKind::Pocket,
        Tool::default_with_id("default"),
        vec![
            vec![rect(80.0, 10.0, 20.0, 20.0)],
            vec![rect(10.0, 10.0, 20.0, 20.0)],
        ],
    );
    o.settings.depth = Depth::new(2.0).unwrap();
    let (job, _) = gcode("Two", &[o]);
    let xs: Vec<bool> = job
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Cut)
        .map(|m| m.to.x() < 50.0)
        .collect();
    // The nearer item (at the origin) first, then the other, each with both passes.
    let switch = xs.iter().position(|left| !left).unwrap();
    assert!(xs[..switch].iter().all(|&l| l) && xs[switch..].iter().all(|&l| !l));
}

#[test]
fn c44_the_goldens_are_written_byte_identical_and_pass_the_line_rules() {
    for (name, ops) in [
        ("cnc_grbl_profile_on_line.nc", on_line()),
        ("cnc_grbl_pocket.nc", pocket_with_island()),
        ("cnc_grbl_drill_peck.nc", three_holes()),
    ] {
        let (_, text) = gcode(name, &ops);
        golden(name, &text);
        assert_eq!(gcode(name, &ops).1, text, "{name}: byte-identical");
        for line in text.lines() {
            assert!(line.len() <= MAX_LINE, "{line}");
            let code = line.split('(').next().unwrap();
            assert!(!code.contains(['?', '!', '~']), "{line}");
            assert!(!code.contains("M6") && !code.contains("G8") && !code.contains("G43"));
        }
    }
}
