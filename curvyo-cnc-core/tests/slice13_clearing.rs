//! `specs/0161-cnc-output` slices 13 and 14 (criteria 136 to 140, 142, 145 and 147): Adaptive
//! and Plunge clear a Pocket as Rings does, Adaptive within its engagement, Plunge's holes are
//! straight plunges and its finish takes only what remains, the signed Offset grows and shrinks
//! the area, and the goldens `cnc_grbl_adaptive.nc` and `cnc_grbl_plunge.nc` with the arc-less
//! Generic check. The swept area is measured on the test's own raster (`support/swept.rs`).
//! `CURVYO_BLESS=1` rewrites the goldens.
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names
)]

#[path = "support/one_tool.rs"]
mod one_tool;
#[path = "support/swept.rs"]
mod swept;

use curvyo_cnc_core::{
    Clearing, CncJob, Depth, Direction, GcodeHeader, ItemLoops, ItemOutline, JobOperation,
    MoveKind, OpKind, OperationSettings, OutputFormat, Pattern, PocketOffset, StepDown, Tool,
    ToolChange, ToolDiameter, build_job, centre_cut_line, pocket_item, write_gcode,
};
use curvyo_document_core::{Length, Point, Vec2};
use swept::{Fine, level_cuts, sweep};

/// The page height: page y maps to work y = 150 - y.
const H: f64 = 150.0;
const K: f64 = 0.552_284_749_830_793_4;

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    ItemOutline {
        anchors: p
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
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

/// A 6 mm flat end mill cutting `step_down` mm per level.
fn mill(step_down: f64) -> Tool {
    let mut tool = Tool::default_with_id("default");
    tool.diameter = ToolDiameter::new(6.0).unwrap();
    tool.step_down = StepDown::new(step_down).unwrap();
    tool
}

fn pocket(
    items: Vec<Vec<ItemOutline>>,
    clearing: Clearing,
    depth: f64,
    tool: Tool,
) -> JobOperation {
    let mut settings = OperationSettings::new(OpKind::Pocket, &tool, 60.0);
    settings.depth = Depth::new(depth).unwrap();
    settings.pocket.clearing = clearing;
    JobOperation {
        settings,
        tool,
        items,
        own_tabs: Vec::new(),
    }
}

fn job(op: &JobOperation) -> CncJob {
    build_job(
        std::slice::from_ref(op),
        Length::from_mm(H),
        Length::from_mm(5.0),
    )
}

/// The page ring `points` in work coordinates.
fn work(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    points.iter().map(|&(x, y)| (x, H - y)).collect()
}

/// The circle about `(cx, cy)` (page) of radius `r` as a polygon within 0.001 mm, in work mm.
fn work_circle(cx: f64, cy: f64, r: f64) -> Vec<(f64, f64)> {
    (0..720)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 720.0;
            (cx + r * a.cos(), H - (cy + r * a.sin()))
        })
        .collect()
}

/// The 60 x 40 mm pocket with a 12 mm island of criterion 137.
fn island_pocket() -> Vec<ItemOutline> {
    vec![rect(20.0, 20.0, 60.0, 40.0), circle(50.0, 40.0, 6.0)]
}

/// The area `op` sweeps at its last level, on a raster of `cell` mm over the page box
/// `(x, y, w, h)`.
fn swept_area(op: &JobOperation, area: (f64, f64, f64, f64), cell: f64) -> Fine {
    let j = job(op);
    let z = -op.settings.depth.get();
    let (x, y, w, h) = area;
    let mut fine = Fine::new(x - 1.0, H - y - h - 1.0, w + 2.0, h + 2.0, cell);
    let flat = one_tool::chords(&j.moves);
    let chorded = CncJob { moves: flat, ..j };
    sweep(
        &mut fine,
        &chorded,
        &level_cuts(&chorded, z),
        op.tool.diameter.get() / 2.0,
        z,
    );
    fine
}

/// The largest engagement of `op`'s first level, measured from the area its moves remove out
/// of the pocket's material on a raster of `cell` mm in steps of `step` mm: the helix and the
/// plunges cut without being measured.
fn peak_engagement(op: &JobOperation, material: &mut Fine, step: f64) -> f64 {
    let j = job(op);
    let chorded = one_tool::chords(&j.moves);
    let d = op.tool.diameter.get();
    let r = d / 2.0;
    let z = chorded
        .iter()
        .filter(|m| m.kind == MoveKind::Cut)
        .map(|m| m.to.z())
        .fold(f64::NEG_INFINITY, f64::max);
    let cell2 = material.cell * material.cell;
    let mut most: f64 = 0.0;
    let mut from = (0.0, 0.0, 0.0);
    for m in &chorded {
        let to = (m.to.x(), m.to.y(), m.to.z());
        let at_level = (from.2 - z).abs() < 1e-3 && (to.2 - z).abs() < 1e-3;
        if m.kind == MoveKind::Cut && at_level {
            let len = (to.0 - from.0).hypot(to.1 - from.1);
            // Steps of at least the walk's step (CN54's δ), as the engagement is defined.
            let n = (len / step + 1e-6).floor().max(1.0);
            let mut a = (from.0, from.1);
            for k in 1..=n as usize {
                let t = k as f64 / n;
                let b = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                let moved = (b.0 - a.0).hypot(b.1 - a.1);
                let removed = material.take_step(a, b, r) as f64 * cell2;
                // A move shorter than the step (a link's end) is measured over the step.
                most = most.max(removed / (moved.max(step) * d));
                if removed / (moved.max(step) * d) > 0.2 {
                    eprintln!("engagement {:.3} at {b:?}", removed / (moved.max(step) * d));
                }
                a = b;
            }
        } else if m.kind == MoveKind::Plunge {
            material.capsule((from.0, from.1), (to.0, to.1), r, false);
        }
        from = to;
    }
    most
}

#[test]
fn c136_rings_is_a_new_pockets_clearing() {
    let tool = mill(1.0);
    let s = OperationSettings::new(OpKind::Pocket, &tool, 60.0);
    assert_eq!(s.pocket.clearing, Clearing::Rings);
    assert_eq!(s.pocket.engagement.get(), 15.0);
    assert_eq!(s.pocket.spacing.get(), 90.0);
    assert_eq!(s.pocket.pattern, Pattern::Grid);
    assert!(s.pocket.finish);
    assert_eq!((s.pocket.leave.get(), s.pocket.offset.get()), (0.0, 0.0));
}

#[test]
fn c137_adaptive_clears_as_rings_do_within_its_engagement() {
    let box_ = (20.0, 20.0, 60.0, 40.0);
    let rings = pocket(vec![island_pocket()], Clearing::Rings, 1.0, mill(1.0));
    let adaptive = pocket(vec![island_pocket()], Clearing::Adaptive, 1.0, mill(1.0));
    let a = swept_area(&adaptive, box_, 0.01);
    let b = swept_area(&rings, box_, 0.01);
    let off = a.farthest_from(&b, 0.2);
    assert!(off <= 0.05, "Adaptive's area is {off} mm off Rings'");
    // The engagement, measured on a 0.02 mm raster of the pocket's material.
    let mut material = Fine::new(19.0, H - 61.0, 62.0, 42.0, 0.02);
    material.polygon(
        &work(&[(20.0, 20.0), (80.0, 20.0), (80.0, 60.0), (20.0, 60.0)]),
        true,
    );
    material.polygon(&work_circle(50.0, 40.0, 6.0), false);
    let peak = peak_engagement(&adaptive, &mut material, 0.3);
    assert!(peak <= 0.15 + 0.05, "peak engagement {peak}");
    let (cut_a, air_a) = job(&adaptive).lengths();
    let (cut_r, air_r) = job(&rings).lengths();
    let (tight, against_mm) = walk_report(&adaptive);
    eprintln!(
        "criterion 137: Adaptive cuts {cut_a:.0} mm and rapids {air_a:.0} mm, Rings {cut_r:.0} and \
         {air_r:.0} mm, peak {peak:.3}; {tight} turns tighter than the tool radius, {against_mm:.0} \
         mm cut against the milling direction"
    );
}

/// Of `op`'s first item's Adaptive walk (the walls' contours left out, they follow the corners):
/// how many turns are tighter than the tool radius (the circle through three successive points),
/// and how many mm run against the operation's milling direction (reported, not limited).
fn walk_report(op: &JobOperation) -> (usize, f64) {
    let d = op.tool.diameter.get();
    let r = d / 2.0;
    let plan = op
        .settings
        .pocket
        .plan(op.tool.diameter, op.settings.direction == Direction::Climb);
    let ItemLoops::Cleared(c) = pocket_item(&op.items[0], &plan) else {
        panic!("not cleared");
    };
    let walls = c.clear.len();
    let walk = &c.paths[..c.paths.len() - walls];
    let tight = walk
        .iter()
        .flat_map(|p| p.points.windows(3))
        .filter(|w| {
            let (a, b, q) = (w[0], w[1], w[2]);
            let (ab, bq, aq) = (a.vector_to(b), b.vector_to(q), a.vector_to(q));
            let twice_area = (ab.x * aq.y - ab.y * aq.x).abs();
            // The circumradius |ab| |bq| |aq| / (2 x twice the area), below r by a micrometre.
            twice_area > 1e-12
                && ab.length() * bq.length() * aq.length() / (2.0 * twice_area) < r - 1e-3
        })
        .count();
    (tight, c.walk.against as f64 * d / 20.0)
}

#[test]
fn c138_c140_plunge_holes_are_straight_plunges_at_the_plunge_feed() {
    let mut op = pocket(vec![island_pocket()], Clearing::Plunge, 4.0, mill(2.0));
    op.settings.pocket.finish = false;
    let j = job(&op);
    let report = &j.reports[0];
    assert!(report.holes > 0);
    assert_eq!(report.finish_engagement, None);
    let plunge = op.tool.plunge;
    let mut from = j.moves[0].to;
    for m in &j.moves {
        if m.kind != MoveKind::Rapid {
            // Criterion 140: the plunge phase has no sideways cut.
            assert!((m.to.x() - from.x()).abs() < 1e-9 && (m.to.y() - from.y()).abs() < 1e-9);
            assert_eq!(
                (m.kind, m.feed, m.to.z()),
                (MoveKind::Plunge, Some(plunge), -4.0)
            );
        }
        from = m.to;
    }
    assert_eq!(
        j.moves
            .iter()
            .filter(|m| m.kind == MoveKind::Plunge)
            .count(),
        report.holes
    );
    assert_eq!(j.drills, vec![None], "no canned cycle (criterion 142)");
}

#[test]
fn c139_c140_the_finish_clears_as_rings_do_and_reports_its_engagement() {
    let box_ = (20.0, 20.0, 60.0, 40.0);
    let rings = pocket(vec![island_pocket()], Clearing::Rings, 1.0, mill(1.0));
    let plunge = pocket(vec![island_pocket()], Clearing::Plunge, 1.0, mill(1.0));
    let a = swept_area(&plunge, box_, 0.01);
    let b = swept_area(&rings, box_, 0.01);
    let off = a.farthest_from(&b, 0.2);
    assert!(off <= 0.05, "Plunge's area is {off} mm off Rings'");
    let j = job(&plunge);
    let report = &j.reports[0];
    let pct = report.finish_engagement.unwrap();
    assert!(pct > 0 && pct <= 100, "{pct}");
    // Only where material remains: the finish cuts less than the Rings do.
    let feed_cut = |job: &CncJob| {
        let mut from = job.moves[0].to;
        let mut sum = 0.0;
        for m in &job.moves {
            if m.kind == MoveKind::Cut {
                sum += m.length_from(from);
            }
            from = m.to;
        }
        sum
    };
    assert!(feed_cut(&j) < feed_cut(&job(&rings)));
}

#[test]
fn c147_a_signed_offset_grows_and_shrinks_the_cleared_square() {
    for (offset, side) in [(1.0, 42.0), (-1.0, 38.0)] {
        let mut op = pocket(
            vec![vec![rect(40.0, 40.0, 40.0, 40.0)]],
            Clearing::Rings,
            1.0,
            mill(1.0),
        );
        op.settings.pocket.offset = PocketOffset::new(offset).unwrap();
        let fine = swept_area(&op, (38.0, 38.0, 44.0, 44.0), 0.01);
        let (x0, y0, x1, y1) = fine.extent();
        assert!((x1 - x0 - side).abs() <= 0.05, "{offset}: {}", x1 - x0);
        assert!((y1 - y0 - side).abs() <= 0.05, "{offset}: {}", y1 - y0);
    }
    let mut gone = pocket(
        vec![vec![rect(40.0, 40.0, 40.0, 40.0)]],
        Clearing::Rings,
        1.0,
        mill(1.0),
    );
    gone.settings.pocket.offset = PocketOffset::new(-25.0).unwrap();
    let j = job(&gone);
    assert_eq!(j.reports[0].gone, vec![0]);
    assert!(j.is_empty());
}

#[test]
fn c143_a_flat_mill_without_a_centre_cut_plunges_with_the_warn_line() {
    let mut tool = mill(2.0);
    tool.centre_cutting = false;
    let op = pocket(vec![island_pocket()], Clearing::Plunge, 2.0, tool.clone());
    assert!(centre_cut_line(&tool, true).is_some());
    assert!(job(&op).reports[0].holes > 0, "warned, never refused");
}

/// The golden pocket of criterion 142: 50 x 50 mm with an island, a 6 mm flat end mill, 12 mm
/// deep in two levels.
fn golden_op(clearing: Clearing) -> JobOperation {
    let items = vec![vec![rect(20.0, 20.0, 50.0, 50.0), circle(45.0, 45.0, 8.0)]];
    pocket(items, clearing, 12.0, mill(6.0))
}

/// The small Adaptive of the pull-request gate: a 24 x 16 mm pocket with a 4 mm island, Offset
/// -0.5 mm, a 6 mm mill 3 mm deep in one level.
fn small_op() -> JobOperation {
    let items = vec![vec![rect(20.0, 20.0, 24.0, 16.0), circle(32.0, 28.0, 2.0)]];
    let mut op = pocket(items, Clearing::Adaptive, 3.0, mill(3.0));
    op.settings.pocket.offset = PocketOffset::new(-0.5).unwrap();
    op
}

fn golden(name: &str, text: &str) {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap();
    assert!(want == text, "{name} differs from its golden");
}

/// The golden of `clearing` written byte-identical and read back within 0.01 mm, without a
/// canned cycle.
fn check_golden(name: &str, clearing: Clearing) {
    check_golden_of(name, &golden_op(clearing));
}

/// [`check_golden`] of `op`.
fn check_golden_of(name: &str, op: &JobOperation) {
    let op = op.clone();
    let (job, text) = one_tool::one_tool_gcode(name, std::slice::from_ref(&op), H);
    golden(name, &text);
    let read = one_tool::gcode_read::read(&text);
    let written = one_tool::gcode_read::points(&read.segs, 0.001);
    let built = one_tool::ends(&job.moves);
    let (d, at) = one_tool::gcode_read::farthest(&written, &built);
    assert!(d <= 0.01, "{name}: read back {d} mm off at {at:?}");
    assert!(
        !read.words.iter().any(|w| w.starts_with("G8")),
        "{name}: no canned cycle"
    );
}

#[test]
fn c142_the_plunge_golden_reads_back_and_writes_no_cycle() {
    check_golden("cnc_grbl_plunge.nc", Clearing::Plunge);
}

#[test]
fn c142_the_adaptive_golden_reads_back_and_writes_no_cycle() {
    check_golden("cnc_grbl_adaptive.nc", Clearing::Adaptive);
}

#[test]
fn c142_c147_the_small_adaptive_golden_with_an_offset_reads_back() {
    check_golden_of("cnc_grbl_adaptive_small.nc", &small_op());
}

#[test]
fn c142_generic_writes_the_adaptive_without_arcs_within_the_chord_tolerance() {
    let j = check_generic(Clearing::Adaptive);
    assert!(
        j.moves.iter().any(|m| m.arc.is_some()),
        "the walk is fitted with arcs"
    );
}

#[test]
fn c142_generic_writes_the_plunge_as_straight_plunges_without_a_cycle() {
    let j = check_generic(Clearing::Plunge);
    assert!(j.reports[0].holes > 0);
}

/// The golden operation of `clearing` written for Generic: no `G2`/`G3` and no canned cycle,
/// its chords within 0.01 mm of the job's moves; the job.
fn check_generic(clearing: Clearing) -> CncJob {
    let op = golden_op(clearing);
    let ops = [op];
    let safe = Length::from_mm(5.0);
    let j = build_job(&ops, Length::from_mm(H), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Generic",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let text = write_gcode(&j, &header, OutputFormat::Generic, ops[0].tool.rpm);
    let read = one_tool::gcode_read::read(&text);
    assert!(
        !read
            .words
            .iter()
            .any(|w| w == "G2" || w == "G3" || w.starts_with("G8")),
        "Generic has no arcs and no canned cycle"
    );
    let written = one_tool::gcode_read::points(&read.segs, 0.001);
    let exact = one_tool::ends(&one_tool::chords(&j.moves));
    let (d, at) = one_tool::gcode_read::farthest(&written, &exact);
    assert!(d <= 0.01, "a chord end {d} mm off the moves at {at:?}");
    j
}

#[test]
fn c145_engagement_and_leave_keep_their_ranges() {
    let tool = mill(1.0);
    let s = OperationSettings::new(OpKind::Pocket, &tool, 60.0);
    let tools = vec![tool];
    assert_eq!(
        s.edit("engagement_percent", "51", &tools, 60.0),
        Err("Engagement is 5 to 50 %.".to_owned())
    );
    assert_eq!(
        s.edit("offset_mm", "\u{2212}1", &tools, 60.0)
            .unwrap()
            .pocket
            .offset
            .get(),
        -1.0
    );
    assert_eq!(
        s.edit("leave_mm", "1.1", &tools, 60.0),
        Err("Leave is 0 to 1.0 mm.".to_owned())
    );
    assert_eq!(
        s.edit("clearing", "plunge", &tools, 60.0)
            .unwrap()
            .pocket
            .clearing,
        Clearing::Plunge
    );
}

/// SPIKE (bkdk stage 2, K5): thread CPU time of today's write, of the program built and written,
/// and of the program built, written as canonical text, parsed and written, on the adaptive job.
/// Run in release: `cargo test --release -p curvyo-cnc-core --test all spike_cost -- --ignored
/// --nocapture`.
#[test]
#[ignore = "SPIKE timing: release only"]
fn spike_cost_adaptive() {
    use curvyo_cnc_core::{
        GcodeHeader, OutputFormat, StrategySource, ToolChange, build_job, canonical_config,
        to_program, write_gcode,
    };
    use machine_formats_core::{cnc, text};
    let op = golden_op(Clearing::Adaptive);
    let safe = Length::from_mm(5.0);
    let job = build_job(std::slice::from_ref(&op), Length::from_mm(H), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let lines = curvyo_library_core::ProgramLines::default();
    let header = GcodeHeader {
        page: "cnc_grbl_adaptive.nc",
        tool: &op.tool,
        safe,
        change: &change,
        program: &lines,
    };
    let format = OutputFormat::Grbl;
    let rpm = op.tool.rpm;
    let config = canonical_config(format, &header, StrategySource::Dialect);
    let today = || write_gcode(&job, &header, format, rpm);
    let typed = || {
        let c = to_program(&job, &header, rpm);
        cnc::write(&c.program, &c.tools, &config).unwrap().text
    };
    let via_text = || {
        let c = to_program(&job, &header, rpm);
        let t = text::write(&c.program).unwrap();
        let p = text::parse(&t).unwrap();
        cnc::write(&p.program, &c.tools, &config).unwrap().text
    };
    assert_eq!(today(), typed());
    assert_eq!(today(), via_text());
    let program = to_program(&job, &header, rpm).program;
    let written = text::write(&program).unwrap();
    let w = spike_cpu(|| text::write(&program).unwrap());
    let r = spike_cpu(|| {
        let _ = std::hint::black_box(text::parse(&written).unwrap());
        String::new()
    });
    let build = spike_cpu(|| {
        let _ = std::hint::black_box(to_program(&job, &header, rpm));
        String::new()
    });
    println!(
        "SPIKE cost adaptive parts: build {build:?}, text write {w:?}, parse {r:?}, text {} bytes",
        written.len()
    );
    let (a, b, c) = (spike_cpu(today), spike_cpu(typed), spike_cpu(via_text));
    println!(
        "SPIKE cost adaptive ({} moves, {} bytes): today {a:?}, typed {b:?} ({:.2}x), via text {c:?} ({:.2}x)",
        job.moves.len(),
        today().len(),
        b.as_secs_f64() / a.as_secs_f64(),
        c.as_secs_f64() / a.as_secs_f64()
    );
}

/// The least thread CPU time of one call of `work` over batches of at least 50 ms.
fn spike_cpu(work: impl Fn() -> String) -> std::time::Duration {
    let now = || {
        let t = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
        std::time::Duration::new(
            u64::try_from(t.tv_sec).unwrap(),
            u32::try_from(t.tv_nsec).unwrap(),
        )
    };
    let mut best = std::time::Duration::MAX;
    for _ in 0..5 {
        let start = now();
        let mut n = 0_u32;
        while now() - start < std::time::Duration::from_millis(50) {
            std::hint::black_box(work());
            n += 1;
        }
        best = best.min((now() - start) / n);
    }
    best
}
