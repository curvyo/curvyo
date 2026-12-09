//! A Face's raster on one item: parallel tool-centre lines at an angle across the area's
//! extremes, trimmed to the area and kept clear of its holes, back and forth, with a contour
//! round each hole (`specs/bn46-cnc-flat-and-round-operations` criteria 7 to 12, `adrs.md` FR2).

#![allow(clippy::many_single_char_names)] // the geometry's own letters

use curvyo_document_core::{Length, Point, Tolerance};
use curvyo_geometry_core::{
    BooleanError, BooleanOp, OffsetJoin, Outline, OutlineTriple, PointUm, boolean, offset,
    outline_nesting, signed_area_mm2,
};

use crate::entry::{Entry, ramp_legs};
use crate::flat_options::RasterAngle;
use crate::job::{Emit, OperationLoops, level_z};
use crate::job_moves::{MoveKind, Skip};
use crate::job_passes::nearest;
use crate::operation_options::OperationSettings;
use crate::profile_toolpath::{
    FLATTEN_TOLERANCE_MM, ItemLoops, ItemOutline, OFFSET_TOLERANCE_MM, oriented, polyline, triples,
};
use crate::work::WorkPoint;

/// The nudge that keeps a line on a collinear extreme edge inside the area, mm.
const EDGE_NUDGE_MM: f64 = 1e-6;
/// The shortest span worth cutting, mm.
const MIN_SPAN_MM: f64 = 1e-3;
/// The tolerance of the cut of the contours to the area, mm.
const CLIP_TOLERANCE_MM: f64 = 0.01;

/// One cut of a line, in the direction the tool runs it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RasterSpan {
    /// Where it starts, page mm.
    pub from: Point,
    /// Where it ends, page mm.
    pub to: Point,
    /// Whether the tool reaches `from` from the span before by a cut at depth, else it retracts.
    pub linked: bool,
}

/// A Face's raster on one item.
#[derive(Debug, Clone, PartialEq)]
pub struct Raster {
    /// The spans in run order.
    pub spans: Vec<RasterSpan>,
    /// One closed contour per hole, the hole grown by the tool radius, cut at the end of a level.
    pub contours: Vec<Vec<Point>>,
}

/// The area as scan lines see it: the item's outlines and its holes grown by the tool radius.
struct Region {
    outlines: Vec<Vec<Point>>,
    grown: Vec<Vec<Point>>,
    /// The scan direction and its normal.
    d: (f64, f64),
    n: (f64, f64),
}

impl Region {
    fn u(&self, p: Point) -> f64 {
        p.x * self.d.0 + p.y * self.d.1
    }

    fn v(&self, p: Point) -> f64 {
        p.x * self.n.0 + p.y * self.n.1
    }

    fn at(&self, u: f64, v: f64) -> Point {
        Point::new(u * self.d.0 + v * self.n.0, u * self.d.1 + v * self.n.1)
    }

    /// The even-odd spans of `rings` along the line at `v`, sorted.
    fn spans_of(&self, rings: &[Vec<Point>], v: f64) -> Vec<(f64, f64)> {
        let mut crossings = Vec::new();
        for ring in rings {
            let count = ring.len();
            for i in 0..count {
                let (a, b) = (ring[i], ring[(i + 1) % count]);
                let (va, vb) = (self.v(a), self.v(b));
                if (va <= v) != (vb <= v) {
                    let t = (v - va) / (vb - va);
                    crossings.push(self.u(a) + t * (self.u(b) - self.u(a)));
                }
            }
        }
        crossings.sort_by(f64::total_cmp);
        crossings
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| (c[0], c[1]))
            .collect()
    }

    /// The area's spans at `v` outside the grown holes.
    fn allowed(&self, v: f64) -> Vec<(f64, f64)> {
        let mut spans = self.spans_of(&self.outlines, v);
        for (g0, g1) in self.spans_of(&self.grown, v) {
            spans = spans
                .into_iter()
                .flat_map(|(a, b)| {
                    if g1 <= a || g0 >= b {
                        return vec![(a, b)];
                    }
                    let mut out = Vec::new();
                    if g0 > a {
                        out.push((a, g0));
                    }
                    if g1 < b {
                        out.push((g1, b));
                    }
                    out
                })
                .collect();
        }
        spans.retain(|(a, b)| b - a >= MIN_SPAN_MM);
        spans
    }

    /// Whether the point at (`u`, `v`) is in the area outside the grown holes.
    fn holds(&self, u: f64, v: f64) -> bool {
        self.allowed(v)
            .iter()
            .any(|&(a, b)| u >= a - 2.0 * EDGE_NUDGE_MM && u <= b + 2.0 * EDGE_NUDGE_MM)
    }

    /// Whether the straight link from (`u`, `v`) to (`u`, `v`) stays in the area: it crosses no
    /// edge of the outlines or the grown holes (its ends nudged in, so touching one is no
    /// crossing) and its middle lies in the area.
    fn link_ok(&self, from: (f64, f64), to: (f64, f64)) -> bool {
        let (p, q) = (self.at(from.0, from.1), self.at(to.0, to.1));
        let (dx, dy) = (q.x - p.x, q.y - p.y);
        let length = libm::hypot(dx, dy);
        if length > 2.0 * EDGE_NUDGE_MM {
            let k = EDGE_NUDGE_MM / length;
            let (a, b) = (
                Point::new(p.x + dx * k, p.y + dy * k),
                Point::new(q.x - dx * k, q.y - dy * k),
            );
            let crosses = self.outlines.iter().chain(&self.grown).any(|ring| {
                (0..ring.len()).any(|i| crosses_edge(a, b, ring[i], ring[(i + 1) % ring.len()]))
            });
            if crosses {
                return false;
            }
        }
        self.holds(f64::midpoint(from.0, to.0), f64::midpoint(from.1, to.1))
    }
}

/// Whether the segment `a` to `b` meets the edge `c` to `d` at one point; a parallel edge never
/// does (a link along an edge is judged by its middle).
fn crosses_edge(a: Point, b: Point, c: Point, d: Point) -> bool {
    let (r, e) = ((b.x - a.x, b.y - a.y), (d.x - c.x, d.y - c.y));
    let denominator = r.0 * e.1 - r.1 * e.0;
    if denominator.abs() < 1e-12 {
        return false;
    }
    let (w0, w1) = (c.x - a.x, c.y - a.y);
    let t = (w0 * e.1 - w1 * e.0) / denominator;
    let u = (w0 * r.1 - w1 * r.0) / denominator;
    let slack = 1e-9;
    (-slack..=1.0 + slack).contains(&t) && (-slack..=1.0 + slack).contains(&u)
}

/// The grown holes of `outlines`: each hole offset outward by `radius`, as closed polylines, and
/// the same cut to the item's outer shapes, so a tool centre never leaves the area.
fn grown_holes(outlines: &[ItemOutline], radius: f64) -> (Vec<Vec<Point>>, Vec<Vec<Point>>) {
    let views: Vec<Outline<'_>> = outlines
        .iter()
        .map(|o| Outline::new(&o.anchors, true))
        .collect();
    let nesting = outline_nesting(&views);
    let anchors = oriented(outlines);
    let (mut outer, mut holes) = (Vec::new(), Vec::new());
    for (a, n) in anchors.into_iter().zip(nesting) {
        if n.depth == 0 {
            outer.push(a);
        } else if n.depth % 2 == 1 {
            holes.push(
                a.iter()
                    .rev()
                    .map(|&(p, i, o)| (p, o, i))
                    .collect::<Vec<_>>(),
            );
        }
    }
    if holes.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let operand: Vec<Outline<'_>> = holes.iter().map(|a| Outline::new(a, true)).collect();
    let Ok(result) = offset(
        &operand,
        Length::from_mm(radius),
        OffsetJoin::Round,
        Tolerance::from_mm(OFFSET_TOLERANCE_MM),
    ) else {
        return (Vec::new(), Vec::new());
    };
    let grown_triples: Vec<Vec<OutlineTriple>> =
        result.outlines().iter().map(|o| triples(o)).collect();
    let grown: Vec<Vec<Point>> = grown_triples
        .iter()
        .map(|t| polyline(t, true, FLATTEN_TOLERANCE_MM))
        .collect();
    let areas: Vec<Outline<'_>> = outer.iter().map(|a| Outline::new(a, true)).collect();
    let rings: Vec<Outline<'_>> = grown_triples
        .iter()
        .map(|a| Outline::new(a, true))
        .collect();
    let contours = match boolean(
        BooleanOp::Intersection,
        &[&areas, &rings],
        Tolerance::from_mm(CLIP_TOLERANCE_MM),
    ) {
        Ok(clipped) => clipped
            .into_outlines()
            .into_iter()
            .filter(|c| c.len() > 2 && signed_area_mm2(c) > 0.0)
            .collect(),
        Err(BooleanError::EmptyResult) => Vec::new(),
        Err(_) => grown.clone(),
    };
    (grown, contours)
}

/// The scan lines of `region` from `lo` to `hi` across, `step_mm` apart (the first and the last on
/// the extremes), as spans.
fn scan(region: &Region, (lo, hi): (f64, f64), step_mm: f64) -> Vec<RasterSpan> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a finite, bounded width over a positive step
    let count = (((hi - lo) / step_mm.max(1e-6) - 1e-9).ceil().max(1.0) as usize) + 1;
    let mut spans: Vec<RasterSpan> = Vec::new();
    let mut previous: Option<(f64, f64)> = None;
    for k in 0..count {
        #[allow(clippy::cast_precision_loss)]
        let v = lo + (hi - lo) * k as f64 / (count - 1).max(1) as f64;
        let nudge = match k {
            0 => EDGE_NUDGE_MM,
            k if k == count - 1 => -EDGE_NUDGE_MM,
            _ => 0.0,
        };
        let mut line = region.allowed(v + nudge);
        if k % 2 == 1 {
            line.reverse();
        }
        for (a, b) in line {
            let (from, to) = if k % 2 == 1 { (b, a) } else { (a, b) };
            let linked = previous.is_some_and(|p| region.link_ok(p, (from, v)));
            spans.push(RasterSpan {
                from: region.at(from, v),
                to: region.at(to, v),
                linked,
            });
            previous = Some((to, v));
        }
    }
    spans
}

/// The raster of a Face on `outlines` with a tool of radius `radius_mm`, `step_mm` between lines
/// at `angle` in work coordinates (criteria 7 to 9): an open outline is skipped.
#[must_use]
pub fn face_item(
    outlines: &[ItemOutline],
    radius_mm: f64,
    step_mm: f64,
    angle: RasterAngle,
) -> ItemLoops {
    if outlines.iter().any(|o| !o.closed) {
        return ItemLoops::Skipped(Skip::OpenPath);
    }
    // Work Y runs up and page Y down: the work direction (cos a, sin a) is (cos a, -sin a) here.
    let a = angle.get().to_radians();
    let (sin, cos) = (libm::sin(a), libm::cos(a));
    let (grown, contours) = grown_holes(outlines, radius_mm);
    let region = Region {
        outlines: outlines
            .iter()
            .map(|o| polyline(&o.anchors, true, FLATTEN_TOLERANCE_MM))
            .collect(),
        grown,
        d: (cos, -sin),
        n: (sin, cos),
    };
    let (lo, hi) = region
        .outlines
        .iter()
        .flatten()
        .map(|&p| region.v(p))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| {
            (l.min(v), h.max(v))
        });
    if !lo.is_finite() {
        return ItemLoops::Gone;
    }
    let spans = scan(&region, (lo, hi), step_mm);
    if spans.is_empty() {
        return ItemLoops::Gone;
    }
    ItemLoops::Raster(Raster { spans, contours })
}

/// The one item of a Face on the work area: the page rectangle, closed (criterion 7, `adrs.md`
/// FR4).
#[must_use]
pub fn work_area_item(size: curvyo_document_core::DocumentSize) -> Vec<ItemOutline> {
    let (w, h) = (size.width.as_mm(), size.height.as_mm());
    vec![ItemOutline {
        anchors: [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
            .iter()
            .map(|&(x, y)| {
                (
                    Point::new(x, y),
                    curvyo_document_core::Vec2::ZERO,
                    curvyo_document_core::Vec2::ZERO,
                )
            })
            .collect(),
        closed: true,
    }]
}

/// Goes down at `at` and cuts the first stretch toward `toward` at the level `(above, z, k)`: a
/// ramp along the stretch, cut again at depth, or a straight plunge.
fn enter(
    emit: &mut Emit<'_>,
    s: &OperationSettings,
    (at, toward): (WorkPoint, WorkPoint),
    (above, z, k): (f64, f64, u32),
) {
    if s.flat.entry == Entry::Ramp {
        emit.push(MoveKind::Plunge, at.at_z(above), k);
        for p in ramp_legs(at, toward, above, z, s.flat.ramp_angle) {
            emit.push(MoveKind::Ramp, p, k);
        }
        // The ramped stretch is cut again at depth (criterion 10).
        emit.push(MoveKind::Cut, at.at_z(z), k);
    } else {
        emit.push(MoveKind::Plunge, at.at_z(z), k);
    }
}

/// One level of a raster: the spans linked or retracted and entered again, then one contour per
/// hole; every entry goes down as the first does (`adrs.md` FR2).
fn level_moves(emit: &mut Emit<'_>, r: &Raster, s: &OperationSettings, level: (f64, f64, u32)) {
    let (_, z, k) = level;
    let mut here: Option<WorkPoint> = None;
    for span in &r.spans {
        let (from, to) = (emit.work(span.from), emit.work(span.to));
        match here {
            Some(_) if span.linked => emit.push(MoveKind::Cut, from.at_z(z), k),
            _ => {
                if let Some(h) = here {
                    emit.push(MoveKind::Rapid, h.at_z(emit.safe), 0);
                }
                emit.push(MoveKind::Rapid, from.at_z(emit.safe), 0);
                enter(emit, s, (from, to), level);
            }
        }
        emit.push(MoveKind::Cut, to.at_z(z), k);
        here = Some(to);
    }
    for contour in &r.contours {
        let points: Vec<WorkPoint> = contour.iter().map(|&p| emit.work(p)).collect();
        let start = points[0];
        if let Some(h) = here {
            emit.push(MoveKind::Rapid, h.at_z(emit.safe), 0);
        }
        emit.push(MoveKind::Rapid, start.at_z(emit.safe), 0);
        enter(
            emit,
            s,
            (start, points.get(1).copied().unwrap_or(start)),
            level,
        );
        for &p in points[1..].iter().chain(std::iter::once(&start)) {
            emit.push(MoveKind::Cut, p.at_z(z), k);
        }
        here = Some(start);
    }
    if let Some(h) = here {
        emit.push(MoveKind::Rapid, h.at_z(emit.safe), 0);
    }
}

/// A Face's items nearest-next, each level by level: the first line entered by the Entry and
/// cut flat, the spans linked or retracted and entered again, then one contour per hole; how many
/// spans and where the head ends (criteria 10, 11).
pub(crate) fn face_moves(
    op: &OperationLoops<'_>,
    head: PointUm,
    emit: &mut Emit<'_>,
) -> (usize, PointUm) {
    let s = op.settings;
    let items: Vec<&Raster> = op
        .items
        .iter()
        .filter_map(|l| match l {
            ItemLoops::Raster(r) => Some(r),
            _ => None,
        })
        .collect();
    let starts: Vec<Point> = items.iter().map(|r| r.spans[0].from).collect();
    let n = s.passes(op.tool);
    let (mut end, mut count) = (head, 0);
    for index in nearest(&starts, head) {
        let r = items[index];
        for k in 1..=n {
            let (above, z) = level_z(s.depth.get(), k, n);
            level_moves(emit, r, s, (above, z, k));
        }
        count += r.spans.len();
        end = PointUm::of_mm(r.spans[r.spans.len() - 1].to);
    }
    (count, end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::Vec2;

    fn rect(w: f64, h: f64) -> ItemOutline {
        ItemOutline {
            anchors: [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
                .iter()
                .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
                .collect(),
            closed: true,
        }
    }

    fn raster(l: ItemLoops) -> Raster {
        match l {
            ItemLoops::Raster(r) => r,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn c9_a_50_by_30_shape_with_a_6_mm_tool_at_50_percent_has_11_lines_3_mm_apart() {
        let r = raster(face_item(
            &[rect(50.0, 30.0)],
            3.0,
            3.0,
            RasterAngle::default(),
        ));
        assert_eq!(r.spans.len(), 11);
        let ys: Vec<f64> = r.spans.iter().map(|s| s.from.y).collect();
        assert!(
            (ys[0] - 0.0).abs() < 1e-3 && (ys[10] - 30.0).abs() < 1e-3,
            "{ys:?}"
        );
        assert!((ys[1] - ys[0] - 3.0).abs() < 1e-3);
        assert!(r.spans.iter().all(|s| (s.from.x - s.to.x).abs() > 49.9));
        assert!(
            r.spans[1..].iter().all(|s| s.linked),
            "the zigzag links stay on the edge"
        );
        assert!(r.spans[0].from.x < r.spans[0].to.x && r.spans[1].from.x > r.spans[1].to.x);
    }

    #[test]
    fn c9_an_island_stops_the_lines_at_its_offset_and_leaves_a_contour() {
        let mut island = rect(10.0, 10.0);
        for a in &mut island.anchors {
            a.0 = Point::new(a.0.x + 20.0, a.0.y + 10.0);
        }
        let r = raster(face_item(
            &[rect(50.0, 30.0), island],
            3.0,
            3.0,
            RasterAngle::default(),
        ));
        assert_eq!(r.contours.len(), 1);
        // No span enters the grown island's straight sides, x 17 to 33 beside y 10 to 20.
        for s in &r.spans {
            let inside = s.from.y > 10.001 && s.from.y < 19.999;
            if inside {
                let (a, b) = (s.from.x.min(s.to.x), s.from.x.max(s.to.x));
                assert!(b <= 17.001 || a >= 32.999, "{s:?}");
            }
        }
        let at_15 = r
            .spans
            .iter()
            .filter(|s| (s.from.y - 15.0).abs() < 1e-3)
            .count();
        assert_eq!(at_15, 2);
    }

    #[test]
    fn an_open_path_is_skipped() {
        let mut open = rect(10.0, 10.0);
        open.closed = false;
        assert_eq!(
            face_item(&[open], 3.0, 3.0, RasterAngle::default()),
            ItemLoops::Skipped(Skip::OpenPath)
        );
    }

    #[test]
    fn an_island_one_mm_from_the_edge_has_a_contour_inside_the_area() {
        let mut island = rect(10.0, 10.0);
        for a in &mut island.anchors {
            a.0 = Point::new(a.0.x + 1.0, a.0.y + 10.0);
        }
        let r = raster(face_item(
            &[rect(50.0, 30.0), island],
            3.0,
            3.0,
            RasterAngle::default(),
        ));
        assert_eq!(r.contours.len(), 1);
        for p in r.contours.iter().flatten() {
            assert!(
                p.x >= -1e-6 && p.x <= 50.0 + 1e-6 && p.y >= -1e-6 && p.y <= 30.0 + 1e-6,
                "{p:?}"
            );
        }
        // The grown island's left side would be at x = -2: the contour runs along the edge x = 0.
        let left = r
            .contours
            .iter()
            .flatten()
            .map(|p| p.x)
            .fold(f64::INFINITY, f64::min);
        assert!(left.abs() < 1e-2, "{left}");
    }

    #[test]
    fn a_link_that_would_cut_across_an_island_is_a_retract() {
        let mut island = rect(10.0, 10.0);
        for a in &mut island.anchors {
            a.0 = Point::new(a.0.x + 20.0, a.0.y + 10.0);
        }
        let r = raster(face_item(
            &[rect(50.0, 30.0), island],
            3.0,
            3.0,
            RasterAngle::default(),
        ));
        // Two spans on a line beside the island: the second starts after a retract, not a link.
        let beside: Vec<&RasterSpan> = r
            .spans
            .iter()
            .filter(|s| (s.from.y - 15.0).abs() < 1e-3)
            .collect();
        assert_eq!(beside.len(), 2);
        assert!(!beside[1].linked);
    }
}
