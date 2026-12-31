//! `specs/0161-cnc-output` slice 9 (criteria 107 to 110, 113): the height map's volumes, the
//! scrub equality, the warnings on hand-made segment lists and on built jobs, and the goldens
//! `height_map_*.txt` (Z per cell in µm). `CURVYO_BLESS=1` rewrites the goldens.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

#[path = "support/round_trip.rs"]
mod round_trip;
use round_trip::write_gcode;
use std::sync::Arc;

use curvyo_cnc_core::height_map::{
    Grid, HeightMap, MapAt, MapBuild, MapJob, MapPlay, MapSegment, MapTool, WarningKind,
    segments_of,
};
use curvyo_cnc_core::{
    CncJob, Depth, FeedMmMin, FeedRow, ItemOutline, JobOperation, Move, OpKind, OperationSettings,
    Peck, Rpm, Side, StepDown, TabCount, Tool, ToolDiameter, ToolKind, WorkPoint, build_job,
    build_job_flat,
};
use curvyo_document_core::{Length, Point, Vec2};

/// The page height: page y maps to work y = 150 - y.
const H: f64 = 150.0;
const K: f64 = 0.552_284_749_830_793_4;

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
    let a = |x: f64, y: f64, i: (f64, f64)| {
        (Point::new(x, y), Vec2::new(i.0, i.1), Vec2::new(-i.0, -i.1))
    };
    ItemOutline {
        anchors: vec![
            a(cx + r, cy, (0.0, -k)),
            a(cx, cy + r, (k, 0.0)),
            a(cx - r, cy, (0.0, k)),
            a(cx, cy - r, (-k, 0.0)),
        ],
        closed: true,
    }
}

fn op(kind: OpKind, tool: Tool, depth: f64, items: Vec<Vec<ItemOutline>>) -> JobOperation {
    let mut settings = OperationSettings::new(kind, &tool, 60.0);
    settings.depth = Depth::new(depth).unwrap();
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

/// An arc as 64 chords (the editor passes GRBL's own), a straight move as its end.
fn chords(from: WorkPoint, m: &Move) -> Vec<WorkPoint> {
    let Some(arc) = m.arc else {
        return vec![m.to];
    };
    let (cx, cy) = (arc.centre.x(), arc.centre.y());
    let a0 = libm::atan2(from.y() - cy, from.x() - cx);
    let mut a1 = libm::atan2(m.to.y() - cy, m.to.x() - cx);
    if arc.clockwise && a1 >= a0 - 1e-12 {
        a1 -= std::f64::consts::TAU;
    } else if !arc.clockwise && a1 <= a0 + 1e-12 {
        a1 += std::f64::consts::TAU;
    }
    let r = libm::hypot(from.x() - cx, from.y() - cy);
    (1..=64)
        .map(|k| {
            let f = f64::from(k) / 64.0;
            if k == 64 {
                return m.to;
            }
            let a = a0 + (a1 - a0) * f;
            WorkPoint::mm(
                cx + r * libm::cos(a),
                cy + r * libm::sin(a),
                from.z() + (m.to.z() - from.z()) * f,
            )
        })
        .collect()
}

/// The map job of `ops` built as `job` over a `w` by `h` mm work area.
fn map_job(job: &CncJob, ops: &[JobOperation], w: f64, h: f64) -> Arc<MapJob> {
    let tools = ops.iter().map(|o| MapTool::of(&o.tool)).collect();
    let tool_of: Vec<usize> = (0..ops.len()).collect();
    Arc::new(MapJob::new(
        Grid::for_area(w, h),
        tools,
        segments_of(job, &tool_of, chords),
    ))
}

fn built(job: &Arc<MapJob>) -> MapBuild {
    let mut b = MapBuild::new(Arc::clone(job));
    assert!(b.step(usize::MAX));
    b
}

fn flat(ops: &[JobOperation]) -> CncJob {
    build_job_flat(ops, Length::from_mm(H), Length::from_mm(5.0))
}

fn arcs(ops: &[JobOperation]) -> CncJob {
    build_job(ops, Length::from_mm(H), Length::from_mm(5.0))
}

#[test]
fn c108_a_pocket_of_20_by_20_by_3_mm_removes_1200_mm3() {
    let ops = [op(
        OpKind::Pocket,
        Tool::default_with_id("default"),
        3.0,
        vec![vec![rect(20.0, 20.0, 20.0, 20.0)]],
    )];
    let job = map_job(&flat(&ops), &ops, 60.0, 150.0);
    let b = built(&job);
    let v = b.map().removed().mm3();
    assert!((v - 1_200.0).abs() <= 12.0, "{v} mm³");
    assert!(b.warnings().is_empty(), "{:?}", b.warnings());
    assert!((job.deepest().get() + 3.0).abs() < 1e-6);
}

#[test]
fn c108_a_ball_groove_on_the_line_is_the_ball_s_circle_in_section() {
    let mut tool = Tool::new_of(ToolKind::Ball, "ball");
    tool.step_down = StepDown::new(1.0).unwrap();
    let mut groove = op(
        OpKind::Profile,
        tool,
        1.0,
        vec![vec![polygon(&[(10.0, 20.0), (60.0, 20.0)], false)]],
    );
    groove.settings.side = Side::OnLine;
    let ops = [groove];
    let job = map_job(&flat(&ops), &ops, 80.0, 150.0);
    let build = built(&job);
    assert!(build.warnings().is_empty(), "{:?}", build.warnings());
    let (radius, line_y) = (3.175 / 2.0, H - 20.0);
    let grid = job.grid();
    let (col, _) = grid.cell_at(35.0, line_y).unwrap();
    for row in 0..grid.rows() {
        let (_, y) = grid.centre(col, row);
        let d = (y - line_y).abs();
        let want = if d < radius {
            (-1.0 + radius - (radius * radius - d * d).sqrt()).min(0.0)
        } else {
            0.0
        };
        let got = build.map().at(col, row).get();
        assert!((got - want).abs() <= 0.01, "at {d} mm: {got} vs {want}");
    }
}

#[test]
fn c108_a_90_degree_v_carve_2_mm_deep_is_4_mm_wide_at_the_top() {
    let tool = Tool::new_of(ToolKind::VBit, "v");
    let job = Arc::new(MapJob::new(
        Grid::for_area(50.0, 20.0),
        vec![MapTool::of(&tool)],
        vec![MapSegment {
            from: WorkPoint::mm(10.0, 10.0, -2.0),
            to: WorkPoint::mm(40.0, 10.0, -2.0),
            rapid: false,
            tool: 0,
            move_index: 0,
            operation: 0,
            drilled: false,
        }],
    ));
    let b = built(&job);
    let g = job.grid();
    let (col, _) = g.cell_at(25.0, 10.0).unwrap();
    let cut = (0..g.rows())
        .filter(|&r| b.map().at(col, r).get() < -1e-4)
        .count();
    #[allow(clippy::cast_precision_loss)]
    let width = cut as f64 * g.cell_mm();
    assert!(
        (width - 4.0).abs() <= g.cell_mm() / 2.0 + 1e-9,
        "{width} mm"
    );
    assert!(b.warnings().is_empty(), "a V-bit's depth is by design");
}

/// A job of a Pocket, a Profile with tabs and a Drill, straight moves.
fn mixed() -> (Vec<JobOperation>, CncJob) {
    let mut profile = op(
        OpKind::Profile,
        Tool::default_with_id("default"),
        3.0,
        vec![
            vec![rect(50.0, 20.0, 40.0, 25.0)],
            vec![circle(30.0, 70.0, 8.0)],
        ],
    );
    profile.settings.tab_count = TabCount::new(3).unwrap();
    let ops = vec![
        op(
            OpKind::Pocket,
            Tool::default_with_id("default"),
            2.0,
            vec![vec![rect(10.0, 10.0, 25.0, 30.0)]],
        ),
        profile,
    ];
    let job = flat(&ops);
    (ops, job)
}

/// The map of `job` swept forward from the start to `at`, no checkpoint involved.
fn forward(job: &MapJob, at: MapAt) -> HeightMap {
    let s = job.segments();
    let mut part: Vec<MapSegment> = s[..at.segment].to_vec();
    if at.fraction > 0.0 {
        let x = s[at.segment];
        let l = |a: f64, b: f64| a + (b - a) * at.fraction;
        let to = WorkPoint::mm(
            l(x.from.x(), x.to.x()),
            l(x.from.y(), x.to.y()),
            l(x.from.z(), x.to.z()),
        );
        part.push(MapSegment { to, ..x });
    }
    let truncated = Arc::new(MapJob::new(job.grid(), job.tools().to_vec(), part));
    built(&truncated).map().clone()
}

#[test]
fn c109_a_scrub_back_to_half_way_equals_the_map_built_forward_to_it() {
    let (ops, cnc) = mixed();
    let job = map_job(&cnc, &ops, 120.0, 150.0);
    for cap in [usize::MAX, 64 * 16 * 1024] {
        let b = {
            let mut b = MapBuild::with_cap(Arc::clone(&job), cap);
            assert!(b.step(usize::MAX));
            b
        };
        let mut play = MapPlay::new(job.grid());
        let end = job.at(cnc.moves.len(), 0.0);
        play.go_to(&b, end);
        assert!(play.map().same_cells(b.map()), "the end is the built map");
        let half = job.at(cnc.moves.len() / 2, 0.37);
        play.go_to(&b, half);
        assert!(
            play.map().same_cells(&forward(&job, half)),
            "scrub back, cap {cap}"
        );
        // Play on from there to three quarters equals the forward map too.
        let three = job.at(cnc.moves.len() * 3 / 4, 0.0);
        play.go_to(&b, three);
        assert!(
            play.map().same_cells(&forward(&job, three)),
            "play on, cap {cap}"
        );
    }
}

fn line(from: (f64, f64, f64), to: (f64, f64, f64), rapid: bool, move_index: usize) -> MapSegment {
    MapSegment {
        from: WorkPoint::mm(from.0, from.1, from.2),
        to: WorkPoint::mm(to.0, to.1, to.2),
        rapid,
        tool: 0,
        move_index,
        operation: 0,
        drilled: false,
    }
}

#[test]
fn c110_a_rapid_at_minus_1_across_uncut_material_and_a_cut_below_the_step_down_warn() {
    let tool = MapTool::of(&Tool::default_with_id("default"));
    let segments = vec![
        line((0.0, 0.0, 0.0), (0.0, 0.0, 5.0), true, 0),
        line((0.0, 0.0, 5.0), (10.0, 10.0, 5.0), true, 1),
        line((10.0, 10.0, 5.0), (10.0, 10.0, -1.0), false, 2),
        line((10.0, 10.0, -1.0), (30.0, 10.0, -1.0), false, 3),
        // Back along the cut groove at -1: material is gone, no warning.
        line((30.0, 10.0, -1.0), (10.0, 10.0, -1.0), true, 4),
        // On at -1 across uncut material: the first warning.
        line((10.0, 10.0, -1.0), (10.0, 30.0, -1.0), true, 5),
        line((10.0, 30.0, -1.0), (10.0, 30.0, 5.0), true, 6),
        // A plunge 3 mm into uncut material with a step-down of 1 mm: the second.
        line((40.0, 30.0, 5.0), (40.0, 30.0, -3.0), false, 7),
    ];
    let job = Arc::new(MapJob::new(
        Grid::for_area(50.0, 50.0),
        vec![tool],
        segments,
    ));
    let b = built(&job);
    let found: Vec<(WarningKind, usize)> = b
        .warnings()
        .iter()
        .map(|w| (w.kind, w.move_index))
        .collect();
    assert_eq!(
        found,
        [
            (WarningKind::RapidIntoMaterial, 5),
            (WarningKind::DeeperThanStepDown, 7)
        ]
    );
    assert_eq!(b.warnings()[0].text(412), "Rapid into material at line 412");
    assert_eq!(
        b.warnings()[1].text(87),
        "Cut deeper than the step-down at line 87"
    );
    assert!(
        b.warnings()
            .iter()
            .all(|w| w.text(1_000_000).chars().count() <= 70)
    );
}

/// Criterion 68's golden job: a Profile and a Drill with "Upcut 6" on MDF.
fn c68_job() -> Vec<JobOperation> {
    let mut tool = Tool::new_of(ToolKind::Flat, "5a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b");
    let mut row = FeedRow::of_tool(&tool, "MDF");
    row.feed = FeedMmMin::new(1_200.0).unwrap();
    row.rpm = Rpm::new(11_000).unwrap();
    tool.feeds.push(row);
    let (tool, _) = tool.for_material(Some("MDF"));
    let mut profile = op(
        OpKind::Profile,
        tool.clone(),
        2.0,
        vec![vec![rect(20.0, 20.0, 50.0, 30.0)]],
    );
    profile.settings.side = Side::Outside;
    let mut drill = op(
        OpKind::Drill,
        tool,
        3.0,
        vec![vec![rect(100.0, 30.0, 2.0, 2.0)]],
    );
    drill.settings.depth = Depth::new(3.0).unwrap();
    vec![profile, drill]
}

#[test]
fn c110_built_jobs_of_every_kind_raise_no_warning() {
    let mut drill = Tool::new_of(ToolKind::Drill, "drill");
    drill.diameter = ToolDiameter::new(5.0).unwrap();
    let mut holes = op(
        OpKind::Drill,
        drill,
        6.0,
        [30.0, 60.0, 90.0]
            .iter()
            .map(|&x| vec![circle(x, 40.0, 2.5)])
            .collect(),
    );
    holes.settings.peck = Peck::new(2.0).unwrap();
    let mut island = op(
        OpKind::Pocket,
        Tool::default_with_id("default"),
        2.0,
        vec![vec![rect(20.0, 60.0, 50.0, 50.0), circle(45.0, 85.0, 10.0)]],
    );
    island.settings.pocket.step_over = curvyo_cnc_core::StepOverPct::new(40.0).unwrap();
    let carve = op(
        OpKind::VCarve,
        Tool::new_of(ToolKind::VBit, "v"),
        3.0,
        vec![vec![rect(100.0, 80.0, 30.0, 12.0)]],
    );
    let mut tabs = op(
        OpKind::Profile,
        Tool::default_with_id("default"),
        4.0,
        vec![vec![circle(120.0, 40.0, 15.0)]],
    );
    tabs.settings.tab_count = TabCount::new(4).unwrap();
    let mut ball = Tool::new_of(ToolKind::Ball, "ball");
    ball.step_down = StepDown::new(0.5).unwrap();
    let mut on_line = op(
        OpKind::Profile,
        ball,
        1.5,
        vec![vec![polygon(&[(20.0, 130.0), (120.0, 140.0)], false)]],
    );
    on_line.settings.side = Side::OnLine;
    let (mixed_ops, _) = mixed();
    for (name, ops) in [
        ("criterion 68", c68_job()),
        ("pocket, profile with tabs", mixed_ops),
        ("drill pecks", vec![holes]),
        ("pocket with an island", vec![island]),
        ("v-carve", vec![carve]),
        ("tabs, arcs", vec![tabs]),
        ("ball on the line", vec![on_line]),
    ] {
        for cnc in [flat(&ops), arcs(&ops)] {
            let job = map_job(&cnc, &ops, 160.0, 150.0);
            let b = built(&job);
            assert!(b.warnings().is_empty(), "{name}: {:?}", b.warnings());
            assert!(b.map().removed().mm3() > 1.0, "{name} cuts");
        }
    }
}

/// The map as text: the grid, then each row from the top, Z per cell in µm.
fn golden_text(map: &HeightMap) -> String {
    let g = map.grid();
    let mut out = format!("{} x {} cells of {} mm\n", g.cols(), g.rows(), g.cell_mm());
    for row in (0..g.rows()).rev() {
        let cells: Vec<String> = (0..g.cols())
            .map(|c| map.at(c, row).um().to_string())
            .collect();
        out.push_str(&cells.join(" "));
        out.push('\n');
    }
    out
}

fn golden(name: &str, map: &HeightMap) {
    let text = golden_text(map);
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    assert!(
        std::fs::read_to_string(&path).unwrap() == text,
        "{name} differs from its golden"
    );
}

#[test]
fn c113_each_tool_kind_s_groove_and_plunge_match_their_goldens() {
    let mut tip = Tool::new_of(ToolKind::VBit, "v60");
    tip.angle = curvyo_cnc_core::AngleDeg::new(60.0).unwrap();
    tip.tip = curvyo_cnc_core::TipMm::new(0.5).unwrap();
    let tools = [
        Tool::default_with_id("default"),
        Tool::new_of(ToolKind::Ball, "ball"),
        tip,
        Tool::new_of(ToolKind::Drill, "drill"),
    ];
    let mut segments = Vec::new();
    for (k, _) in tools.iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let y = 2.5 + 5.0 * k as f64;
        let mut s = line((1.0, y, 0.2), (7.0, y, -1.2), false, 2 * k);
        s.tool = k;
        segments.push(s);
        let mut p = line((10.0, y, 1.0), (10.0, y, -1.5), false, 2 * k + 1);
        p.tool = k;
        segments.push(p);
    }
    let job = Arc::new(MapJob::new(
        Grid::for_area(12.0, 20.0),
        tools.iter().map(MapTool::of).collect(),
        segments,
    ));
    golden("height_map_tool_kinds.txt", built(&job).map());
}

#[test]
fn c110_each_move_names_the_line_that_writes_it() {
    use curvyo_cnc_core::{GcodeHeader, OutputFormat, ToolChange, move_lines};
    let ops = c68_job();
    let job = arcs(&ops);
    let safe = Length::from_mm(5.0);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Lines",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    for format in [OutputFormat::Grbl, OutputFormat::LinuxCnc] {
        let text = write_gcode(&job, &header, format, ops[0].tool.rpm);
        let lines = move_lines(&job, &header, format, ops[0].tool.rpm);
        let text_lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), job.moves.len());
        assert!(lines.windows(2).all(|w| w[0] <= w[1]));
        let plunge = job
            .moves
            .iter()
            .position(|m| m.kind == curvyo_cnc_core::MoveKind::Plunge)
            .unwrap();
        assert!(
            text_lines[lines[plunge] - 1].starts_with("G1 Z-"),
            "{format:?}"
        );
        let last = *lines.last().unwrap();
        assert!(last < text_lines.len() && text_lines[last].starts_with("M5"));
    }
}

#[test]
fn c128_with_stock_material_and_rapids_meet_only_the_stock_and_the_bed_warns_past_its_allowance() {
    let tool = MapTool::of(&Tool::default_with_id("default"));
    let on = |mut s: MapSegment, operation: usize| {
        s.operation = operation;
        s
    };
    // A 20 x 20 x 2 mm stock at (10, 10) on a 50 x 50 mm work area.
    let segments = vec![
        // A rapid at -1 off the stock: no material there.
        line((0.0, 0.0, 5.0), (0.0, 0.0, -1.0), true, 0),
        line((0.0, 0.0, -1.0), (0.0, 40.0, -1.0), true, 1),
        line((0.0, 40.0, -1.0), (0.0, 40.0, 5.0), true, 2),
        // Operation 0 cuts through within the 0.3 mm allowance (CN48): no warning.
        on(line((15.0, 15.0, 5.0), (15.0, 15.0, -2.3), false, 3), 0),
        on(line((15.0, 15.0, -2.3), (25.0, 15.0, -2.3), false, 4), 0),
        // Operation 1 goes past it, two moves at -2.5: one warning.
        on(line((25.0, 25.0, 5.0), (25.0, 25.0, -2.5), false, 5), 1),
        on(line((25.0, 25.0, -2.5), (25.0, 15.0, -2.5), false, 6), 1),
        // A rapid at -1 across uncut stock: the rapid warning still holds on the stock.
        line((25.0, 25.0, 5.0), (12.0, 25.0, -1.0), true, 7),
    ];
    let mut tool = tool;
    tool.step_down = None;
    let square = curvyo_cnc_core::StockRegion::from_rings(vec![vec![
        Point::new(10.0, 10.0),
        Point::new(30.0, 10.0),
        Point::new(30.0, 30.0),
        Point::new(10.0, 30.0),
    ]])
    .unwrap();
    let grid = Grid::for_area(50.0, 50.0).with_stock(
        &square,
        curvyo_document_core::Length::from_mm(2.0),
        curvyo_document_core::Length::from_mm(0.3),
    );
    let job = Arc::new(MapJob::new(grid, vec![tool], segments));
    let b = built(&job);
    let found: Vec<(WarningKind, usize)> = b
        .warnings()
        .iter()
        .map(|w| (w.kind, w.move_index))
        .collect();
    assert_eq!(
        found,
        [
            (WarningKind::CutIntoBed, 5),
            (WarningKind::RapidIntoMaterial, 7)
        ]
    );
    assert_eq!(b.warnings()[0].text(230), "Cut into the bed at line 230");
    // Off the stock nothing is material; the cut stock counts down to its bottom only.
    assert_eq!(b.map().z_at(5.0, 5.0), None);
    let removed = b.map().removed().mm3();
    assert!(removed > 0.0 && removed <= 20.0 * 20.0 * 2.0);
}

#[test]
fn c110_a_plunge_pocket_with_offset_and_leave_raises_no_step_down_warning() {
    use curvyo_cnc_core::{Clearing, LeaveMm, PocketOffset};
    let mut pocket = op(
        OpKind::Pocket,
        Tool::default_with_id("default"),
        3.0,
        vec![vec![rect(20.0, 60.0, 40.0, 30.0)]],
    );
    pocket.settings.pocket.clearing = Clearing::Plunge;
    pocket.settings.pocket.offset = PocketOffset::new(-2.0).unwrap();
    pocket.settings.pocket.leave = LeaveMm::new(0.3).unwrap();
    let ops = [pocket];
    for cnc in [flat(&ops), arcs(&ops)] {
        let b = built(&map_job(&cnc, &ops, 160.0, 150.0));
        assert!(b.warnings().is_empty(), "{:?}", b.warnings());
    }
}

/// `specs/aavx-cnc-3d-preview-panel` review U9: a 52 x 44 x 3 mm Pocket in three passes removes its
/// whole volume at the cell the rule chooses, built and played to its end (the play restores a
/// checkpoint: a tile cut again after one is copied again at the next), with arcs as the editor
/// builds it, and the same inside a stock that holds it as without one.
#[test]
fn u9_a_pocket_removes_the_same_volume_inside_a_stock_as_without_one() {
    use curvyo_cnc_core::height_map::{choose_cell, swept_mm2};
    let ops = [op(
        OpKind::Pocket,
        Tool::default_with_id("default"),
        3.0,
        vec![vec![rect(20.0, 20.0, 52.0, 44.0)]],
    )];
    // 52 x 44 x 3 mm less the four corners the 3.175 mm end mill leaves round.
    let r = 3.175 / 2.0;
    let want = (52.0 * 44.0 - (4.0 - std::f64::consts::PI) * r * r) * 3.0;
    let tools: Vec<MapTool> = ops.iter().map(|o| MapTool::of(&o.tool)).collect();
    let board = curvyo_cnc_core::StockRegion::from_rings(vec![vec![
        Point::new(10.0, 76.0),
        Point::new(90.0, 76.0),
        Point::new(90.0, 140.0),
        Point::new(10.0, 140.0),
    ]])
    .unwrap();
    // A board turned 10 degrees about the pocket's centre: its box is no whole number of tiles,
    // and its edge tiles start off the stock in part.
    let (sin, cos) = libm::sincos(10_f64 * (core::f64::consts::PI / 180.0));
    let turned = |u: f64, v: f64| Point::new(46.0 + u * cos - v * sin, 108.0 + u * sin + v * cos);
    let tilted = curvyo_cnc_core::StockRegion::from_rings(vec![vec![
        turned(-41.0, -32.0),
        turned(41.0, -32.0),
        turned(41.0, 32.0),
        turned(-41.0, 32.0),
    ]])
    .unwrap();
    let (lo, hi) = tilted.bounds();
    for (name, job) in [("flat", flat(&ops)), ("arcs", arcs(&ops))] {
        let segments = segments_of(&job, &[0], chords);
        for (stock, origin, size) in [
            (None, (0.0, 0.0), (100.0, H)),
            (Some(&board), (10.0, 76.0), (80.0, 64.0)),
            (Some(&tilted), (lo.x, lo.y), (hi.x - lo.x, hi.y - lo.y)),
        ] {
            let cell = choose_cell(size, swept_mm2(&segments, &tools, (origin, size)));
            let mut grid = Grid::over(origin, size, cell);
            if let Some(region) = stock {
                grid = grid.with_stock(region, Length::from_mm(10.0), Length::from_mm(0.3));
            }
            let map_job = Arc::new(MapJob::new(grid.clone(), tools.clone(), segments.clone()));
            let b = built(&map_job);
            let mut play = MapPlay::new(grid);
            play.go_to(&b, map_job.at(usize::MAX, 0.0));
            let stock = stock.is_some();
            assert!(
                play.map().same_cells(b.map()),
                "{name}, stock {stock}: the played end is the built map"
            );
            for (what, v) in [
                ("build", b.map().removed().mm3()),
                ("play", play.map().removed().mm3()),
            ] {
                assert!(
                    (v - want).abs() <= want * 0.01,
                    "{name}, {what}, stock {stock}, cell {cell}: {v} mm³ of {want}"
                );
            }
        }
    }
}

/// Review U9: a one-pass Pocket that reaches the edge tiles of a board (tiles that start off the
/// stock in part) plays to the same map the build made: a tile cut only before the first
/// checkpoint is copied there too.
#[test]
fn u9_a_play_to_the_end_equals_the_build_on_a_board_s_edge_tiles() {
    use curvyo_cnc_core::height_map::{choose_cell, swept_mm2};
    let ops = [op(
        OpKind::Pocket,
        Tool::default_with_id("default"),
        1.0,
        vec![vec![rect(20.0, 20.0, 52.0, 44.0)]],
    )];
    let tools: Vec<MapTool> = ops.iter().map(|o| MapTool::of(&o.tool)).collect();
    // The board 1 mm round the pocket (work Y 86 to 130).
    let board = curvyo_cnc_core::StockRegion::from_rings(vec![vec![
        Point::new(19.0, 85.0),
        Point::new(73.0, 85.0),
        Point::new(73.0, 131.0),
        Point::new(19.0, 131.0),
    ]])
    .unwrap();
    let (origin, size) = ((19.0, 85.0), (54.0, 46.0));
    let segments = segments_of(&flat(&ops), &[0], chords);
    let cell = choose_cell(size, swept_mm2(&segments, &tools, (origin, size)));
    let grid = Grid::over(origin, size, cell).with_stock(
        &board,
        Length::from_mm(10.0),
        Length::from_mm(0.3),
    );
    let job = Arc::new(MapJob::new(grid.clone(), tools, segments));
    let b = built(&job);
    let mut play = MapPlay::new(grid);
    play.go_to(&b, job.at(usize::MAX, 0.0));
    assert!(play.map().same_cells(b.map()));
}
