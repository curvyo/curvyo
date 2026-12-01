// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces the shapely calls of `lib/elements/satin_column/` and
// `lib/stitches/contour_fill.py`, and `cut`, `cut_multiple` of `lib/utils/geometry.py`; changed for
// Curvyo (see `NOTICE.md`).

//! A measured polyline in mm: the shapely `LineString` operations the port calls (`length`,
//! `interpolate`, `project`, `substring`, `intersects`, `nearest_points`, `cut`).

use kurbo::{Point, Vec2};

/// A polyline with the arc length at each vertex.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    points: Vec<Point>,
    arcs: Vec<f64>,
}

impl Line {
    /// The line through `points` (consecutive repeats dropped).
    pub(crate) fn new(points: &[Point]) -> Self {
        let mut kept: Vec<Point> = Vec::with_capacity(points.len());
        for &p in points {
            if kept.last() != Some(&p) {
                kept.push(p);
            }
        }
        let mut arcs = Vec::with_capacity(kept.len());
        let mut total = 0.0;
        for (i, p) in kept.iter().enumerate() {
            if i > 0 {
                total += kept[i - 1].distance(*p);
            }
            arcs.push(total);
        }
        Self { points: kept, arcs }
    }

    pub(crate) fn points(&self) -> &[Point] {
        &self.points
    }

    pub(crate) fn first(&self) -> Option<Point> {
        self.points.first().copied()
    }

    pub(crate) fn last(&self) -> Option<Point> {
        self.points.last().copied()
    }

    /// The length.
    pub(crate) fn length(&self) -> f64 {
        self.arcs.last().copied().unwrap_or(0.0)
    }

    /// The line reversed.
    pub(crate) fn reversed(&self) -> Self {
        let points: Vec<Point> = self.points.iter().rev().copied().collect();
        Self::new(&points)
    }

    /// The point `distance` along the line, clamped to its ends (shapely `interpolate`).
    pub(crate) fn interpolate(&self, distance: f64) -> Point {
        match self.points.len() {
            0 => Point::ORIGIN,
            1 => self.points[0],
            n => {
                let d = distance.clamp(0.0, self.length());
                let i = self.arcs.partition_point(|&a| a < d).clamp(1, n - 1);
                let span = self.arcs[i] - self.arcs[i - 1];
                let t = if span > 0.0 {
                    (d - self.arcs[i - 1]) / span
                } else {
                    0.0
                };
                self.points[i - 1].lerp(self.points[i], t)
            }
        }
    }

    /// A walker that interpolates at growing distances in one pass (as [`Self::interpolate`]).
    pub(crate) fn walker(&self) -> Walker<'_> {
        Walker { line: self, at: 1 }
    }

    /// The point at the fraction `t` of the length (`interpolate(normalized=True)`).
    pub(crate) fn interpolate_normalized(&self, t: f64) -> Point {
        self.interpolate(t * self.length())
    }

    /// The distance along the line of its point nearest to `p` (shapely `project`).
    pub(crate) fn project(&self, p: Point) -> f64 {
        self.nearest(p).0
    }

    /// The distance along the line of its point nearest to `p`, and that point.
    pub(crate) fn nearest(&self, p: Point) -> (f64, Point) {
        let mut best = (f64::INFINITY, 0.0, self.first().unwrap_or(p));
        for (i, w) in self.points.windows(2).enumerate() {
            let (q, t) = closest_on_segment(w[0], w[1], p);
            let d = q.distance_squared(p);
            if d < best.0 {
                best = (d, self.arcs[i] + t * w[0].distance(w[1]), q);
            }
        }
        if self.points.len() == 1 {
            return (0.0, self.points[0]);
        }
        (best.1, best.2)
    }

    /// The distance along the line of its first vertex from index `from` on that lies on `p`
    /// (within 1e-6 mm), `from` moved past it; the projection of `p` when none does.
    pub(crate) fn vertex_arc(&self, p: Point, from: &mut usize) -> f64 {
        let start = (*from).min(self.points.len());
        if let Some(found) = self.points[start..]
            .iter()
            .position(|q| q.distance(p) < 1e-6)
        {
            let at = start + found;
            *from = at + 1;
            return self.arcs[at];
        }
        self.project(p)
    }

    /// The part between the distances `from` and `to` (shapely `substring`, `from <= to`).
    pub(crate) fn substring(&self, from: f64, to: f64) -> Self {
        let (a, b) = (from.max(0.0), to.min(self.length()));
        if self.points.is_empty() || a > b {
            return Self::new(&[]);
        }
        let mut out = vec![self.interpolate(a)];
        // The vertices strictly between the two distances (the arcs never decrease).
        let (first, end) = (
            self.arcs.partition_point(|&arc| arc <= a),
            self.arcs.partition_point(|&arc| arc < b),
        );
        out.extend_from_slice(&self.points[first..end.max(first)]);
        out.push(self.interpolate(b));
        Self::new(&out)
    }

    /// The line cut in two at `distance` from its start (`lib/utils/geometry.py` `cut`): no first
    /// part at or before the start, no second part at or past the end.
    pub(crate) fn cut(&self, distance: f64) -> (Option<Self>, Option<Self>) {
        if distance <= 0.0 {
            return (None, Some(self.clone()));
        }
        if distance >= self.length() {
            return (Some(self.clone()), None);
        }
        (
            Some(self.substring(0.0, distance)),
            Some(self.substring(distance, self.length())),
        )
    }

    /// Whether the two lines touch or cross (shapely `intersects`).
    pub(crate) fn intersects(&self, other: &Self) -> bool {
        self.first_crossing(other).is_some()
    }

    /// The crossings of `self` with `other`, each as the point and its distance along `self`; a
    /// point where segments meet at a vertex counts once.
    pub(crate) fn crossings(&self, other: &Self) -> Vec<(f64, Point)> {
        let mut out = Vec::new();
        if !boxes_meet(self.bounds(), other.bounds()) {
            return out;
        }
        for (i, a) in self.points.windows(2).enumerate() {
            let ab = segment_bounds(a[0], a[1]);
            for b in other.points.windows(2) {
                if !boxes_meet(ab, segment_bounds(b[0], b[1])) {
                    continue;
                }
                if let Some(t) = segment_crossing(a[0], a[1], b[0], b[1]) {
                    let at = a[0].lerp(a[1], t);
                    // A crossing at a shared vertex is one point, as shapely's intersection.
                    if out
                        .iter()
                        .all(|(_, p): &(f64, Point)| p.distance(at) > 1e-9)
                    {
                        out.push((self.arcs[i] + t * a[0].distance(a[1]), at));
                    }
                }
            }
        }
        out
    }

    fn first_crossing(&self, other: &Self) -> Option<(f64, Point)> {
        self.crossings(other).into_iter().next()
    }

    /// The point of `other` nearest to `self` (the second of shapely `nearest_points(self,
    /// other)`): a crossing when they cross.
    pub(crate) fn nearest_on(&self, other: &Self) -> Point {
        if let Some((_, at)) = self.first_crossing(other) {
            return at;
        }
        let mut best = (f64::INFINITY, other.first().unwrap_or(Point::ORIGIN));
        for &p in &self.points {
            let (_, q) = other.nearest(p);
            let d = q.distance_squared(p);
            if d < best.0 {
                best = (d, q);
            }
        }
        for &q in &other.points {
            let (_, p) = self.nearest(q);
            let d = q.distance_squared(p);
            if d < best.0 {
                best = (d, q);
            }
        }
        best.1
    }

    /// The pieces between the sorted distances `cuts` (upstream `cut_multiple`): `cuts.len() + 1`
    /// pieces, `None` for one without length.
    pub(crate) fn cut_multiple(&self, cuts: &[f64]) -> Vec<Option<Self>> {
        let mut sorted = cuts.to_vec();
        sorted.sort_by(f64::total_cmp);
        let mut out = Vec::with_capacity(sorted.len() + 1);
        let mut from = 0.0_f64;
        for &c in &sorted {
            let to = c.clamp(0.0, self.length());
            out.push((to > from).then(|| self.substring(from, to)));
            from = from.max(to);
        }
        let end = self.length();
        out.push((end > from).then(|| self.substring(from, end)));
        out
    }

    fn bounds(&self) -> (Point, Point) {
        let mut lo = Point::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &self.points {
            lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        (lo, hi)
    }
}

fn segment_bounds(a: Point, b: Point) -> (Point, Point) {
    (
        Point::new(a.x.min(b.x), a.y.min(b.y)),
        Point::new(a.x.max(b.x), a.y.max(b.y)),
    )
}

fn boxes_meet(a: (Point, Point), b: (Point, Point)) -> bool {
    const EPS: f64 = 1e-9;
    a.0.x <= b.1.x + EPS && b.0.x <= a.1.x + EPS && a.0.y <= b.1.y + EPS && b.0.y <= a.1.y + EPS
}

/// Interpolates along a line at distances that do not decrease, the same points as
/// [`Line::interpolate`] without its search.
pub(crate) struct Walker<'a> {
    line: &'a Line,
    at: usize,
}

impl Walker<'_> {
    /// The point `distance` along the line, clamped to its ends; `distance` at least the last.
    pub(crate) fn at(&mut self, distance: f64) -> Point {
        let line = self.line;
        let n = line.points.len();
        if n < 2 {
            return line.interpolate(distance);
        }
        let d = distance.clamp(0.0, line.length());
        while self.at < n - 1 && line.arcs[self.at] < d {
            self.at += 1;
        }
        let i = self.at;
        let span = line.arcs[i] - line.arcs[i - 1];
        let t = if span > 0.0 {
            (d - line.arcs[i - 1]) / span
        } else {
            0.0
        };
        line.points[i - 1].lerp(line.points[i], t)
    }
}

/// The point of the segment `a`-`b` nearest to `p`, and its fraction along the segment.
fn closest_on_segment(a: Point, b: Point, p: Point) -> (Point, f64) {
    let ab = b - a;
    let len2 = ab.hypot2();
    if len2 <= 0.0 {
        return (a, 0.0);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    (a + ab * t, t)
}

/// Where the segment `a`-`b` meets `c`-`d`, as the fraction along `a`-`b`.
#[allow(clippy::many_single_char_names)] // the textbook names of the segment intersection
fn segment_crossing(a: Point, b: Point, c: Point, d: Point) -> Option<f64> {
    const EPS: f64 = 1e-12;
    let r: Vec2 = b - a;
    let s: Vec2 = d - c;
    let denom = r.cross(s);
    let qp = c - a;
    if denom.abs() < EPS {
        // Parallel: collinear overlap counts as touching at the first shared point.
        if qp.cross(r).abs() > EPS {
            return None;
        }
        let len2 = r.hypot2();
        if len2 <= 0.0 {
            return (a.distance(c) < 1e-9).then_some(0.0);
        }
        let t0 = qp.dot(r) / len2;
        let t1 = (d - a).dot(r) / len2;
        let (lo, hi) = (t0.min(t1), t0.max(t1));
        return (hi >= 0.0 && lo <= 1.0).then(|| lo.max(0.0));
    }
    let t = qp.cross(s) / denom;
    let u = qp.cross(r) / denom;
    ((-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u))
        .then(|| t.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolate_project_and_cut_measure_along_the_line() {
        let l = Line::new(&[
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
        ]);
        assert_eq!(l.length(), 20.0);
        assert_eq!(l.interpolate(15.0), Point::new(10.0, 5.0));
        assert!((l.project(Point::new(12.0, 4.0)) - 14.0).abs() < 1e-12);
        let pieces = l.cut_multiple(&[5.0, 0.0, 15.0]);
        assert_eq!(pieces.len(), 4);
        assert!(pieces[0].is_none());
        assert!((pieces[2].as_ref().unwrap().length() - 10.0).abs() < 1e-12);
        let cross = Line::new(&[Point::new(5.0, -1.0), Point::new(5.0, 1.0)]);
        assert!(l.intersects(&cross));
        assert_eq!(cross.nearest_on(&l), Point::new(5.0, 0.0));
    }
}
