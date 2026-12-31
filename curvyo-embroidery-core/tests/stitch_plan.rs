//! The stitch plan of `specs/0160-embroidery` criteria 7 to 10, 15 in the DST frame (0.1 mm from
//! the work-area centre, Y up): running stitch, tatami fill and satin through the port, ties, trims,
//! jumps, colour changes and the end.

#![allow(
    clippy::unwrap_used,
    clippy::missing_panics_doc,
    clippy::items_after_statements,
    clippy::type_complexity,
    missing_docs
)]

use curvyo_document_core::{Point, Vec2};
use curvyo_embroidery_core::{
    DST_MAX_STITCH, EmbroiderySettings, ItemOutline, Mm, OpKind, PlanItem, PlanOperation,
    StitchKind, StitchPlan, ThreadColour, build_plan, edit_setting,
};

const CENTRE: Point = Point { x: 95.0, y: 145.0 };

fn line(points: &[(f64, f64)], closed: bool) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed,
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    line(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], true)
}

fn item(outlines: Vec<ItemOutline>, stroke: f64) -> PlanItem {
    PlanItem {
        outlines,
        stroke_width: Mm::new(stroke).unwrap(),
        width_points: Vec::new(),
        stacking: 0,
        guide: None,
        centre: None,
        sewing: curvyo_embroidery_core::ItemSewing::default(),
        lettering: None,
    }
}

fn op(kind: OpKind, thread: u32, items: Vec<PlanItem>) -> PlanOperation {
    PlanOperation {
        kind,
        settings: EmbroiderySettings::default(),
        thread: ThreadColour::parse(&format!("#{thread:06X}")).unwrap(),
        items,
        sewing: curvyo_embroidery_core::SewingOrder::default(),
        pattern: curvyo_embroidery_core::PatternInput::default(),
    }
}

fn plan(ops: &[PlanOperation]) -> StitchPlan {
    build_plan(
        ops,
        CENTRE,
        DST_MAX_STITCH,
        curvyo_embroidery_core::TRIM_ABOVE,
    )
}

/// The needle points of block `b` without its ties (3 lock points each end beyond the run).
fn needles(plan: &StitchPlan, b: usize) -> Vec<(i32, i32)> {
    plan.stitches[plan.blocks[b].stitches.clone()]
        .iter()
        .filter(|s| s.kind == StitchKind::Normal)
        .map(|s| (s.at.x.get(), s.at.y.get()))
        .collect()
}

#[test]
fn criterion_7_a_100_mm_line_gives_41_needle_points_2_5_mm_apart() {
    let p = plan(&[op(
        OpKind::Running,
        0x00C8_102E,
        vec![item(
            vec![line(&[(45.0, 145.0), (145.0, 145.0)], false)],
            0.3,
        )],
    )]);
    let points = needles(&p, 0);
    // The tie-in ends on the run's first point; the tie-off adds four points after its last.
    let run = &points[4..points.len() - 4];
    assert_eq!(run.len(), 41, "criterion 7");
    assert_eq!(run[0], (-500, 0));
    assert_eq!(run[40], (500, 0));
    for pair in run.windows(2) {
        assert!((pair[1].0 - pair[0].0 - 25).abs() <= 1, "{pair:?}");
    }
    assert_eq!(
        &points[..5],
        [(-500, 0), (-493, 0), (-485, 0), (-493, 0), (-500, 0)],
        "Ink/Stitch's half stitch: 0.75, 1.5, 0.75 mm and home"
    );
}

#[test]
fn criterion_8_a_tatami_rectangle_stays_inside_with_short_stitches() {
    let p = plan(&[op(
        OpKind::Tatami,
        0x0030_60A0,
        vec![item(vec![rect(70.0, 130.0, 50.0, 30.0)], 0.3)],
    )]);
    let points = needles(&p, 0);
    assert!(points.len() > 1_000);
    for &(x, y) in &points {
        assert!(
            (-251..=251).contains(&x) && (-151..=151).contains(&y),
            "{x} {y}"
        );
    }
    for pair in points.windows(2) {
        let d = libm::hypot(
            f64::from(pair[1].0 - pair[0].0),
            f64::from(pair[1].1 - pair[0].1),
        );
        assert!(d <= 31.5, "criterion 8: {d}");
    }
}

#[test]
fn criterion_9_satin_alternates_1_5_mm_each_side_and_a_narrow_one_runs() {
    let satin = item(vec![line(&[(75.0, 145.0), (115.0, 145.0)], false)], 3.0);
    let p = plan(&[op(OpKind::Satin, 0x0000_0000, vec![satin])]);
    let points = needles(&p, 0);
    let column: Vec<_> = points.iter().filter(|p| p.1.abs() == 15).collect();
    assert!(column.len() >= 200, "{}", column.len());
    assert_eq!(p.narrow, [0]);
    let narrow = item(vec![line(&[(75.0, 145.0), (115.0, 145.0)], false)], 0.3);
    let p = plan(&[op(OpKind::Satin, 0x0000_0000, vec![narrow])]);
    assert_eq!(p.narrow, [1], "criterion 9: runs as running stitch");
    assert!(needles(&p, 0).iter().all(|p| p.1 == 0));
}

#[test]
fn criterion_10_trims_jumps_colour_changes_and_the_end() {
    let near = |x| item(vec![line(&[(x, 145.0), (x + 10.0, 145.0)], false)], 0.3);
    let p = plan(&[
        op(
            OpKind::Running,
            0x00C8_102E,
            vec![near(80.0), near(93.0), near(106.0)],
        ),
        op(OpKind::Running, 0x0030_60A0, vec![near(120.0)]),
    ]);
    let kinds: Vec<StitchKind> = p
        .stitches
        .iter()
        .map(|s| s.kind)
        .filter(|k| *k != StitchKind::Normal)
        .collect();
    use StitchKind::{ColourChange, End, Jump, Trim};
    // From the centre (x 95) the nearest start is 93; from 103 the line at 106 (3 mm, a jump);
    // from 116 back to 80 (36 mm, a trim); then the blue line after a colour change.
    assert_eq!(kinds.first(), Some(&Jump));
    assert_eq!(kinds.last(), Some(&End));
    assert_eq!(kinds.iter().filter(|k| **k == ColourChange).count(), 1);
    assert_eq!(kinds.iter().filter(|k| **k == Trim).count(), 1);
    assert_eq!(p.blocks.len(), 4);
    let order: Vec<usize> = p.blocks.iter().map(|b| b.item).collect();
    assert_eq!(order, [1, 2, 0, 0], "nearest next");
    let jumps_between = kinds.iter().filter(|k| **k == Jump).count();
    assert!(jumps_between >= 4, "{kinds:?}");
}

#[test]
fn criterion_6_triple_stitch_runs_forward_back_forward() {
    let mut s = op(
        OpKind::Running,
        0x00C8_102E,
        vec![item(
            vec![line(&[(85.0, 145.0), (105.0, 145.0)], false)],
            0.3,
        )],
    );
    s.settings = edit_setting(OpKind::Running, s.settings, "repeats", "3").unwrap();
    let points = needles(&plan(&[s]), 0);
    let at_end = points.iter().filter(|p| p.0 == 100).count();
    assert!(at_end >= 2, "turns at the far end: {points:?}");
    assert_eq!(
        points.iter().filter(|p| p.0 == -100).count(),
        3,
        "start, turn, tie"
    );
}

/// Slice 3 (criteria 35 to 37, 41): Bean, Manual and Zigzag at their defaults.
fn with(kind: OpKind, key: &str, text: &str, items: Vec<PlanItem>) -> PlanOperation {
    let mut o = op(kind, 0x00C8_102E, items);
    if !key.is_empty() {
        o.settings = edit_setting(kind, o.settings, key, text).unwrap();
    }
    o
}

#[test]
fn criterion_35_a_bean_line_sews_every_stitch_three_times() {
    let l = || item(vec![line(&[(45.0, 145.0), (145.0, 145.0)], false)], 0.3);
    let p = plan(&[with(OpKind::Bean, "", "", vec![l()])]);
    let points = needles(&p, 0);
    let run = &points[4..points.len() - 4];
    assert_eq!(
        run.len(),
        121,
        "40 stitches, each forward, back and forward"
    );
    for k in 0..40 {
        let (a, b) = (run[3 * k], run[3 * k + 1]);
        assert_eq!((run[3 * k + 2], run[3 * k + 3]), (a, b), "stitch {k}");
        assert!((b.0 - a.0 - 25).abs() <= 1);
    }
    let twice = plan(&[with(OpKind::Bean, "repeats", "2", vec![l()])]);
    let points = needles(&twice, 0);
    assert_eq!(points.len() - 8, 201, "Repeats 2");
    // Criterion 41: 80 stitches and 200 mm of thread more than the running stitch of the line.
    let speed = curvyo_embroidery_core::StitchesPerMin::new(600).unwrap();
    let bean = curvyo_embroidery_core::summarise(&p.stitches, speed);
    let running = curvyo_embroidery_core::summarise(
        &plan(&[with(OpKind::Running, "", "", vec![l()])]).stitches,
        speed,
    );
    assert_eq!(bean.stitches - running.stitches, 80);
    assert!((bean.thread_mm - running.thread_mm - 200.0).abs() < 0.5);
}

#[test]
fn criterion_36_a_manual_path_puts_the_needle_at_its_nodes_only() {
    let zigzag = line(
        &[
            (75.0, 145.0),
            (80.0, 140.0),
            (85.0, 150.0),
            (90.0, 140.0),
            (95.0, 145.0),
        ],
        false,
    );
    let p = plan(&[with(OpKind::Manual, "", "", vec![item(vec![zigzag], 0.3)])]);
    assert_eq!(
        needles(&p, 0),
        [(-200, 0), (-150, 50), (-100, -50), (-50, 50), (0, 0)],
        "no ties, nothing between"
    );
    let long = line(&[(65.0, 145.0), (95.0, 145.0)], false);
    let p = plan(&[with(OpKind::Manual, "", "", vec![item(vec![long], 0.3)])]);
    assert_eq!(
        needles(&p, 0),
        [(-300, 0), (-200, 0), (-100, 0), (0, 0)],
        "3 stitches of 10 mm"
    );
}

#[test]
fn criterion_37_a_zigzag_line_alternates_1_mm_left_and_right() {
    let l = item(vec![line(&[(75.0, 145.0), (115.0, 145.0)], false)], 0.3);
    let p = plan(&[with(OpKind::Zigzag, "", "", vec![l])]);
    let points = needles(&p, 0);
    let run = &points[4..points.len() - 4];
    assert_eq!(run.len(), 41, "criterion 37");
    for (k, &(x, y)) in run.iter().enumerate() {
        let k = i32::try_from(k).unwrap();
        assert_eq!(x, -200 + 10 * k, "1 mm apart along the line");
        assert_eq!(
            y,
            if k % 2 == 0 { 10 } else { -10 },
            "1 mm left, then right"
        );
    }
}

/// Slice 4 (criteria 47, 48): the needle points of block `b` in page mm.
fn page_points(plan: &StitchPlan, b: usize) -> Vec<(f64, f64)> {
    needles(plan, b)
        .into_iter()
        .map(|(x, y)| {
            (
                CENTRE.x + f64::from(x) / 10.0,
                CENTRE.y - f64::from(y) / 10.0,
            )
        })
        .collect()
}

#[test]
fn criterion_47_an_e_stitch_line_has_17_arms_2_mm_to_the_left() {
    let l = item(vec![line(&[(75.0, 145.0), (115.0, 145.0)], false)], 0.3);
    let p = plan(&[with(OpKind::EStitch, "", "", vec![l])]);
    let points = page_points(&p, 0);
    let run = &points[4..points.len() - 4];
    assert_eq!(run.len(), 51, "17 base points, out and back");
    for k in 0..17 {
        let x = 75.0 + 2.5 * f64::from(u8::try_from(k).unwrap());
        let (base, arm, back) = (run[3 * k], run[3 * k + 1], run[3 * k + 2]);
        assert!(
            (base.0 - x).abs() < 0.1 && (base.1 - 145.0).abs() < 0.1,
            "{k}: {base:?}"
        );
        assert!(
            (arm.0 - x).abs() < 0.1 && (arm.1 - 143.0).abs() < 0.1,
            "{k}: {arm:?}"
        );
        assert_eq!(back, base);
    }
}

/// Whether `p` lies within 0.1 mm of the square from (`x`, `y`) of side `side`.
fn on_square(p: (f64, f64), x: f64, y: f64, side: f64) -> bool {
    let inside = |v: f64, lo: f64| v > lo - 0.1 && v < lo + side + 0.1;
    let near = |v: f64, at: f64| (v - at).abs() <= 0.1;
    (inside(p.0, x) && (near(p.1, y) || near(p.1, y + side)))
        || (inside(p.1, y) && (near(p.0, x) || near(p.0, x + side)))
}

#[test]
fn criterion_48_an_inward_ripple_of_a_square_sews_five_squares_in_one_block() {
    let square = item(vec![rect(75.0, 125.0, 40.0, 40.0)], 0.3);
    let p = plan(&[with(OpKind::Ripple, "", "", vec![square])]);
    assert_eq!(p.blocks.len(), 1, "one block, no trims");
    assert_eq!(p.placed, [Some(5)]);
    let points = page_points(&p, 0);
    let run = &points[4..points.len() - 4];
    let squares: Vec<(f64, f64, f64)> = (0..5)
        .map(|k| {
            let inset = 2.0 * f64::from(k);
            (75.0 + inset, 125.0 + inset, 40.0 - 2.0 * inset)
        })
        .collect();
    for &(x, y, side) in &squares {
        for corner in [(x, y), (x + side, y), (x + side, y + side), (x, y + side)] {
            assert!(
                run.iter()
                    .any(|p| (p.0 - corner.0).abs() <= 0.1 && (p.1 - corner.1).abs() <= 0.1),
                "a corner of the {side} mm square at {corner:?}"
            );
        }
    }
    // Every other point is a join from one copy's start to the next one's nearest corner.
    for &p in run {
        let joins = (p.0 - 75.0 - (p.1 - 125.0)).abs() <= 0.15 && p.0 <= 83.1;
        assert!(
            joins || squares.iter().any(|&(x, y, s)| on_square(p, x, y, s)),
            "{p:?} lies on a square or a join"
        );
    }
    let small = item(vec![rect(90.0, 140.0, 10.0, 10.0)], 0.3);
    let p = plan(&[with(OpKind::Ripple, "", "", vec![small])]);
    assert_eq!(p.placed, [Some(3)], "10, 6 and 2 mm; the next vanishes");
}

#[test]
fn criterion_48_an_open_ripple_steps_left_and_alternates_direction() {
    let l = item(vec![line(&[(75.0, 145.0), (115.0, 145.0)], false)], 0.3);
    let p = plan(&[with(OpKind::Ripple, "lines", "3", vec![l])]);
    assert_eq!((p.blocks.len(), p.placed.clone()), (1, vec![Some(3)]));
    let points = page_points(&p, 0);
    let run = &points[4..points.len() - 4];
    for &(x, y) in run {
        let on = [145.0, 143.0, 141.0]
            .iter()
            .any(|&row| (y - row).abs() <= 0.1);
        let join = (x - 75.0).abs() <= 0.1 || (x - 115.0).abs() <= 0.1;
        assert!(on || join, "({x}, {y})");
    }
    let last = run[run.len() - 1];
    assert!(
        (last.0 - 115.0).abs() <= 0.1 && (last.1 - 141.0).abs() <= 0.1,
        "{last:?}"
    );
}

#[test]
fn criterion_151_a_tartan_sews_one_colour_block_per_sett_colour_across_its_items() {
    let red = ThreadColour::parse("#C62828").unwrap();
    let black = ThreadColour::parse("#1A1A1A").unwrap();
    let mut tartan = op(
        OpKind::Tartan,
        0,
        vec![item(vec![rect(65.0, 115.0, 60.0, 60.0)], 0.3), {
            let mut second = item(vec![rect(130.0, 115.0, 20.0, 20.0)], 0.3);
            second.stacking = 1;
            second
        }],
    );
    tartan.settings = edit_setting(OpKind::Tartan, tartan.settings, "symmetric", "false").unwrap();
    tartan.pattern.sett = vec![
        curvyo_embroidery_core::SettStripe {
            thread: red,
            width_mm: 10.0,
        },
        curvyo_embroidery_core::SettStripe {
            thread: black,
            width_mm: 5.0,
        },
    ];
    let plan = plan(&[tartan]);
    let mut threads: Vec<ThreadColour> = plan.blocks.iter().map(|b| b.thread).collect();
    threads.dedup();
    assert_eq!(threads, vec![red, black], "two colour blocks");
    let changes = plan
        .stitches
        .iter()
        .filter(|s| s.kind == StitchKind::ColourChange)
        .count();
    assert_eq!(changes, 1);
    assert_eq!(
        curvyo_embroidery_core::block_threads(&plan),
        vec![red, black]
    );
}
