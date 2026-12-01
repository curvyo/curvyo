// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/utils/clamp_path.py` (`segments_to_path`, `fix_starting_point`,
// `adjust_line_end`, `find_border`, `clamp_fully_external_path`, `clamp_path_to_polygon`,
// `_clamp_path`; https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git
// history); changed for Curvyo (see `NOTICE.md`).

//! A travel path kept inside its area: the parts that leave it are replaced by the shorter way
//! along the outline between where the path left and where it came back.

use kurbo::Point;

use crate::line::Line;
use crate::polygon::ring_contains;
use crate::units::PX_MM;

/// Upstream's 0.01 px: the gap that still counts as one point, and the size of the cut points.
const TOUCH_MM: f64 = 0.01 * PX_MM;
/// A hole shorter than this (upstream 0.1 px) is no border.
const MIN_BORDER_MM: f64 = 0.1 * PX_MM;
/// Upstream's 1e-9 buffer of the polygon for its `contains` checks.
const BUFFER_MM: f64 = 1e-9;

/// The area's outlines: closed lines, the outer one first, then the holes; and the outline
/// segments near the path, the only ones it can meet.
struct Area<'a> {
    outlines: &'a [Line],
    bounds: Vec<(Point, Point)>,
    near: Vec<(Point, Point)>,
}

fn bounds_of(points: &[Point]) -> (Point, Point) {
    points.iter().fold(
        (
            Point::new(f64::INFINITY, f64::INFINITY),
            Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
        ),
        |(lo, hi), p| {
            (
                Point::new(lo.x.min(p.x), lo.y.min(p.y)),
                Point::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    )
}

impl Area<'_> {
    /// Whether `p` lies inside the area or within the buffer of its outline.
    fn contains(&self, p: Point) -> bool {
        let inside = self
            .outlines
            .iter()
            .zip(&self.bounds)
            .filter(|(l, b)| {
                p.x >= b.0.x
                    && p.x <= b.1.x
                    && p.y >= b.0.y
                    && p.y <= b.1.y
                    && ring_contains(&l.points()[..l.points().len().saturating_sub(1)], p)
            })
            .count()
            % 2
            == 1;
        inside || self.on_outline(p, BUFFER_MM)
    }

    fn on_outline(&self, p: Point, within: f64) -> bool {
        self.outlines
            .iter()
            .zip(&self.bounds)
            .filter(|(_, b)| {
                p.x >= b.0.x - within
                    && p.x <= b.1.x + within
                    && p.y >= b.0.y - within
                    && p.y <= b.1.y + within
            })
            .any(|(l, _)| l.nearest(p).1.distance(p) <= within)
    }

    /// Where the segment `a`-`b` meets the outline, as fractions along it: one per crossing or
    /// touch, both ends of a stretch along the outline.
    fn cuts(&self, a: Point, b: Point, out: &mut Vec<f64>) {
        out.clear();
        let seg = bounds_of(&[a, b]);
        for &(c, d) in &self.near {
            if seg.1.x < c.x.min(d.x)
                || seg.0.x > c.x.max(d.x)
                || seg.1.y < c.y.min(d.y)
                || seg.0.y > c.y.max(d.y)
            {
                continue;
            }
            hits(a, b, c, d, out);
        }
    }
}

/// The outline segments whose bounds meet `bounds`.
fn near_segments(
    outlines: &[Line],
    ring_bounds: &[(Point, Point)],
    bounds: (Point, Point),
) -> Vec<(Point, Point)> {
    let meets = |b: (Point, Point)| {
        b.1.x >= bounds.0.x && b.0.x <= bounds.1.x && b.1.y >= bounds.0.y && b.0.y <= bounds.1.y
    };
    let mut out = Vec::new();
    for (line, ring) in outlines.iter().zip(ring_bounds) {
        if !meets(*ring) {
            continue;
        }
        for w in line.points().windows(2) {
            if meets(bounds_of(&[w[0], w[1]])) {
                out.push((w[0], w[1]));
            }
        }
    }
    out
}

/// The fractions along `a`-`b` where it meets `c`-`d`: the point of a crossing or touch, or the
/// two ends of a collinear overlap.
#[allow(clippy::many_single_char_names)] // the textbook names of the segment intersection
fn hits(a: Point, b: Point, c: Point, d: Point, out: &mut Vec<f64>) {
    const EPS: f64 = 1e-12;
    let r = b - a;
    let s = d - c;
    let denom = r.cross(s);
    let qp = c - a;
    let len2 = r.hypot2();
    if len2 <= 0.0 {
        return;
    }
    if denom.abs() <= EPS * len2.sqrt() * s.hypot() {
        if qp.cross(r).abs() > EPS * len2 {
            return;
        }
        let t0 = qp.dot(r) / len2;
        let t1 = (d - a).dot(r) / len2;
        let (lo, hi) = (t0.min(t1).max(0.0), t0.max(t1).min(1.0));
        if lo <= hi {
            out.push(lo);
            out.push(hi);
        }
        return;
    }
    let t = qp.cross(s) / denom;
    let u = qp.cross(r) / denom;
    if (-EPS..=1.0 + EPS).contains(&t) && (-EPS..=1.0 + EPS).contains(&u) {
        out.push(t.clamp(0.0, 1.0));
    }
}

/// The parts of `path` off the outline, split where it meets the outline (shapely
/// `LineString(path).difference(polygon.boundary)`).
fn split(path: &[Point], area: &Area<'_>) -> Vec<Vec<Point>> {
    let mut pieces: Vec<Vec<Point>> = Vec::new();
    let mut current: Vec<Point> = vec![path[0]];
    let close = |current: &mut Vec<Point>, at: Point, pieces: &mut Vec<Vec<Point>>| {
        current.push(at);
        let piece = std::mem::replace(current, vec![at]);
        let length: f64 = piece.windows(2).map(|w| w[0].distance(w[1])).sum();
        if length <= 0.0 {
            return;
        }
        // A part along the outline is taken away by the difference.
        let k = piece.windows(2).position(|w| w[0] != w[1]).unwrap_or(0);
        let mid = piece[k].midpoint(piece[k + 1]);
        if !area.on_outline(mid, BUFFER_MM) {
            pieces.push(piece);
        }
    };
    let mut cuts = Vec::new();
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        area.cuts(a, b, &mut cuts);
        if cuts.is_empty() {
            if current.last() != Some(&b) {
                current.push(b);
            }
            continue;
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|x, y| (*x - *y).abs() <= 1e-12);
        for &t in &cuts {
            if t <= 0.0 {
                continue;
            }
            let at = if t >= 1.0 { b } else { a.lerp(b, t) };
            close(&mut current, at, &mut pieces);
        }
        if current.last() != Some(&b) {
            current.push(b);
        }
    }
    if current.len() >= 2 {
        let last = current.pop().unwrap_or(path[0]);
        close(&mut current, last, &mut pieces);
    }
    pieces
}

/// The two arcs of the closed `ring` between the distances `s1` and `s2` along it, the one that
/// does not pass the ring's start first (upstream `fix_starting_point`).
fn arcs(ring: &Line, s1: f64, s2: f64) -> [Vec<Point>; 2] {
    let (lo, hi) = (s1.min(s2), s1.max(s2));
    let inner = ring.substring(lo, hi).points().to_vec();
    let mut outer = ring.substring(hi, ring.length()).points().to_vec();
    outer.extend(ring.substring(0.0, lo).points().iter().skip(1));
    [inner, outer]
}

fn length(points: &[Point]) -> f64 {
    points.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The shorter arc of `ring` between `from` and `to`, ending nearest `end` (upstream
/// `adjust_line_end`).
fn shorter_arc(ring: &Line, from: Point, to: Point, end: Point) -> Vec<Point> {
    let [inner, outer] = arcs(ring, ring.project(from), ring.project(to));
    let mut shorter = if length(&outer) < length(&inner) {
        outer
    } else {
        inner
    };
    let (Some(&first), Some(&last)) = (shorter.first(), shorter.last()) else {
        return shorter;
    };
    if last.distance(end) >= first.distance(end) {
        shorter.reverse();
    }
    shorter
}

/// The ring the exit point lies on: a hole it touches, else the outline (upstream `find_border`).
fn find_border<'a>(area: &Area<'a>, p: Point) -> &'a Line {
    area.outlines
        .iter()
        .zip(&area.bounds)
        .skip(1)
        .find(|(hole, b)| {
            p.x >= b.0.x - TOUCH_MM
                && p.x <= b.1.x + TOUCH_MM
                && p.y >= b.0.y - TOUCH_MM
                && p.y <= b.1.y + TOUCH_MM
                && hole.length() > MIN_BORDER_MM
                && hole.nearest(p).1.distance(p) <= TOUCH_MM
        })
        .map_or(&area.outlines[0], |(hole, _)| hole)
}

/// The parts inside the area, joined along the outline where the path left it (upstream
/// `_clamp_path` with `check_distance`).
fn clamp_parts(parts: &[Vec<Point>], area: &Area<'_>) -> Vec<Vec<Point>> {
    let mut last_inside: Option<Point> = None;
    let mut was_inside = false;
    let mut result = Vec::new();
    for part in parts {
        let k = part.windows(2).position(|w| w[0] != w[1]);
        let probe = k.map_or(part[0], |k| part[k].midpoint(part[k + 1]));
        if !area.contains(probe) {
            was_inside = false;
            continue;
        }
        let start = part[0];
        if let Some(exit) = last_inside
            && (!was_inside || exit.distance(start) > TOUCH_MM)
        {
            // The two cut squares (upstream's 0.01 px buffers with one segment per quarter)
            // touch when the points are within 0.02 px in the taxicab sense.
            let apart = (exit.x - start.x).abs() + (exit.y - start.y).abs() > 2.0 * TOUCH_MM;
            if apart {
                result.push(shorter_arc(find_border(area, exit), exit, start, start));
            }
        }
        result.push(part.clone());
        was_inside = true;
        last_inside = part.last().copied();
    }
    result
}

/// `path` kept inside the area of `outlines` (closed, the outer one first; upstream
/// `clamp_path_to_polygon`): unchanged when it stays inside, else each part outside replaced by
/// the shorter way along the outline.
pub(crate) fn clamp_path_to_polygon(path: &[Point], outlines: &[Line]) -> Vec<Point> {
    let (Some(&start), Some(&end)) = (path.first(), path.last()) else {
        return Vec::new();
    };
    if outlines.is_empty() {
        return path.to_vec();
    }
    let bounds: Vec<(Point, Point)> = outlines.iter().map(|l| bounds_of(l.points())).collect();
    let near = near_segments(outlines, &bounds, bounds_of(path));
    let area = Area {
        outlines,
        bounds,
        near,
    };
    let pieces = split(path, &area);
    if pieces.len() == 1 {
        let piece = &pieces[0];
        let k = piece.windows(2).position(|w| w[0] != w[1]).unwrap_or(0);
        if area.contains(piece[k].midpoint(piece[k + 1])) {
            return path.to_vec();
        }
    }
    let mut parts = vec![vec![start]];
    parts.extend(pieces);
    parts.push(vec![end]);
    let clamped = clamp_parts(&parts, &area);
    if clamped.is_empty() {
        // Upstream `clamp_fully_external_path`: along the outline, ending near the start.
        let ring = &outlines[0];
        let from = ring.nearest(start).1;
        let to = ring.nearest(end).1;
        return shorter_arc(ring, from, to, start);
    }
    let mut out = vec![clamped[0][0]];
    for part in &clamped {
        out.extend(part.iter().skip(1));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closed(points: &[(f64, f64)]) -> Line {
        let mut p: Vec<Point> = points.iter().map(|&(x, y)| Point::new(x, y)).collect();
        p.push(p[0]);
        Line::new(&p)
    }

    #[test]
    fn a_path_inside_stays_and_one_through_a_hole_goes_round_it() {
        let outer = closed(&[(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)]);
        let hole = closed(&[(15.0, 15.0), (15.0, 25.0), (25.0, 25.0), (25.0, 15.0)]);
        let outlines = [outer, hole];
        let inside = [Point::new(5.0, 5.0), Point::new(10.0, 30.0)];
        assert_eq!(clamp_path_to_polygon(&inside, &outlines), inside.to_vec());
        let through = [Point::new(5.0, 20.0), Point::new(35.0, 20.0)];
        let clamped = clamp_path_to_polygon(&through, &outlines);
        assert_eq!(clamped.first(), Some(&through[0]));
        assert_eq!(clamped.last(), Some(&through[1]));
        for w in clamped.windows(2) {
            let mid = w[0].midpoint(w[1]);
            assert!(
                !(mid.x > 15.01 && mid.x < 24.99 && mid.y > 15.01 && mid.y < 24.99),
                "{mid:?}"
            );
        }
        assert!(clamped.len() > 3);
    }
}
