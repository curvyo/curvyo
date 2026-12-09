//! An Adaptive Pocket on one item (`specs/0161-cnc-output` criterion 137, `adrs.md` CN54): the
//! entry at the widest point of the tool-centre region, the walk over the material model, then
//! one contour on the region's walls so the final shape is the Rings'.

use curvyo_document_core::Point;
use curvyo_geometry_core::signed_area_mm2;

use super::adaptive_walk::Walker;
use super::cleared_map::{ClearedMap, cell_for};
use super::plunge_finish::material;
use super::{ClearPath, ClearPlan, Cleared, Helix, WalkCounts, bounds, dist, inset_rings};
use crate::profile_toolpath::{ItemLoops, ItemOutline};

/// Grid steps per tool radius when the entry looks for the widest point.
const ENTRY_SAMPLES_PER_RADIUS: f64 = 4.0;
/// The tolerance the walk's points are thinned to, in mm.
const THIN_TOLERANCE_MM: f64 = 0.005;

/// The distance from `p` to the segment `a`-`b`.
fn to_segment(p: Point, a: Point, b: Point) -> f64 {
    let ab = a.vector_to(b);
    let len2 = ab.x * ab.x + ab.y * ab.y;
    let t = if len2 > 0.0 {
        ((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / len2
    } else {
        0.0
    }
    .clamp(0.0, 1.0);
    dist(Point::new(a.x + ab.x * t, a.y + ab.y * t), p)
}

/// The distance from `p` to the nearest edge of `rings`.
pub(super) fn to_edges(rings: &[Vec<Point>], p: Point) -> f64 {
    let mut best = f64::INFINITY;
    for ring in rings {
        let n = ring.len();
        for i in 0..n {
            best = best.min(to_segment(p, ring[i], ring[(i + 1) % n]));
        }
    }
    best
}

/// The point of the region `rings` (allowed on `allowed`) farthest from its edges, sampled on a
/// grid of a quarter radius, with that distance.
fn widest(rings: &[Vec<Point>], allowed: &ClearedMap, r: f64) -> Option<(Point, f64)> {
    let (lo, hi) = bounds(rings)?;
    let step = r / ENTRY_SAMPLES_PER_RADIUS;
    let mut best: Option<(Point, f64)> = None;
    let mut y = lo.y + step / 2.0;
    while y < hi.y {
        let mut x = lo.x + step / 2.0;
        while x < hi.x {
            let p = Point::new(x, y);
            if allowed.uncut_at(p) {
                let room = to_edges(rings, p);
                if best.is_none_or(|(_, most)| room > most) {
                    best = Some((p, room));
                }
            }
            x += step;
        }
        y += step;
    }
    best
}

/// `points` thinned: a point is dropped while every point it skips lies within the tolerance of
/// the chord (greedy; the ends kept).
fn thinned(points: &[Point]) -> Vec<Point> {
    let Some(&first) = points.first() else {
        return Vec::new();
    };
    let mut out = vec![first];
    let mut anchor = 0;
    let mut i = 1;
    while i < points.len() {
        let next = i + 1;
        let keeps = next < points.len() && {
            let (a, b) = (points[anchor], points[next]);
            points[anchor + 1..next]
                .iter()
                .all(|&p| to_segment(p, a, b) <= THIN_TOLERANCE_MM)
        };
        if !keeps {
            out.push(points[i]);
            anchor = i;
        }
        i += 1;
    }
    out
}

/// The walls' contours: each ring of `clear` turned to run as the Rings run it, started at its
/// point nearest `near`, closed on its start.
fn wall_contours(clear: &[Vec<Point>], climb: bool, mut near: Point) -> Vec<Vec<Point>> {
    let mut out = Vec::new();
    for ring in clear {
        let area = signed_area_mm2(ring);
        // A ring bounding the region from outside has the region on its positive side.
        let outer = area > 0.0;
        let mut points = ring.clone();
        if (area > 0.0) != (climb != outer) {
            points.reverse();
        }
        let start = (0..points.len())
            .min_by(|&a, &b| {
                let d = |i: usize| dist(points[i], near);
                d(a).total_cmp(&d(b))
            })
            .unwrap_or(0);
        points.rotate_left(start);
        points.push(points[0]);
        near = points[0];
        out.push(points);
    }
    out
}

/// What an Adaptive Pocket of `plan` makes of `area`: Too narrow when the tool centre has no
/// room.
pub(crate) fn adaptive(area: &[ItemOutline], plan: &ClearPlan) -> ItemLoops {
    let r = plan.radius;
    let clear = inset_rings(area, r + plan.leave);
    let Some((lo, hi)) = bounds(&clear) else {
        return ItemLoops::TooNarrow;
    };
    let cell = cell_for(2.0 * r, hi.x - lo.x + 2.0 * r, hi.y - lo.y + 2.0 * r);
    // Two cells off the walls the raster answers alone; nearer, the exact rings do.
    let mut deep = ClearedMap::new(lo, hi, cell);
    deep.fill(&inset_rings(area, r + plan.leave + 2.0 * cell));
    let side = if plan.climb { 1.0 } else { -1.0 };
    let entry_at = widest(&clear, &deep, r).filter(|&(_, room)| room > r / 8.0);
    let mut walker = match (entry_at, material(&clear, r)) {
        (Some(_), Some(map)) => Some(Walker::new(map, (&deep, &clear), r, plan.engagement, side)),
        _ => None,
    };
    let mut entry = None;
    let mut paths: Vec<ClearPath> = Vec::new();
    if let (Some(walker), Some((centre, room))) = (walker.as_mut(), entry_at) {
        let radius = r.min(room);
        walker.map.cut_disc(centre, radius + r);
        entry = Some(Helix { centre, radius });
        // The helix ends on its circle; from there the walk runs along it.
        let start = Point::new(centre.x + radius, centre.y);
        paths = walker
            .clear(start)
            .into_iter()
            .map(|p| ClearPath {
                points: thinned(&p.points),
                linked: p.linked,
            })
            .collect();
    }
    let mut end = paths
        .last()
        .and_then(|p| p.points.last().copied())
        .unwrap_or(lo);
    for contour in wall_contours(&clear, plan.climb, end) {
        // A contour joins the path before at depth where the material between is cleared.
        let linked = !paths.is_empty()
            && walker
                .as_ref()
                .is_some_and(|w| w.clear_between(end, contour[0]));
        end = contour[contour.len() - 1];
        paths.push(ClearPath {
            points: contour,
            linked,
        });
    }
    let walk = walker
        .as_ref()
        .map_or_else(WalkCounts::default, |w| w.counts.get());
    drop(walker);
    ItemLoops::Cleared(Cleared {
        holes: Vec::new(),
        entry,
        paths,
        clear,
        engagement_pct: 0,
        walk,
    })
}
