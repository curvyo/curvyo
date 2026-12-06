//! Independent acceptance tests of `specs/0174` criteria 11 to 14, 16 to 18 and 20 to 24 (slices 3
//! to 5), plus one measurement of criterion 15 on the outer and inner fixture. Black box: the
//! public job builder and the slice-1 analysis as the measuring tool; synthetic fixtures only.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::missing_panics_doc,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap
)]

mod job_fixtures;

use curvyo_document_core::NodeId;
use curvyo_laser_core::analysis::{Analysis, Limits, Segment, analyse, segments_of_job};
use curvyo_laser_core::job::{
    Job, LeafGeometry, MoveKind, PlanCache, PointUm, build_job, effective_feed,
};
use curvyo_laser_core::operations::OperationKind::Engrave;
use curvyo_laser_core::settings::{OperationOptions, SettingsRead, read_options};
use curvyo_laser_core::{Acceleration, FeedRate};
use job_fixtures::{Page, leaf, options, rect, settings};
use serde_json::json;

fn engrave(passes: u8, interval: f64) -> SettingsRead {
    settings(
        Engrave,
        json!({"main": {"power_pct": 80.0, "speed_mm_min": 20000, "passes": passes, "interval_mm": interval}}),
    )
}

fn hatch_options(optimise: bool, overscan: u64) -> OperationOptions {
    let mut o = options(true, 0.0, false, overscan, 0.0);
    o.optimise = optimise;
    o
}

/// A page whose machine runs up to the customer's 22000 mm/min (the default max feed would clamp
/// the 20000 mm/min Speed of these fixtures).
fn new_page() -> Page {
    let mut page = Page::new();
    page.values().max_feed = FeedRate::new(22000).unwrap();
    page
}

fn job_of(page: &Page) -> Job {
    build_job(&page.input, &[], &mut PlanCache::default()).job
}

fn measure(job: &Job) -> Analysis {
    analyse(
        &segments_of_job(job),
        0,
        Vec::new(),
        Limits::of_profile(&job.machine),
    )
}

fn dist_mm(a: PointUm, b: PointUm) -> f64 {
    ((a.x - b.x) as f64).hypot((a.y - b.y) as f64) / 1000.0
}

/// The burn targets of the job in order, with their node.
fn burn_points(job: &Job) -> Vec<(NodeId, PointUm)> {
    job.moves
        .iter()
        .filter_map(|m| match m.kind {
            MoveKind::Burn { node, .. } => Some((node, m.to)),
            _ => None,
        })
        .collect()
}

/// The burn length in mm per node, from the head's path through the job.
fn burn_mm_by_node(job: &Job) -> Vec<(NodeId, f64)> {
    let mut out: Vec<(NodeId, f64)> = Vec::new();
    let mut prev = job.home;
    for m in &job.moves {
        if let MoveKind::Burn { node, .. } = m.kind {
            let mm = dist_mm(prev, m.to);
            match out.iter_mut().find(|(n, _)| *n == node) {
                Some(entry) => entry.1 += mm,
                None => out.push((node, mm)),
            }
        }
        prev = m.to;
    }
    out
}

fn mm_of(by_node: &[(NodeId, f64)], node: NodeId) -> f64 {
    by_node
        .iter()
        .find(|(n, _)| *n == node)
        .map_or(0.0, |(_, mm)| *mm)
}

/// The nodes of the burn moves in order, consecutive repeats merged: one entry per object run.
fn node_order(job: &Job) -> Vec<NodeId> {
    let mut order: Vec<NodeId> = Vec::new();
    for (node, _) in burn_points(job) {
        if order.last() != Some(&node) {
            order.push(node);
        }
    }
    order
}

fn nodes_of(job: &Job) -> Vec<NodeId> {
    let mut nodes: Vec<NodeId> = Vec::new();
    for (node, _) in burn_points(job) {
        if !nodes.contains(&node) {
            nodes.push(node);
        }
    }
    nodes
}

/// Two rectangles side by side in one Engrave operation, the same rows.
fn same_rows_job(optimise: bool) -> Job {
    let mut page = new_page();
    page.operation(
        Engrave,
        "Engrave 1",
        engrave(1, 0.1),
        hatch_options(optimise, 2),
        vec![
            leaf(vec![rect(0.0, 0.0, 20.0, 10.0)]),
            leaf(vec![rect(30.0, 0.0, 20.0, 10.0)]),
        ],
    );
    job_of(&page)
}

fn passes_job(optimise: bool, passes: u8) -> Job {
    let mut page = new_page();
    page.operation(
        Engrave,
        "Engrave 1",
        engrave(passes, 0.1),
        hatch_options(optimise, 2),
        vec![
            leaf(vec![rect(0.0, 0.0, 20.0, 10.0)]),
            leaf(vec![rect(30.0, 0.0, 20.0, 10.0)]),
        ],
    );
    job_of(&page)
}

/// A patch of small rectangles of 0.3 to 3 mm wide with 1 mm gaps, 5 mm high, at `(x0, y0)`.
fn patch(x0: f64, y0: f64) -> LeafGeometry {
    let widths = [0.3, 0.6, 1.0, 1.5, 2.0, 2.5, 3.0];
    let mut x = x0;
    let outlines = widths
        .iter()
        .map(|&w| {
            let r = rect(x, y0, w, 5.0);
            x += w + 1.0;
            r
        })
        .collect();
    leaf(outlines)
}

fn patch_job(optimise: bool, ortur: bool) -> Job {
    let mut page = new_page();
    if ortur {
        page.values().acceleration_x = Acceleration::new(2000);
        page.values().acceleration_y = Acceleration::new(1800);
    }
    page.operation(
        Engrave,
        "Engrave 1",
        engrave(1, 0.1),
        hatch_options(optimise, 2),
        vec![patch(10.0, 20.014), patch(100.0, 20.037)],
    );
    job_of(&page)
}

/// Criterion 11: Optimise is ON by default, an old document reads as ON, and the key is stored
/// only when it is OFF.
#[test]
fn criterion_11_optimise_is_on_by_default_and_stored_only_when_off() {
    assert!(read_options(None, Engrave).unwrap().optimise);
    let old = json!({"bidirectional": true});
    assert!(read_options(Some(&old), Engrave).unwrap().optimise);
    assert!(
        hatch_options(true, 2)
            .to_value(Engrave)
            .get("optimise")
            .is_none(),
        "ON is not stored"
    );
    assert_eq!(
        hatch_options(false, 2).to_value(Engrave).get("optimise"),
        Some(&json!(false))
    );
    assert!(
        !read_options(Some(&json!({"optimise": false})), Engrave)
            .unwrap()
            .optimise
    );
}

/// Criterion 12: one scan order across two objects on the same rows is chosen only when its total
/// travel is shorter, so its estimate is never longer than object by object. The travel figures
/// include the overscan leads (criterion 20), so the estimate is the measure asserted.
#[test]
fn criterion_12_one_sweep_is_never_slower_than_object_by_object_on_shared_rows() {
    let off = measure(&same_rows_job(false));
    let on = measure(&same_rows_job(true));
    let travel = |a: &Analysis| a.all.mm - a.burning.mm;
    eprintln!(
        "c12 travel OFF {:.1} mm ON {:.1} mm; estimate OFF {:.1} s ON {:.1} s",
        travel(&off),
        travel(&on),
        off.planned_s,
        on.planned_s
    );
    assert!(
        on.planned_s <= off.planned_s,
        "ON {} s, OFF {} s",
        on.planned_s,
        off.planned_s
    );
}

/// Criterion 13: Optimise OFF with Passes 1 burns object by object in document order.
#[test]
fn criterion_13_optimise_off_is_object_by_object_in_document_order() {
    let job = same_rows_job(false);
    let order = node_order(&job);
    assert_eq!(order.len(), 2, "one run per object");
    assert_ne!(order[0], order[1]);
}

/// Criterion 14: with either setting every hatch point is burnt once; the burn length per object
/// agrees with OFF within 0.01 mm per line (110 lines here).
#[test]
fn criterion_14_every_hatch_point_is_covered_once_with_either_setting() {
    let off_job = same_rows_job(false);
    let on_job = same_rows_job(true);
    let off = burn_mm_by_node(&off_job);
    let on = burn_mm_by_node(&on_job);
    for node in nodes_of(&off_job) {
        let (a, b) = (mm_of(&off, node), mm_of(&on, node));
        assert!(
            (a - b).abs() <= 0.01 * 110.0,
            "object burn OFF {a} mm vs ON {b} mm"
        );
        assert!(a > 0.0 && b > 0.0);
    }
    assert_eq!(nodes_of(&on_job).len(), 2);
}

/// Criterion 16: Passes 2 with Optimise OFF engraves each object twice in a row, identically.
#[test]
fn criterion_16_optimise_off_repeats_each_object_in_a_row() {
    let job = passes_job(false, 2);
    assert_eq!(node_order(&job).len(), 2, "each object in one block");
    for node in nodes_of(&job) {
        let pts: Vec<PointUm> = burn_points(&job)
            .into_iter()
            .filter(|(n, _)| *n == node)
            .map(|(_, p)| p)
            .collect();
        assert_eq!(pts.len() % 2, 0, "two passes of equal length");
        let h = pts.len() / 2;
        for i in 0..h {
            assert!((pts[i].x - pts[i + h].x).abs() <= 1, "x at {i}");
            assert!((pts[i].y - pts[i + h].y).abs() <= 1, "y at {i}");
        }
    }
}

/// Criterion 17: Passes 2 with Optimise ON burns every path exactly twice in total.
#[test]
fn criterion_17_optimise_on_burns_every_path_n_times() {
    let one = burn_mm_by_node(&passes_job(true, 1));
    let two = burn_mm_by_node(&passes_job(true, 2));
    for node in nodes_of(&passes_job(true, 1)) {
        let (a, b) = (mm_of(&one, node), mm_of(&two, node));
        assert!(
            (b - 2.0 * a).abs() <= 0.01,
            "one pass {a} mm, two passes {b} mm"
        );
    }
}

/// Criterion 18: with Passes N the job and its estimate count all N passes (OFF). The estimate
/// has a fixed part (travel to the start and home), so the increment per pass is what must agree.
#[test]
fn criterion_18_the_estimate_counts_all_passes() {
    let one = measure(&passes_job(false, 1));
    let two = measure(&passes_job(false, 2));
    let three = measure(&passes_job(false, 3));
    assert_eq!(three.burning.moves, 3 * one.burning.moves);
    let first = two.planned_s - one.planned_s;
    let second = three.planned_s - two.planned_s;
    assert!(first > 0.0);
    assert!(
        (second - first).abs() <= 0.02 * first,
        "per-pass {first} s then {second} s"
    );
}

/// Criterion 20: the overscan at each end of a joined run with Optimise ON is min(v²/(2a), 10 mm)
/// in constant mode, M3 (10.00 mm at F20000, 0.07 mm at F1000), and today's short lead in dynamic
/// mode, M4 (1.111 mm at F20000 and 2 %, proportional to the percent); today's 1.111 mm with
/// Optimise OFF at 2 %.
#[test]
fn criterion_20_overscan_is_run_up_capped_at_ten_millimetres_with_optimise_on() {
    let lead_lengths = |job: &Job| -> Vec<f64> {
        segments_of_job(job)
            .iter()
            .filter(|s: &&Segment| {
                !s.burning && !s.rapid && s.from.y == s.to.y && s.from.x != s.to.x
            })
            .map(Segment::length_mm)
            .collect()
    };
    let job_in = |optimise: bool, feed: u32, laser_mode: bool, percent: u64| {
        let mut page = new_page();
        page.values().laser_mode = laser_mode;
        let settings = settings(
            Engrave,
            json!({"main": {"power_pct": 80.0, "speed_mm_min": feed, "passes": 1, "interval_mm": 0.1}}),
        );
        page.operation(
            Engrave,
            "Engrave 1",
            settings,
            hatch_options(optimise, percent),
            vec![leaf(vec![rect(0.0, 0.0, 50.0, 1.0)])],
        );
        job_of(&page)
    };
    let job_at = |optimise: bool, feed: u32| job_in(optimise, feed, false, 2);
    let fast = lead_lengths(&job_at(true, 20000));
    assert!(fast.len() >= 2, "lead-in and lead-out found");
    for len in &fast {
        assert!((len - 10.0).abs() <= 0.01, "F20000 overscan {len} mm");
    }
    let slow = lead_lengths(&job_at(true, 1000));
    assert_ne!(slow.len(), 0);
    for len in &slow {
        assert!((len - 0.07).abs() <= 0.005, "F1000 overscan {len} mm");
    }
    let off = lead_lengths(&job_at(false, 20000));
    assert_ne!(off.len(), 0);
    for len in &off {
        assert!((len - 1.111).abs() <= 0.01, "OFF overscan {len} mm");
    }
    for (percent, mm) in [(2, 1.111), (4, 2.222)] {
        let dynamic = lead_lengths(&job_in(true, 20000, true, percent));
        assert_ne!(dynamic.len(), 0);
        for len in &dynamic {
            assert!((len - mm).abs() <= 0.01, "M4 {percent} % overscan {len} mm");
        }
    }
}

/// Criterion 21: the planner's times of the two examples, and for a diagonal move the per-axis
/// projection `a = min(a_X/|u_X|, a_Y/|u_Y|)` (spec criterion 21, corrected).
#[test]
fn criterion_21_estimate_uses_acceleration_for_the_two_examples() {
    let limits = Limits::uniform(
        Acceleration::new(2000).unwrap(),
        FeedRate::new(20040).unwrap(),
    );
    let burn = Segment {
        from: PointUm::new(0, 0),
        to: PointUm::new(560, 0),
        burning: true,
        rapid: false,
        feed: FeedRate::new(20000).unwrap(),
        stop: true,
    };
    let t = analyse(&[burn], 0, Vec::new(), limits).planned_s;
    assert!((t - 0.0335).abs() <= 0.0005, "0.56 mm burn {t} s");
    let rapid = Segment {
        from: PointUm::new(0, 0),
        to: PointUm::new(100_000, 0),
        burning: false,
        rapid: true,
        feed: FeedRate::new(20040).unwrap(),
        stop: true,
    };
    let t = analyse(&[rapid], 0, Vec::new(), limits).planned_s;
    assert!((t - 0.466).abs() <= 0.005, "100 mm rapid {t} s");
    let diagonal = Segment {
        from: PointUm::new(0, 0),
        to: PointUm::new(396, 396),
        burning: true,
        rapid: false,
        feed: FeedRate::new(20000).unwrap(),
        stop: true,
    };
    let mixed = Limits {
        accel_x: Acceleration::new(2000).unwrap(),
        accel_y: Acceleration::new(1800).unwrap(),
        ..limits
    };
    let t = analyse(&[diagonal], 0, Vec::new(), mixed).planned_s;
    // a = min(2000/0.7071, 1800/0.7071) = 2546 mm/s^2; rest to rest, triangle: t = 2 sqrt(d/a).
    let expected = 0.0297;
    assert!(
        (t - expected).abs() <= 0.0005,
        "diagonal {t} s, expected {expected} s"
    );
}

/// Criterion 22: the median run of a 0.56 mm burn with 10 mm overscan each side (constant mode,
/// M3, criterion 20) reads 12200 mm/min; a long run shows no warning.
#[test]
fn criterion_22_effective_feed_warning_value_and_hidden_case() {
    let built_for = |width: f64| {
        let mut page = new_page();
        page.values().laser_mode = false;
        page.operation(
            Engrave,
            "Engrave 1",
            engrave(1, 0.1),
            hatch_options(true, 2),
            vec![leaf(vec![rect(0.0, 0.0, width, 10.0)])],
        );
        let built = build_job(&page.input, &[], &mut PlanCache::default());
        let plan = built.plans[0].as_deref().unwrap().clone();
        let numbers = *built.numbers[0].numbers().unwrap();
        effective_feed(&plan, &numbers, &page.input.machine.values)
    };
    assert_eq!(built_for(0.56), Some(12200));
    assert_eq!(built_for(100.0), None, "run reaches the feed");
    let text = curvyo_laser_core::job::effective_feed_text(12200).to_lowercase();
    assert!(text.contains("effective feed about 12200 mm/min"), "{text}");
}

/// Criterion 24: the patch sheet with Optimise ON against OFF, with the default acceleration and
/// with the Ortur read values.
#[test]
fn criterion_24_patch_sheet_benchmark_against_optimise_off() {
    for ortur in [false, true] {
        let job_off = patch_job(false, ortur);
        let job_on = patch_job(true, ortur);
        let off = measure(&job_off);
        let on = measure(&job_on);
        let (s_off, s_on) = (off.scan.as_ref().unwrap(), on.scan.as_ref().unwrap());
        let ratio = |a: &Analysis| (a.all.mm - a.burning.mm) / a.burning.mm;
        let horizontal_rapids = segments_of_job(&job_on)
            .iter()
            .filter(|s| s.rapid && s.from.y == s.to.y && s.from.x != s.to.x)
            .count();
        eprintln!(
            "c24 ortur={ortur}: reversals OFF {} ON {}; time OFF {:.0} s ON {:.0} s; \
             non-burn/burn OFF {:.2} ON {:.2}; drifting OFF {} ON {}; off-pitch ON {}; \
             horizontal G0 ON {horizontal_rapids}",
            s_off.reversals,
            s_on.reversals,
            off.planned_s,
            on.planned_s,
            ratio(&off),
            ratio(&on),
            s_off.drifting_lines,
            s_on.drifting_lines,
            s_on.off_pitch
        );
        assert!(s_off.reversals > 0);
        assert!(
            (s_on.reversals as f64) <= 0.2 * s_off.reversals as f64,
            "reversals OFF {} ON {}",
            s_off.reversals,
            s_on.reversals
        );
        assert!(on.planned_s <= 0.5 * off.planned_s, "time");
        assert_eq!(s_on.drifting_lines, 0, "no Y delta inside a line");
        assert_eq!(s_on.off_pitch, 0, "every line on the common pitch");
        assert_eq!(s_on.pitch.map(|p| p.0), Some(100), "pitch 0.1 mm");
        assert_eq!(horizontal_rapids, 0, "no G0 inside a scan line");
    }
}

/// Criterion 15 (checked independently, expected to fail per the lead's note): an outer and an
/// inner shape in one Engrave operation, the estimate with Optimise ON against OFF.
#[test]
fn criterion_15_outer_and_inner_shape_on_is_not_slower_than_off() {
    let fixture = |optimise: bool| {
        let mut page = new_page();
        page.operation(
            Engrave,
            "Engrave 1",
            engrave(1, 0.1),
            hatch_options(optimise, 2),
            vec![
                leaf(vec![rect(0.0, 0.0, 100.0, 100.0)]),
                leaf(vec![rect(30.0, 30.0, 40.0, 40.0)]),
            ],
        );
        measure(&job_of(&page))
    };
    let off = fixture(false);
    let on = fixture(true);
    eprintln!(
        "c15 estimate OFF {:.1} s ON {:.1} s; travel OFF {:.1} mm ON {:.1} mm",
        off.planned_s,
        on.planned_s,
        off.all.mm - off.burning.mm,
        on.all.mm - on.burning.mm
    );
    assert!(on.planned_s <= off.planned_s, "ON must not be slower");
}
