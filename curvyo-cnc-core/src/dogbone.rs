//! A Dogbone slot's rings, corner reliefs and moves: rectangle rings from the outside in, the
//! outermost carrying one excursion into each corner, entered by a ramp along its longest side
//! (`specs/bn46-cnc-flat-and-round-operations` criteria 33 to 39, `adrs.md` FR3).

#![allow(clippy::many_single_char_names)] // the geometry's own letters

use curvyo_document_core::Point;
use curvyo_geometry_core::PointUm;

use crate::entry::{Entry, ramp_legs};
use crate::flat_options::Style;
use crate::item_form::{FORM_TOLERANCE_MM, rectangle};
use crate::job::{Emit, OperationLoops, level_z};
use crate::job_moves::{MoveKind, Skip};
use crate::job_passes::nearest;
use crate::operation::Direction;
use crate::operation_options::OperationSettings;
use crate::profile_toolpath::{ItemLoops, ItemOutline};
use crate::work::WorkPoint;

/// A Dogbone slot's rings, page mm.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotRings {
    /// The tool-centre rectangles outside in, each as its four corners in the slot's order.
    pub rings: Vec<[Point; 4]>,
    /// The relief point of each corner of the outermost ring (equal to it: no relief).
    pub reliefs: [Point; 4],
}

fn add(p: Point, u: (f64, f64), a: f64, v: (f64, f64), b: f64) -> Point {
    Point::new(p.x + u.0 * a + v.0 * b, p.y + u.1 * a + v.1 * b)
}

/// The rings and reliefs of a Dogbone slot on `outlines` (criteria 34 to 36): a rectangle at
/// least as wide as the tool.
#[must_use]
pub fn dogbone_item(
    outlines: &[ItemOutline],
    radius_mm: f64,
    step_mm: f64,
    style: Style,
) -> ItemLoops {
    let Some(rect) = rectangle(outlines) else {
        return ItemLoops::Skipped(Skip::NotRectangle);
    };
    let [p0, p1, p2, _] = rect.corners;
    let (a, b) = (
        libm::hypot(p1.x - p0.x, p1.y - p0.y),
        libm::hypot(p2.x - p1.x, p2.y - p1.y),
    );
    if a.min(b) < 2.0 * radius_mm - FORM_TOLERANCE_MM {
        return ItemLoops::Skipped(Skip::Narrow);
    }
    let u = ((p1.x - p0.x) / a, (p1.y - p0.y) / a);
    let v = ((p2.x - p1.x) / b, (p2.y - p1.y) / b);
    let m = Point::new(f64::midpoint(p0.x, p2.x), f64::midpoint(p0.y, p2.y));
    let (hu, hv) = (a / 2.0, b / 2.0);
    let signs = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let ring = |d: f64| signs.map(|(su, sv)| add(m, u, su * (hu - d), v, sv * (hv - d)));
    let half = hu.min(hv);
    let mut inset = radius_mm;
    let mut rings = Vec::new();
    let mut last = None;
    while inset < half - 1e-3 && rings.len() < 100_000 {
        rings.push(ring(inset));
        last = Some(inset);
        inset += step_mm;
    }
    // A step-over above 50 % leaves a strip in the middle: one ring a radius further in covers it.
    if let Some(last) = last
        && step_mm > radius_mm
        && last + radius_mm < half - 1e-3
    {
        rings.push(ring(last + radius_mm));
    }
    // A slot as wide as the tool, or less than a micrometre wider, is cut once along its centre line.
    if rings.is_empty() {
        rings.push(ring(half));
    }
    let r = radius_mm;
    // The short end's wall is across the long axis; a square takes its first side as the long one.
    let long_u = a >= b - FORM_TOLERANCE_MM;
    let reliefs = signs.map(|(su, sv)| {
        let (cu, cv) = (su * (hu - r), sv * (hv - r));
        let (ru, rv) = match style {
            Style::Inline => (su * hu, sv * hv),
            Style::Side if long_u => (su * hu, cv),
            Style::Side => (cu, sv * hv),
            Style::Minimal => (
                su * (hu - r * std::f64::consts::FRAC_1_SQRT_2),
                sv * (hv - r * std::f64::consts::FRAC_1_SQRT_2),
            ),
        };
        add(m, u, ru, v, rv)
    });
    ItemLoops::Slot(SlotRings { rings, reliefs })
}

/// The point of the closed ring `c` nearest `p`, and the index of the corner its side starts at.
fn nearest_on(c: &[WorkPoint; 4], p: WorkPoint) -> (WorkPoint, usize) {
    let mut best = (f64::INFINITY, c[0], 0);
    for i in 0..4 {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        let (dx, dy) = (b.x() - a.x(), b.y() - a.y());
        let t = (((p.x() - a.x()) * dx + (p.y() - a.y()) * dy) / (dx * dx + dy * dy).max(1e-12))
            .clamp(0.0, 1.0);
        let q = WorkPoint::mm(a.x() + dx * t, a.y() + dy * t, a.z());
        let d = libm::hypot(p.x() - q.x(), p.y() - q.y());
        if d < best.0 {
            best = (d, q, i);
        }
    }
    (best.1, best.2)
}

/// One loop of `ring` from `start` on its side `side` round to `start`, with the excursion of
/// each corner of `reliefs` (the outermost ring only).
fn loop_from(
    emit: &mut Emit<'_>,
    ring: &[WorkPoint; 4],
    reliefs: Option<&[WorkPoint; 4]>,
    start: WorkPoint,
    side: usize,
    z: f64,
    pass: u32,
) {
    for j in 1..=4 {
        let corner = (side + j) % 4;
        emit.push(MoveKind::Cut, ring[corner].at_z(z), pass);
        if let Some(r) = reliefs {
            emit.push(MoveKind::Cut, r[corner].at_z(z), pass);
            emit.push(MoveKind::Cut, ring[corner].at_z(z), pass);
        }
    }
    emit.push(MoveKind::Cut, start.at_z(z), pass);
}

fn signed_area(c: &[WorkPoint; 4]) -> f64 {
    (0..4)
        .map(|i| {
            let (a, b) = (c[i], c[(i + 1) % 4]);
            a.x() * b.y() - b.x() * a.y()
        })
        .sum::<f64>()
        / 2.0
}

/// One slot's rings in the run's direction, as work points.
struct SlotRun {
    rings: Vec<[WorkPoint; 4]>,
    reliefs: [WorkPoint; 4],
    /// The start of the outermost ring's longest side.
    long: usize,
}

/// `slot` in the direction the tool runs it, in work coordinates.
fn slot_run(slot: &SlotRings, clockwise: bool, emit: &Emit<'_>) -> SlotRun {
    let mut order = [0, 1, 2, 3];
    if (signed_area(&slot.rings[0].map(|p| emit.work(p))) > 0.0) == clockwise {
        order = [3, 2, 1, 0];
    }
    let turn = |c: &[Point; 4]| order.map(|i| emit.work(c[i]));
    let rings: Vec<[WorkPoint; 4]> = slot.rings.iter().map(turn).collect();
    let reliefs = turn(&slot.reliefs);
    let len = |k: usize| {
        let (a, b) = (rings[0][k], rings[0][(k + 1) % 4]);
        libm::hypot(b.x() - a.x(), b.y() - a.y())
    };
    let long = (0..4)
        .max_by(|&i, &j| len(i).total_cmp(&len(j)))
        .unwrap_or(0);
    SlotRun {
        rings,
        reliefs,
        long,
    }
}

/// One level of a slot: the entry along the longest side of the outermost ring, that ring with
/// its reliefs, then the inner rings.
fn level_moves(
    emit: &mut Emit<'_>,
    run: &SlotRun,
    s: &OperationSettings,
    (above, z, k): (f64, f64, u32),
) {
    let a = run.rings[0][run.long];
    let b = run.rings[0][(run.long + 1) % 4];
    emit.push(MoveKind::Rapid, a.at_z(emit.safe), 0);
    let mut at = a.at_z(z);
    if s.flat.entry == Entry::Ramp {
        emit.push(MoveKind::Plunge, a.at_z(above), k);
        for p in ramp_legs(a, b, above, z, s.flat.ramp_angle) {
            emit.push(MoveKind::Ramp, p, k);
            at = p;
        }
    } else {
        emit.push(MoveKind::Plunge, at, k);
    }
    loop_from(emit, &run.rings[0], Some(&run.reliefs), at, run.long, z, k);
    for ring in &run.rings[1..] {
        let (q, side) = nearest_on(ring, at);
        emit.push(MoveKind::Cut, q.at_z(z), k);
        loop_from(emit, ring, None, q, side, z, k);
        at = q;
    }
    emit.push(MoveKind::Rapid, at.at_z(emit.safe), 0);
}

/// A Dogbone slot's items nearest-next, each in its levels; how many rings, and where the head
/// ends.
pub(crate) fn dogbone_moves(
    op: &OperationLoops<'_>,
    head: PointUm,
    emit: &mut Emit<'_>,
) -> (usize, PointUm) {
    let s = op.settings;
    let items: Vec<&SlotRings> = op
        .items
        .iter()
        .filter_map(|l| match l {
            ItemLoops::Slot(r) => Some(r),
            _ => None,
        })
        .collect();
    let starts: Vec<Point> = items.iter().map(|r| r.rings[0][0]).collect();
    let n = s.passes(op.tool);
    // Conventional milling inside runs clockwise in work coordinates.
    let clockwise = s.direction == Direction::Conventional;
    let (mut end, mut count) = (head, 0);
    for index in nearest(&starts, head) {
        let slot = items[index];
        let run = slot_run(slot, clockwise, emit);
        for k in 1..=n {
            let (above, z) = level_z(s.depth.get(), k, n);
            level_moves(emit, &run, s, (above, z, k));
        }
        count += slot.rings.len();
        end = PointUm::of_mm(slot.rings[slot.rings.len() - 1][0]);
    }
    (count, end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::Vec2;

    fn slot(w: f64, h: f64) -> Vec<ItemOutline> {
        vec![ItemOutline {
            anchors: [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
                .iter()
                .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
                .collect(),
            closed: true,
        }]
    }

    fn slot_rings(l: ItemLoops) -> SlotRings {
        match l {
            ItemLoops::Slot(s) => s,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn c35_the_reliefs_of_a_20_by_6_slot_with_a_3_175_mm_tool_reach_the_styles_points() {
        let r = 1.5875;
        let near = |p: Point, x: f64, y: f64| (p.x - x).abs() < 1e-3 && (p.y - y).abs() < 1e-3;
        let inline = slot_rings(dogbone_item(&slot(20.0, 6.0), r, 1.27, Style::Inline));
        assert!(near(inline.reliefs[0], 0.0, 0.0) && near(inline.reliefs[2], 20.0, 6.0));
        let side = slot_rings(dogbone_item(&slot(20.0, 6.0), r, 1.27, Style::Side));
        assert!(near(side.reliefs[0], 0.0, r), "{:?}", side.reliefs[0]);
        let minimal = slot_rings(dogbone_item(&slot(20.0, 6.0), r, 1.27, Style::Minimal));
        assert!(
            near(minimal.reliefs[0], 1.123, 1.123),
            "{:?}",
            minimal.reliefs[0]
        );
        let first = inline.rings[0];
        assert!(near(first[0], r, r) && near(first[2], 20.0 - r, 6.0 - r));
        assert_eq!(inline.rings.len(), 2);
    }

    #[test]
    fn c34_a_slot_narrower_than_the_tool_is_skipped() {
        assert_eq!(
            dogbone_item(&slot(20.0, 2.0), 1.5875, 1.27, Style::Inline),
            ItemLoops::Skipped(Skip::Narrow)
        );
    }

    /// The least distance of any point of any ring of `rings` to the slot's walls.
    fn wall_clearance(rings: &SlotRings, w: f64, h: f64) -> f64 {
        rings
            .rings
            .iter()
            .flatten()
            .map(|p| p.x.min(w - p.x).min(p.y).min(h - p.y))
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_slot_as_wide_as_the_tool_or_a_micrometre_wider_is_cut_once_along_its_centre_line() {
        let r = 1.5875;
        for width in [2.0 * r, 2.0 * r + 0.001] {
            let rings = slot_rings(dogbone_item(&slot(20.0, width), r, 1.27, Style::Inline));
            assert_eq!(rings.rings.len(), 1, "width {width}");
            assert!(
                wall_clearance(&rings, 20.0, width) >= r - 1e-9,
                "width {width}: {:?}",
                rings.rings
            );
        }
    }

    #[test]
    fn no_ring_of_any_width_and_step_over_goes_closer_to_a_wall_than_the_tool_radius() {
        let r = 1.5875;
        for width_step in 0..40 {
            let width = 2.0 * r + 0.37 * f64::from(width_step);
            for pct in [20.0, 40.0, 50.0, 70.0, 90.0] {
                let step = 2.0 * r * pct / 100.0;
                let rings = slot_rings(dogbone_item(&slot(30.0, width), r, step, Style::Inline));
                assert!(!rings.rings.is_empty(), "width {width} step {pct}");
                assert!(
                    wall_clearance(&rings, 30.0, width) >= r - 1e-9,
                    "width {width} step {pct}"
                );
            }
        }
        // 70 % in a 7 mm slot: the strip the first ring leaves is covered by one more ring.
        let rings = slot_rings(dogbone_item(
            &slot(30.0, 7.0),
            r,
            2.0 * r * 0.7,
            Style::Inline,
        ));
        assert_eq!(rings.rings.len(), 2);
    }
}
