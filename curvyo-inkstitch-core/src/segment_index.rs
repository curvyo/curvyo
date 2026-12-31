// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces the shapely `STRtree` query with `crosses` and the `distance` to
// the simplified outline in `lib/stitches/tatami_fill.py` (`process_travel_edges`); see
// `NOTICE.md`.

//! A uniform grid of line segments in mm, answering which segments a segment crosses and how
//! near the nearest one comes (`adrs.md` EM41).

use kurbo::Point;

/// One indexed segment: its ends and the line it belongs to.
#[derive(Debug, Clone, Copy)]
struct Indexed {
    a: Point,
    b: Point,
    line: usize,
    /// Whether `a` and `b` are the line's own first and last point (shapely's line boundary).
    a_is_end: bool,
    b_is_end: bool,
}

/// Segments sorted into square cells.
pub(crate) struct SegmentIndex {
    segments: Vec<Indexed>,
    /// Each line's bounds and its segments' range, for the distance search.
    lines: Vec<((Point, Point), std::ops::Range<usize>)>,
    cell: f64,
    origin: Point,
    columns: usize,
    rows: usize,
    cells: Vec<Vec<usize>>,
    stamp: Vec<u32>,
    round: u32,
}

/// The fraction along `a`-`b` where it meets `c`-`d` and the fraction along `c`-`d`, for a
/// crossing at one point (parallel segments give none).
#[allow(clippy::many_single_char_names)] // the textbook names of the segment intersection
fn meet(a: Point, b: Point, c: Point, d: Point) -> Option<(f64, f64)> {
    let r = b - a;
    let s = d - c;
    let denom = r.cross(s);
    if denom == 0.0 {
        return None;
    }
    let qp = c - a;
    let t = qp.cross(s) / denom;
    let u = qp.cross(r) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some((t, u))
}

/// The distance from `p` to the segment `a`-`b`.
fn point_segment(p: Point, a: Point, b: Point) -> f64 {
    let ab = b - a;
    let len2 = ab.hypot2();
    if len2 <= 0.0 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// The distance between two segments.
fn segment_segment(a: Point, b: Point, c: Point, d: Point) -> f64 {
    if meet(a, b, c, d).is_some() {
        return 0.0;
    }
    point_segment(a, c, d)
        .min(point_segment(b, c, d))
        .min(point_segment(c, a, b))
        .min(point_segment(d, a, b))
}

impl SegmentIndex {
    /// The index of `lines` (polylines in mm) in cells `cell` mm wide.
    pub(crate) fn new(lines: &[&[Point]], cell: f64) -> Self {
        let mut segments = Vec::new();
        let mut ranges = Vec::new();
        for (line, points) in lines.iter().enumerate() {
            let first = segments.len();
            let last = points.len().saturating_sub(2);
            for (i, w) in points.windows(2).enumerate() {
                segments.push(Indexed {
                    a: w[0],
                    b: w[1],
                    line,
                    a_is_end: i == 0,
                    b_is_end: i == last,
                });
            }
            let bounds = points.iter().fold(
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
            );
            ranges.push((bounds, first..segments.len()));
        }
        let mut lo = Point::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for s in &segments {
            for p in [s.a, s.b] {
                lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
                hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
            }
        }
        if segments.is_empty() {
            lo = Point::ORIGIN;
            hi = Point::ORIGIN;
        }
        let cell = cell.max(1e-3);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few hundred cells
        let span = |a: f64, b: f64| ((b - a) / cell).floor() as usize + 1;
        let (columns, rows) = (span(lo.x, hi.x), span(lo.y, hi.y));
        let mut index = Self {
            segments,
            lines: ranges,
            cell,
            origin: lo,
            columns,
            rows,
            cells: vec![Vec::new(); columns * rows],
            stamp: Vec::new(),
            round: 0,
        };
        for i in 0..index.segments.len() {
            let s = index.segments[i];
            let (c0, r0, c1, r1) = index.range(s.a, s.b, 0.0);
            for r in r0..=r1 {
                for c in c0..=c1 {
                    index.cells[r * columns + c].push(i);
                }
            }
        }
        index.stamp = vec![0; index.segments.len()];
        index
    }

    /// The cells the box of `a`, `b` grown by `margin` covers, clamped to the grid.
    fn range(&self, a: Point, b: Point, margin: f64) -> (usize, usize, usize, usize) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to the grid
        let cell_of = |v: f64, o: f64, n: usize| -> usize {
            let k = ((v - o) / self.cell).floor();
            if k <= 0.0 { 0 } else { (k as usize).min(n - 1) }
        };
        (
            cell_of(a.x.min(b.x) - margin, self.origin.x, self.columns),
            cell_of(a.y.min(b.y) - margin, self.origin.y, self.rows),
            cell_of(a.x.max(b.x) + margin, self.origin.x, self.columns),
            cell_of(a.y.max(b.y) + margin, self.origin.y, self.rows),
        )
    }

    /// The lines that the segment `a`-`b` crosses (shapely `crosses`): they meet at a point
    /// inside both, not at an end of either.
    #[allow(clippy::many_single_char_names)] // the textbook names of the segment intersection
    pub(crate) fn crossed_lines(&mut self, a: Point, b: Point) -> Vec<usize> {
        const EPS: f64 = 1e-12;
        self.round += 1;
        let (lo, hi) = (
            Point::new(a.x.min(b.x), a.y.min(b.y)),
            Point::new(a.x.max(b.x), a.y.max(b.y)),
        );
        let (c0, r0, c1, r1) = self.range(a, b, 0.0);
        let mut lines = Vec::new();
        for r in r0..=r1 {
            for c in c0..=c1 {
                for &i in &self.cells[r * self.columns + c] {
                    if self.stamp[i] == self.round {
                        continue;
                    }
                    self.stamp[i] = self.round;
                    let s = self.segments[i];
                    if s.a.x.max(s.b.x) < lo.x
                        || s.a.x.min(s.b.x) > hi.x
                        || s.a.y.max(s.b.y) < lo.y
                        || s.a.y.min(s.b.y) > hi.y
                    {
                        continue;
                    }
                    let Some((t, u)) = meet(a, b, s.a, s.b) else {
                        continue;
                    };
                    let inside_ab = t > EPS && t < 1.0 - EPS;
                    let at_line_end = (s.a_is_end && u <= EPS) || (s.b_is_end && u >= 1.0 - EPS);
                    if inside_ab && !at_line_end && !lines.contains(&s.line) {
                        lines.push(s.line);
                    }
                }
            }
        }
        lines
    }

    /// The distance from the segment `a`-`b` to the nearest indexed segment: the lines in order
    /// of how near their bounds come, until no bounds come nearer than the best.
    pub(crate) fn distance(&self, a: Point, b: Point) -> f64 {
        let (lo, hi) = (
            Point::new(a.x.min(b.x), a.y.min(b.y)),
            Point::new(a.x.max(b.x), a.y.max(b.y)),
        );
        let gap = |(blo, bhi): (Point, Point)| {
            let dx = (blo.x - hi.x).max(lo.x - bhi.x).max(0.0);
            let dy = (blo.y - hi.y).max(lo.y - bhi.y).max(0.0);
            libm::hypot(dx, dy)
        };
        let mut order: Vec<(f64, usize)> = self
            .lines
            .iter()
            .enumerate()
            .map(|(i, (bounds, _))| (gap(*bounds), i))
            .collect();
        order.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut best = f64::INFINITY;
        for (lower, i) in order {
            if lower >= best {
                break;
            }
            for s in &self.segments[self.lines[i].1.clone()] {
                best = best.min(segment_segment(a, b, s.a, s.b));
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn a_segment_crosses_a_row_inside_and_not_at_its_end() {
        let rows: [&[Point]; 2] = [&[p(0.0, 0.0), p(10.0, 0.0)], &[p(0.0, 5.0), p(10.0, 5.0)]];
        let mut index = SegmentIndex::new(&rows, 2.0);
        assert_eq!(index.crossed_lines(p(5.0, -1.0), p(5.0, 6.0)), vec![0, 1]);
        assert_eq!(
            index.crossed_lines(p(10.0, -1.0), p(10.0, 1.0)),
            Vec::<usize>::new()
        );
        assert_eq!(
            index.crossed_lines(p(5.0, 0.0), p(5.0, 3.0)),
            Vec::<usize>::new()
        );
        assert!((index.distance(p(3.0, 2.0), p(4.0, 2.0)) - 2.0).abs() < 1e-12);
        assert!((index.distance(p(3.0, 40.0), p(4.0, 40.0)) - 35.0).abs() < 1e-12);
    }
}
