//! Optimise on the Engrave operation (`specs/0174` slices 3 to 5, criteria 12 to 18, 20, 24): one
//! grid and one sweep across the objects with joined runs, the run-up overscan, Passes in the
//! plan, and the patch-sheet benchmark measured with the job analysis.

#![allow(
    clippy::unwrap_used,
    clippy::missing_panics_doc,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation
)]

mod job_fixtures;

use curvyo_laser_core::analysis::{Analysis, Limits, Segment, analyse, segments_of_job};
use curvyo_laser_core::job::{
    Built, Job, JobInput, LeafOutline, MoveKind, PlanCache, Timeline, build_job,
};
use curvyo_laser_core::operations::OperationKind;
use curvyo_laser_core::settings::{OperationOptions, Overscan};
use curvyo_laser_core::{Acceleration, FeedRate};
use job_fixtures::{Page, leaf, own, own_engrave, rect, rect_reversed, settings};
use serde_json::json;

use OperationKind::Engrave;

/// Bar widths and gaps of the patch sheet in mm: runs of 0.3 to 3 mm, gaps under 2 × 1.111 mm,
/// so today's leads reverse at every gap (the customer's statistics, `specs/0174` slice 5).
const WIDTHS: [f64; 7] = [0.3, 0.8, 1.5, 3.0, 0.5, 2.2, 1.1];
const GAPS: [f64; 4] = [0.6, 0.9, 0.5, 0.7];

/// One object of bars from `(x, y)`, 20 mm tall, and the bars' x ranges.
fn bars(x: f64, y: f64) -> (Vec<LeafOutline>, Vec<(f64, f64)>) {
    let mut at = x;
    let mut outlines = Vec::new();
    let mut ranges = Vec::new();
    for i in 0..12 {
        let w = WIDTHS[i % WIDTHS.len()];
        outlines.push(rect(at, y, w, 20.0));
        ranges.push((at, at + w));
        at += w + GAPS[i % GAPS.len()];
    }
    (outlines, ranges)
}

fn options(optimise: bool) -> OperationOptions {
    OperationOptions {
        optimise,
        ..OperationOptions::default()
    }
}

/// The machine of the benchmark: F20000 allowed, rapid 20040, the Ortur's 2000/1800 mm/s² or the
/// default with `ortur` false, laser mode on.
fn machine(page: &mut Page, ortur: bool) {
    let values = page.values();
    values.max_feed = FeedRate::new(22_000).unwrap();
    values.rapid_x = FeedRate::new(20_040);
    values.rapid_y = FeedRate::new(20_040);
    if ortur {
        values.acceleration_x = Acceleration::new(2_000);
        values.acceleration_y = Acceleration::new(1_800);
    }
    values.laser_mode = true;
}

/// The patch sheet: two bar objects 5 mm apart in one Engrave at F20000, Interval 0.1 mm, their Y
/// origins 0.037 and 0.014 mm off the 0.1 grid; with the bars' ranges and Y ranges.
fn patch_sheet(optimise: bool, ortur: bool, passes: u8) -> (JobInput, Vec<Object>) {
    sheet(options(optimise), ortur, passes)
}

/// The patch sheet with `options`.
fn sheet(options: OperationOptions, ortur: bool, passes: u8) -> (JobInput, Vec<Object>) {
    let mut page = Page::new();
    machine(&mut page, ortur);
    let (a, ra) = bars(50.0, 50.037);
    let end = ra.last().unwrap().1;
    let (b, rb) = bars(end + 5.0, 50.014);
    page.operation(
        Engrave,
        "Engrave 1",
        settings(
            Engrave,
            json!({"main": {"power_pct": 80, "speed_mm_min": 20000, "passes": passes, "interval_mm": 0.1}}),
        ),
        options,
        vec![leaf(a), leaf(b)],
    );
    let objects = vec![
        Object {
            bars: ra,
            y: (50.037, 70.037),
        },
        Object {
            bars: rb,
            y: (50.014, 70.014),
        },
    ];
    (page.input, objects)
}

struct Object {
    bars: Vec<(f64, f64)>,
    y: (f64, f64),
}

fn build(input: &JobInput) -> Built {
    build_job(input, &[], &mut PlanCache::default())
}

fn analysis(job: &Job) -> Analysis {
    analyse(
        &segments_of_job(job),
        0,
        Vec::new(),
        Limits::of_profile(&job.machine),
    )
}

/// Rapid moves along a row (no across step): a `G0` inside a scan line.
fn row_rapids(segments: &[Segment]) -> usize {
    segments
        .iter()
        .filter(|s| s.rapid && s.from.y == s.to.y && s.from.x != s.to.x)
        .count()
}

/// The burnt x intervals per row (page µm), from the burn moves.
fn burnt_rows(job: &Job) -> std::collections::BTreeMap<i64, Vec<(i64, i64)>> {
    let mut rows: std::collections::BTreeMap<i64, Vec<(i64, i64)>> =
        std::collections::BTreeMap::default();
    let mut at = job.home;
    for m in &job.moves {
        if matches!(m.kind, MoveKind::Burn { .. }) {
            assert_eq!(at.y, m.to.y, "a burn stays on its row");
            rows.entry(m.to.y)
                .or_default()
                .push((at.x.min(m.to.x), at.x.max(m.to.x)));
        }
        at = m.to;
    }
    rows
}

/// Criterion 14: every row inside an object burns exactly its bars, each point once.
fn assert_covered(job: &Job, objects: &[Object], passes: usize) {
    let rows = burnt_rows(job);
    let um = |mm: f64| (mm * 1000.0).round() as i64;
    for o in objects {
        let (left, right) = (um(o.bars[0].0) - 10, um(o.bars[o.bars.len() - 1].1) + 10);
        let expect: Vec<(i64, i64)> = o.bars.iter().map(|&(a, b)| (um(a), um(b))).collect();
        let mut burnt_rows = 0;
        for (&y, spans) in &rows {
            let mut got: Vec<(i64, i64)> = spans
                .iter()
                .copied()
                .filter(|s| left <= s.0 && s.1 <= right)
                .collect();
            if got.is_empty() {
                continue;
            }
            burnt_rows += 1;
            assert!(
                um(o.y.0) <= y && y <= um(o.y.1),
                "row {y} outside the object"
            );
            got.sort_unstable();
            let once: Vec<(i64, i64)> = got
                .chunks(passes)
                .map(|c| {
                    assert!(
                        c.iter().all(|s| *s == c[0]),
                        "row {y}: {c:?} not {passes} times"
                    );
                    c[0]
                })
                .collect();
            assert_eq!(once.len(), expect.len(), "row {y}");
            for (g, e) in once.iter().zip(&expect) {
                assert!(
                    (g.0 - e.0).abs() <= 10 && (g.1 - e.1).abs() <= 10,
                    "row {y}: {g:?} {e:?}"
                );
            }
        }
        assert_eq!(burnt_rows, 200, "20 mm at 0.1 mm");
    }
}

/// Criteria 12, 14 and 24: ON puts both objects on one grid with no reversal, no drift and no
/// `G0` inside a row, at least 80 % fewer reversals and 50 % less time than OFF; both cover each
/// bar once. Runs with the Ortur's accelerations and with the default 2000.
#[test]
fn the_patch_sheet_runs_in_one_calm_sweep_with_optimise_on() {
    for ortur in [true, false] {
        let (off_input, objects) = patch_sheet(false, ortur, 1);
        let (on_input, _) = patch_sheet(true, ortur, 1);
        let (off, on) = (build(&off_input).job, build(&on_input).job);
        assert_covered(&off, &objects, 1);
        assert_covered(&on, &objects, 1);
        let (a_off, a_on) = (analysis(&off), analysis(&on));
        let (s_off, s_on) = (a_off.scan.clone().unwrap(), a_on.scan.clone().unwrap());
        let (t_off, t_on) = (Timeline::of(&off).total_s(), Timeline::of(&on).total_s());
        let ratio = |a: &Analysis| (a.rapids.mm + a.leads.mm) / a.burning.mm;
        println!(
            "ortur {ortur}: reversals {} -> {}, row G0 {} -> {}, drifting {} -> {}, off pitch {} -> {}, \
             positions {} -> {}, non-burning {:.0} -> {:.0} mm, ratio {:.2} -> {:.2}, time {:.1} -> {:.1} s",
            s_off.reversals,
            s_on.reversals,
            row_rapids(&segments_of_job(&off)),
            row_rapids(&segments_of_job(&on)),
            s_off.drifting_lines,
            s_on.drifting_lines,
            s_off.off_pitch,
            s_on.off_pitch,
            s_off.distinct_positions,
            s_on.distinct_positions,
            a_off.rapids.mm + a_off.leads.mm,
            a_on.rapids.mm + a_on.leads.mm,
            ratio(&a_off),
            ratio(&a_on),
            t_off,
            t_on
        );
        // OFF shows the customer's pathology.
        assert!(s_off.reversals > 0 && s_off.distinct_positions > s_on.distinct_positions);
        // (a) at least 80 % fewer reversals inside scan lines.
        assert!(s_on.reversals * 5 <= s_off.reversals, "{s_on:?}");
        // (b) at least 50 % less estimated time.
        assert!(t_on * 2.0 <= t_off, "{t_on} vs {t_off}");
        // (c) no Y delta inside a scan line, no line off the pitch.
        assert_eq!((s_on.largest_delta_um, s_on.off_pitch), (0, 0));
        // (d) no G0 inside a scan line.
        assert_eq!(row_rapids(&segments_of_job(&on)), 0);
    }
}

/// Criterion 20 (Frage 556 B): with Optimise ON at F20000 and 2000 mm/s² each piece's run-in and
/// run-out is 10.00 mm in constant mode (M3) and today's 1.111 mm in dynamic mode (M4), 2.222 mm
/// at Overscanning 4 %; with OFF it stays 1.111 mm in both modes.
#[test]
fn the_overscan_follows_the_laser_mode_with_optimise_on() {
    let lead_lengths = |job: &Job| {
        let mut at = job.home;
        let mut out = Vec::new();
        for (i, m) in job.moves.iter().enumerate() {
            let before = i.checked_sub(1).map(|j| job.moves[j].kind);
            if matches!(m.kind, MoveKind::RunOut(_)) && before == Some(MoveKind::Travel) {
                out.push(at.distance_mm(m.to));
            }
            at = m.to;
        }
        out
    };
    let leads = |optimise: bool, laser_mode: bool, percent: u64| {
        let options = OperationOptions {
            overscan: Overscan::new(percent).unwrap(),
            ..options(optimise)
        };
        let (mut input, _) = sheet(options, false, 1);
        input.machine.values.laser_mode = laser_mode;
        let leads = lead_lengths(&build(&input).job);
        assert_ne!(leads.len(), 0);
        leads
    };
    let all = |leads: Vec<f64>, mm: f64| {
        assert!(
            leads.iter().all(|&l| (l - mm).abs() <= 0.001),
            "{mm}: {leads:?}"
        );
    };
    all(leads(true, false, 2), 10.0);
    all(leads(true, true, 2), 1.111);
    all(leads(true, true, 4), 2.222);
    all(leads(false, false, 2), 1.111);
    all(leads(false, true, 2), 1.111);
}

/// The estimates of an outer shape with a hole and an inner shape inside it in one Engrave, with
/// Optimise ON and OFF, at `speed`.
fn outer_and_inner(speed: u32, laser_mode: bool) -> (f64, f64) {
    let time = |optimise: bool| {
        let mut page = Page::new();
        machine(&mut page, true);
        page.values().laser_mode = laser_mode;
        page.operation(
            Engrave,
            "Engrave 1",
            own_engrave(Engrave, 50.0, speed, 0.1),
            options(optimise),
            vec![
                leaf(vec![
                    rect(50.0, 50.0, 40.0, 40.0),
                    rect_reversed(60.0, 60.0, 20.0, 20.0),
                ]),
                leaf(vec![rect(65.0, 65.0, 10.0, 10.0)]),
            ],
        );
        Timeline::of(&build(&page.input).job).total_s()
    };
    (time(true), time(false))
}

/// Criterion 15 on the patch sheet: the estimate with Optimise ON is lower or equal to OFF.
#[test]
fn the_patch_sheet_takes_no_longer_with_optimise_on() {
    let time = |optimise| Timeline::of(&build(&patch_sheet(optimise, true, 1).0).job).total_s();
    assert!(time(true) <= time(false));
}

/// The estimates of a solid fill without gaps (an outer 100 x 100 mm and an inner 40 x 40 mm
/// shape, Interval 0.1 mm, F20000) with Optimise ON and OFF.
fn solid_fill(laser_mode: bool) -> (f64, f64) {
    let time = |optimise: bool| {
        let mut page = Page::new();
        machine(&mut page, true);
        page.values().laser_mode = laser_mode;
        page.operation(
            Engrave,
            "Engrave 1",
            own_engrave(Engrave, 50.0, 20_000, 0.1),
            options(optimise),
            vec![
                leaf(vec![rect(0.0, 0.0, 100.0, 100.0)]),
                leaf(vec![rect(30.0, 30.0, 40.0, 40.0)]),
            ],
        );
        Timeline::of(&build(&page.input).job).total_s()
    };
    (time(true), time(false))
}

/// Criterion 15 (Frage 556 B) in dynamic mode (M4): an outer and an inner shape and a solid fill
/// take no longer with Optimise ON (solid fill F20000: ON 592.0 s, OFF 592.0 s).
#[test]
fn an_outer_and_an_inner_shape_take_no_longer_with_optimise_on() {
    assert_on_not_slower(true);
}

/// Criterion 15 in constant mode (M3): the 10 mm run-up of criterion 20 without joins makes ON
/// slower on rows without a gap (F20000: ON 311.9 s, OFF 217.8 s; solid fill: ON 846.3 s, OFF
/// 676.8 s). Reported to the lead (criterion 15 against criterion 20 in M3); run with `--ignored`.
#[test]
#[ignore = "specs/0174 criterion 15 in M3 contradicts criterion 20's run-up in M3: reported"]
fn an_outer_and_an_inner_shape_take_no_longer_with_optimise_on_in_constant_mode() {
    assert_on_not_slower(false);
}

fn assert_on_not_slower(laser_mode: bool) {
    let mode = if laser_mode { "M4" } else { "M3" };
    for speed in [20_000, 6_000, 1_000] {
        let (on, off) = outer_and_inner(speed, laser_mode);
        println!("{mode} F{speed}: ON {on:.2} s, OFF {off:.2} s");
        assert!(on <= off, "{mode} F{speed}: {on} > {off}");
    }
    let (on, off) = solid_fill(laser_mode);
    println!("{mode} solid fill: ON {on:.2} s, OFF {off:.2} s");
    assert!(on <= off, "{mode} solid fill: {on} > {off}");
}

/// Criteria 16 to 18: Passes 3 runs every burn three times. OFF: each object three times in a
/// row, identical; ON: every span exactly three times in the optimiser's order.
#[test]
fn passes_run_every_path_n_times() {
    for optimise in [false, true] {
        let (input, objects) = patch_sheet(optimise, true, 3);
        let built = build(&input);
        assert_covered(&built.job, &objects, 3);
        if !optimise {
            let plan = built.plans[0].as_ref().unwrap();
            let paths = &plan.runs[0].paths;
            let objects: Vec<_> = paths.chunk_by(|a, b| a.node == b.node).collect();
            assert_eq!(objects.len(), 2, "each object's three passes in a row");
            for object in objects {
                let third = object.len() / 3;
                assert_eq!(object[..third], object[third..2 * third]);
                assert_eq!(object[..third], object[2 * third..]);
            }
        }
    }
}

/// J9: the plan follows a Passes edit (Passes are in the plan of the Engrave kinds).
#[test]
fn a_passes_edit_re_plans_the_block() {
    let mut cache = PlanCache::default();
    let (one, _) = patch_sheet(true, true, 1);
    let (three, _) = patch_sheet(true, true, 3);
    let a = build_job(&one, &[], &mut cache).plans[0].clone().unwrap();
    let b = build_job(&three, &[], &mut cache).plans[0].clone().unwrap();
    assert_eq!(b.runs[0].paths.len(), 3 * a.runs[0].paths.len());
}

/// Criterion 13: a Cut keeps its order and passes whatever the Engrave's Optimise; the moves of a
/// Cut with Passes 2 repeat the run (pass-major).
#[test]
fn a_cut_keeps_today_s_pass_major_order() {
    let mut page = Page::new();
    page.operation(
        OperationKind::Cut,
        "Cut 1",
        own(OperationKind::Cut, 90.0, 300, 2),
        OperationOptions::default(),
        vec![
            leaf(vec![rect(10.0, 10.0, 10.0, 10.0)]),
            leaf(vec![rect(30.0, 10.0, 10.0, 10.0)]),
        ],
    );
    let built = build(&page.input);
    let run = &built.plans[0].as_ref().unwrap().runs[0];
    assert!(!run.passes_planned);
    assert_eq!(run.paths.len(), 2);
    let nodes: Vec<_> = built
        .job
        .moves
        .iter()
        .filter_map(|m| match m.kind {
            MoveKind::Burn { node, .. } => Some(node),
            _ => None,
        })
        .collect::<Vec<_>>()
        .chunk_by(|a, b| a == b)
        .map(|c| c[0])
        .collect();
    assert_eq!(nodes.len(), 4);
    assert_eq!((nodes[0], nodes[1]), (nodes[2], nodes[3]));
}

/// Criterion 11, J4: an Engrave of an older file (format 44, before the key) reads Optimise ON,
/// and its stored map is the same when written back.
#[test]
fn an_older_document_reads_optimise_on() {
    use curvyo_laser_core::operations::KindRead;
    use curvyo_laser_core::settings::read_options;
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-document-core/tests/fixtures/operation_tools_v44.curvyo");
    let d = curvyo_document_core::unpack(5, &std::fs::read(path).unwrap()).unwrap();
    let ops = d.operations(d.manufacturings()[0].id).unwrap();
    let op = &ops[0];
    let kind = KindRead::of(op.kind.as_deref()).known().unwrap();
    assert_eq!(kind, Engrave);
    let options = read_options(op.options.as_ref(), kind).unwrap();
    assert!(options.optimise);
    assert_eq!(&options.to_value(kind), op.options.as_ref().unwrap());
}
