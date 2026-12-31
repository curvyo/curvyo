//! The plane geometry of the sewing marks (`specs/0160-embroidery` `ux-notes.md` 23.1, 23.3,
//! 23.4) on polylines in document mm: a point and its tangent at an arc length, the nearest arc
//! or ring point, the even-odd inside test, a block's heading and its chevrons.

use curvyo_document_core::{Point, Vec2};

/// Chevrons every this many screen px along a block (UX 23.1).
const CHEVRON_EVERY_PX: f64 = 96.0;
/// A block shorter than this on screen shows its dot only.
const MIN_PX: f64 = 48.0;
/// A chevron's direction is taken over this many screen px of the path behind it, at least
/// [`HEADING_MM`], so a tie stitch's back step never turns it.
const HEADING_PX: f64 = 12.0;
const HEADING_MM: f64 = 2.0;

/// The point at arc length `arc` along `points` and the unit tangent there.
pub(super) fn point_at(points: &[Point], arc: f64) -> (Point, (f64, f64)) {
    let mut walked = 0.0;
    let mut tangent = (1.0, 0.0);
    for pair in points.windows(2) {
        let v = pair[0].vector_to(pair[1]);
        let length = v.length();
        if length <= f64::EPSILON {
            continue;
        }
        tangent = (v.x / length, v.y / length);
        if walked + length >= arc {
            let t = ((arc - walked) / length).clamp(0.0, 1.0);
            return (
                Point::new(pair[0].x + v.x * t, pair[0].y + v.y * t),
                tangent,
            );
        }
        walked += length;
    }
    (
        points.last().copied().unwrap_or(Point::new(0.0, 0.0)),
        tangent,
    )
}

/// The arc length along `points` nearest to `p` and the squared distance there.
pub(super) fn nearest_on(points: &[Point], p: Point) -> (f64, f64) {
    let (mut best, mut best_arc, mut walked) = (f64::INFINITY, 0.0, 0.0);
    for pair in points.windows(2) {
        let v = pair[0].vector_to(pair[1]);
        let length2 = v.x * v.x + v.y * v.y;
        let t = if length2 > 0.0 {
            (((p.x - pair[0].x) * v.x + (p.y - pair[0].y) * v.y) / length2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = Point::new(pair[0].x + v.x * t, pair[0].y + v.y * t);
        let d2 = {
            let v = q.vector_to(p).length();
            v * v
        };
        if d2 < best {
            best = d2;
            best_arc = walked + t * length2.sqrt();
        }
        walked += length2.sqrt();
    }
    (best_arc, best)
}

/// Whether `p` lies inside the area of `rings` by the even-odd rule (holes outside).
pub(super) fn inside(rings: &[Vec<Point>], p: Point) -> bool {
    let mut odd = false;
    for ring in rings {
        let n = ring.len();
        for k in 0..n {
            let (a, b) = (ring[k], ring[(k + 1) % n]);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                odd = !odd;
            }
        }
    }
    odd
}

/// The point of `rings`' edges nearest to `p`.
pub(super) fn nearest_on_rings(rings: &[Vec<Point>], p: Point) -> Option<Point> {
    rings
        .iter()
        .filter(|r| r.len() > 1)
        .map(|r| {
            let (arc, d2) = nearest_on(r, p);
            (d2, point_at(r, arc).0)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, q)| q)
}

/// The unit direction from `points[from]` to the first later point at least `reach` mm away
/// (past a tie-in's back and forth), or to the last point.
pub(super) fn heading(points: &[Point], from: usize, reach: f64) -> (f64, f64) {
    let Some(&a) = points.get(from) else {
        return (1.0, 0.0);
    };
    let b = points[from..]
        .iter()
        .find(|p| a.vector_to(**p).length() >= reach)
        .or(points.last())
        .copied()
        .unwrap_or(a);
    let v = a.vector_to(b);
    let length = v.length();
    if length <= f64::EPSILON {
        (1.0, 0.0)
    } else {
        (v.x / length, v.y / length)
    }
}

/// The chevrons of one block's needle points at `scale` px per mm: along the midpoints of its
/// stitches (a satin's centre line), every 96 screen px and one at its last needle point; none
/// on a block under 48 screen px.
pub(super) fn block_chevrons(points: &[Point], scale: f64) -> Vec<(Point, Vec2)> {
    let mut mids: Vec<Point> = Vec::with_capacity(points.len());
    if let Some(&first) = points.first() {
        mids.push(first);
    }
    for pair in points.windows(2) {
        let m = Point::new(
            f64::midpoint(pair[0].x, pair[1].x),
            f64::midpoint(pair[0].y, pair[1].y),
        );
        if mids.last().is_none_or(|l| l.vector_to(m).length() > 1e-6) {
            mids.push(m);
        }
    }
    let Some(&last) = points.last() else {
        return Vec::new();
    };
    mids.push(last);
    let total: f64 = mids.windows(2).map(|w| w[0].vector_to(w[1]).length()).sum();
    if total * scale < MIN_PX {
        return Vec::new();
    }
    let window = (HEADING_PX / scale).max(HEADING_MM);
    // Two walks along the midpoints, the chevron's and the one `window` behind it: the arcs only
    // grow, so each walk passes every midpoint once (`0160` criterion 45).
    let (mut ahead, mut behind) = (Walk::new(&mids), Walk::new(&mids));
    let mut direction = |at: Point, arc: f64, (dx, dy): (f64, f64)| {
        let back = behind.at((arc - window).max(0.0)).0;
        let v = back.vector_to(at);
        let length = v.length();
        if length <= f64::EPSILON {
            Vec2::new(dx, dy)
        } else {
            Vec2::new(v.x / length, v.y / length)
        }
    };
    let step = CHEVRON_EVERY_PX / scale;
    let mut out = Vec::new();
    let mut arc = step;
    while arc < total - step / 2.0 {
        let (at, tangent) = ahead.at(arc);
        out.push((at, direction(at, arc, tangent)));
        arc += step;
    }
    let tangent = ahead.at(total).1;
    out.push((last, direction(last, total, tangent)));
    out
}

/// [`point_at`] for arc lengths that never shrink, walking on from where the last one ended.
struct Walk<'a> {
    points: &'a [Point],
    /// The first segment not yet walked past, and the arc length at its start.
    segment: usize,
    walked: f64,
    tangent: (f64, f64),
}

impl<'a> Walk<'a> {
    const fn new(points: &'a [Point]) -> Self {
        Self {
            points,
            segment: 0,
            walked: 0.0,
            tangent: (1.0, 0.0),
        }
    }

    /// The point at arc length `arc`, no shorter than the last one asked, and the unit tangent
    /// there: what [`point_at`] gives.
    fn at(&mut self, arc: f64) -> (Point, (f64, f64)) {
        while let Some(pair) = self.points.get(self.segment..self.segment + 2) {
            let v = pair[0].vector_to(pair[1]);
            let length = v.length();
            if length > f64::EPSILON {
                self.tangent = (v.x / length, v.y / length);
                if self.walked + length >= arc {
                    let t = ((arc - self.walked) / length).clamp(0.0, 1.0);
                    return (
                        Point::new(pair[0].x + v.x * t, pair[0].y + v.y * t),
                        self.tangent,
                    );
                }
                self.walked += length;
            }
            self.segment += 1;
        }
        (
            self.points.last().copied().unwrap_or(Point::new(0.0, 0.0)),
            self.tangent,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_gives_what_point_at_gives_for_growing_arcs() {
        let points: Vec<Point> = [
            (0.0, 0.0),
            (3.0, 0.0),
            (3.0, 0.0),
            (3.0, 4.0),
            (-1.0, 7.0),
            (-1.0, 7.0),
            (2.5, 9.5),
        ]
        .iter()
        .map(|&(x, y)| Point::new(x, y))
        .collect();
        let mut walk = Walk::new(&points);
        for k in 0..=80 {
            let arc = f64::from(k) * 0.25 - 1.0;
            assert_eq!(walk.at(arc), point_at(&points, arc), "arc {arc}");
        }
    }
}
