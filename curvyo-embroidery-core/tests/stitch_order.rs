//! Slice 9 of `specs/0160-embroidery` (criteria 106 to 111) in the DST frame (0.1 mm from the
//! work-area centre, Y up): Direction, start points, fill Start and End, Travel, Order, Trim over,
//! Trim after and Ties.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

use curvyo_document_core::own_entries::{Direction, Entry};
use curvyo_document_core::own_tabs::PathFraction;
use curvyo_document_core::{Point, Vec2};
use curvyo_embroidery_core::{
    DST_MAX_STITCH, EmbroiderySettings, ItemOutline, ItemSewing, Mm, OpKind, Order, PlanItem,
    PlanOperation, SewingOrder, StitchKind, StitchPlan, TRIM_ABOVE, TenthMm, ThreadColour,
    TrimAfter, build_plan, edit_setting,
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

fn circle(x: f64, y: f64, r: f64) -> ItemOutline {
    let points: Vec<(f64, f64)> = (0..24)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 24.0;
            (x + r * libm::cos(a), y + r * libm::sin(a))
        })
        .collect();
    line(&points, true)
}

fn item(outline: ItemOutline, stacking: u32) -> PlanItem {
    PlanItem {
        outlines: vec![outline],
        stroke_width: Mm::new(0.3).unwrap(),
        width_points: Vec::new(),
        stacking,
        guide: None,
        centre: None,
        sewing: ItemSewing::default(),
        lettering: None,
    }
}

fn op(kind: OpKind, items: Vec<PlanItem>) -> PlanOperation {
    PlanOperation {
        kind,
        settings: EmbroiderySettings::default(),
        thread: ThreadColour::parse("#C8102E").unwrap(),
        items,
        sewing: SewingOrder::default(),
        pattern: curvyo_embroidery_core::PatternInput::default(),
    }
}

fn plan_over(ops: &[PlanOperation], over: TenthMm) -> StitchPlan {
    build_plan(ops, CENTRE, DST_MAX_STITCH, over)
}

/// The needle points in page mm (Y down), in sewing order.
fn needles(plan: &StitchPlan) -> Vec<(f64, f64)> {
    plan.stitches
        .iter()
        .filter(|s| s.kind == StitchKind::Normal)
        .map(|s| (CENTRE.x + s.at.x.mm(), CENTRE.y - s.at.y.mm()))
        .collect()
}

fn near(a: (f64, f64), b: (f64, f64), within: f64) -> bool {
    libm::hypot(a.0 - b.0, a.1 - b.1) <= within
}

fn count(plan: &StitchPlan, kind: StitchKind) -> usize {
    plan.stitches.iter().filter(|s| s.kind == kind).count()
}

#[test]
fn criterion_106_reversed_starts_a_100_mm_line_at_its_last_node() {
    let mut ops = vec![op(
        OpKind::Running,
        vec![item(line(&[(45.0, 145.0), (145.0, 145.0)], false), 0)],
    )];
    for (direction, start) in [
        (Direction::AsDrawn, (45.0, 145.0)),
        (Direction::Reversed, (145.0, 145.0)),
    ] {
        ops[0].items[0].sewing.entries = vec![Entry::new(None, Some(direction))];
        let first = needles(&plan_over(&ops, TRIM_ABOVE))[0];
        assert!(near(first, start, 0.1), "{direction:?}: {first:?}");
    }
}

#[test]
fn criterion_107_a_closed_line_runs_from_its_start_point_round_back_to_it() {
    // A 40 x 10 mm rectangle (100 mm round); 0.45 of it is 45 mm: on the right side, 5 mm down.
    let rect = line(
        &[(75.0, 140.0), (115.0, 140.0), (115.0, 150.0), (75.0, 150.0)],
        true,
    );
    let mut ops = vec![op(OpKind::Running, vec![item(rect, 0)])];
    ops[0].items[0].sewing.entries = vec![Entry::new(PathFraction::new(450_000_000), None)];
    let plan = plan_over(&ops, TRIM_ABOVE);
    let points = needles(&plan);
    assert!(near(points[0], (115.0, 145.0), 0.1), "{:?}", points[0]);
    // The run comes back to the start before its tie-off.
    let tail = &points[points.len() - 8..];
    assert!(
        tail.iter().any(|&p| near(p, (115.0, 145.0), 0.1)),
        "{tail:?}"
    );
}

#[test]
fn criterion_108_a_tatami_begins_at_start_and_ends_at_end() {
    let rect = line(
        &[(70.0, 130.0), (120.0, 130.0), (120.0, 160.0), (70.0, 160.0)],
        true,
    );
    let mut ops = vec![op(OpKind::Tatami, vec![item(rect, 0)])];
    let automatic = needles(&plan_over(&ops, TRIM_ABOVE));
    // Start where the automatic fill ends, End where it begins: the fill runs the other way.
    let (first, last) = (automatic[0], automatic[automatic.len() - 1]);
    ops[0].items[0].sewing.fill_start = Some(Point::new(last.0, last.1));
    ops[0].items[0].sewing.fill_end = Some(Point::new(first.0, first.1));
    let points = needles(&plan_over(&ops, TRIM_ABOVE));
    assert!(near(points[0], last, 0.35), "{:?}", points[0]);
    assert!(near(points[points.len() - 1], first, 0.35));
    // The criterion's case: Start at the bottom-left corner, End at the top-right. The rows are
    // an even count, so one snake that begins there ends on the left: with Travel off Start is
    // met and the fill ends on the top edge (`plan.md`, for the product owner).
    ops[0].items[0].sewing.fill_start = Some(Point::new(70.0, 160.0));
    ops[0].items[0].sewing.fill_end = Some(Point::new(120.0, 130.0));
    let points = needles(&plan_over(&ops, TRIM_ABOVE));
    assert!(near(points[0], (70.0, 160.0), 0.35), "{:?}", points[0]);
    assert!(
        (points[points.len() - 1].1 - 130.0).abs() <= 0.35,
        "{:?}",
        points.last()
    );
}

#[test]
fn criterion_108_with_travel_a_tatami_begins_at_start_and_ends_at_end() {
    let rect = line(
        &[(70.0, 130.0), (120.0, 130.0), (120.0, 160.0), (70.0, 160.0)],
        true,
    );
    let mut ops = vec![op(OpKind::Tatami, vec![item(rect, 0)])];
    ops[0].sewing.travel = true;
    ops[0].items[0].sewing.fill_start = Some(Point::new(70.0, 160.0));
    ops[0].items[0].sewing.fill_end = Some(Point::new(120.0, 130.0));
    let points = needles(&plan_over(&ops, TRIM_ABOVE));
    assert!(near(points[0], (70.0, 160.0), 0.35), "{:?}", points[0]);
    let last = points[points.len() - 1];
    assert!(near(last, (120.0, 130.0), 0.35), "{last:?}");
}

#[test]
fn criterion_110_a_square_with_a_hole_is_one_block_with_travel_inside_the_area() {
    let square = line(
        &[(70.0, 120.0), (120.0, 120.0), (120.0, 170.0), (70.0, 170.0)],
        true,
    );
    let hole: Vec<(f64, f64)> = (0..64)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::TAU / 64.0;
            (95.0 + 10.0 * libm::cos(a), 145.0 + 10.0 * libm::sin(a))
        })
        .collect();
    let mut area = item(square, 0);
    area.outlines.push(line(&hole, true));
    let mut ops = vec![op(OpKind::Tatami, vec![area])];
    let off = plan_over(&ops, TRIM_ABOVE);
    assert!(count(&off, StitchKind::Jump) + count(&off, StitchKind::Trim) > 0);
    ops[0].sewing.travel = true;
    let plan = plan_over(&ops, TRIM_ABOVE);
    // From the first needle point on, one block: no jump and no trim.
    let first = plan
        .stitches
        .iter()
        .position(|s| s.kind == StitchKind::Normal)
        .unwrap();
    let inside: Vec<_> = plan.stitches[first..]
        .iter()
        .filter(|s| s.kind != StitchKind::Normal && s.kind != StitchKind::End)
        .collect();
    assert!(inside.is_empty(), "{inside:?}");
    let inradius = 10.0 * libm::cos(std::f64::consts::PI / 64.0);
    for p in needles(&plan) {
        assert!(
            p.0 > 70.0 - 0.1 && p.0 < 120.0 + 0.1 && p.1 > 120.0 - 0.1 && p.1 < 170.0 + 0.1,
            "{p:?}"
        );
        assert!(
            libm::hypot(p.0 - 95.0, p.1 - 145.0) > inradius - 0.1,
            "in the hole: {p:?}"
        );
    }
}

#[test]
fn criterion_109_right_to_left_sews_the_rightmost_circle_first_and_the_rightmost_row() {
    let items = [80.0, 95.0, 110.0]
        .iter()
        .zip(0..)
        .map(|(&x, k)| item(circle(x, 145.0, 5.0), k))
        .collect();
    let mut ops = vec![op(OpKind::Running, items)];
    ops[0].sewing.order = Order::RightToLeft;
    let plan = plan_over(&ops, TRIM_ABOVE);
    let first = needles(&plan)[0];
    assert!(
        near(first, (115.0, 145.0), 0.1),
        "its rightmost point: {first:?}"
    );
    assert_eq!(plan.blocks[0].item, 2);
    assert_eq!(plan.blocks[2].item, 0);
    // A Tatami at angle 90 (vertical rows), Right to left: its first row is the rightmost.
    let rect = line(
        &[(70.0, 130.0), (120.0, 130.0), (120.0, 160.0), (70.0, 160.0)],
        true,
    );
    let mut fill = vec![op(OpKind::Tatami, vec![item(rect, 0)])];
    fill[0].settings = edit_setting(OpKind::Tatami, fill[0].settings, "angle_deg", "90").unwrap();
    fill[0].sewing.order = Order::RightToLeft;
    let points = needles(&plan_over(&fill, TRIM_ABOVE));
    assert!(points[0].0 > 119.0, "{:?}", points[0]);
    assert!(points[points.len() - 1].0 < 71.0, "{:?}", points.last());
}

#[test]
fn criterion_111_trim_over_trim_after_and_ties() {
    // Two circles of 3 mm radius, each sewn from its rightmost point: the travel is 8 mm.
    let pair = || {
        vec![
            item(circle(85.0, 145.0, 3.0), 0),
            item(circle(93.0, 145.0, 3.0), 1),
        ]
    };
    let ops = vec![op(OpKind::Running, pair())];
    let default = plan_over(&ops, TRIM_ABOVE);
    assert_eq!(
        count(&default, StitchKind::Trim),
        1,
        "the travel is over 5 mm"
    );
    let over = plan_over(&ops, TenthMm::new(100));
    assert_eq!(count(&over, StitchKind::Trim), 0, "Trim over 10 mm: a jump");
    assert!(count(&over, StitchKind::Jump) > 0);
    let mut always = ops.clone();
    always[0].sewing.trim_after = TrimAfter::Always;
    assert_eq!(
        count(&plan_over(&always, TenthMm::new(100)), StitchKind::Trim),
        1
    );
    let mut never = ops.clone();
    never[0].sewing.trim_after = TrimAfter::Never;
    assert_eq!(count(&plan_over(&never, TRIM_ABOVE), StitchKind::Trim), 0);
    let mut untied = ops;
    untied[0].sewing.ties = false;
    let tied_points = needles(&default).len();
    let untied_points = needles(&plan_over(&untied, TRIM_ABOVE)).len();
    assert_eq!(
        tied_points - untied_points,
        16,
        "the tie-in's and tie-off's four needle points each, per block"
    );
}
