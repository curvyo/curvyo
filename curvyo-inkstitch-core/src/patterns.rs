// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/patterns.py` (`_apply_stroke_patterns` with one interval of 1 and
// no offset, `_get_pattern_points`; https://github.com/inkstitch/inkstitch); Copyright (c) 2010
// Authors (see git history); changed for Curvyo (see `NOTICE.md`).

//! A pattern's needle points (`specs/0160-embroidery` criterion 149, `adrs.md` EM49): every
//! crossing of a stitch with a pattern line becomes a needle point, in order along the stitch.

use std::collections::HashMap;

use kurbo::Point;

/// The cell of the lines' grid, in mm.
const CELL_MM: f64 = 2.0;

/// The pattern lines (polylines in mm) sorted into a grid, so a stitch is tested only against
/// the line pieces near it (`adrs.md` EM49: each row tests only the motif copies it crosses).
pub struct PatternLines {
    pieces: Vec<(Point, Point)>,
    cells: HashMap<(i64, i64), Vec<usize>>,
}

#[allow(clippy::cast_possible_truncation)] // a page's cells
fn cell_of(v: f64) -> i64 {
    (v / CELL_MM).floor() as i64
}

impl PatternLines {
    /// The pieces of `lines`.
    #[must_use]
    pub fn new(lines: &[Vec<Point>]) -> Self {
        let mut pieces = Vec::new();
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for line in lines {
            for w in line.windows(2) {
                let i = pieces.len();
                pieces.push((w[0], w[1]));
                for cx in cell_of(w[0].x.min(w[1].x))..=cell_of(w[0].x.max(w[1].x)) {
                    for cy in cell_of(w[0].y.min(w[1].y))..=cell_of(w[0].y.max(w[1].y)) {
                        cells.entry((cx, cy)).or_default().push(i);
                    }
                }
            }
        }
        Self { pieces, cells }
    }

    /// Where the stitch `a`-`b` crosses the lines, sorted by the distance from `a` (upstream
    /// `_get_pattern_points`); a crossing at a shared vertex of two pieces counted once, and its
    /// ends left out (a needle point is there already).
    #[must_use]
    #[allow(clippy::many_single_char_names)] // the textbook names of the segment intersection
    pub fn crossings(&self, a: Point, b: Point) -> Vec<Point> {
        let mut seen: Vec<usize> = Vec::new();
        let mut out: Vec<(f64, Point)> = Vec::new();
        let d = b - a;
        let length = d.hypot();
        if length <= 0.0 {
            return Vec::new();
        }
        for cx in cell_of(a.x.min(b.x))..=cell_of(a.x.max(b.x)) {
            for cy in cell_of(a.y.min(b.y))..=cell_of(a.y.max(b.y)) {
                for &i in self.cells.get(&(cx, cy)).into_iter().flatten() {
                    if seen.contains(&i) {
                        continue;
                    }
                    seen.push(i);
                    let (p, q) = self.pieces[i];
                    let e = q - p;
                    let denom = d.cross(e);
                    if denom == 0.0 {
                        continue;
                    }
                    let t = (p - a).cross(e) / denom;
                    let u = (p - a).cross(d) / denom;
                    if (0.0..=1.0).contains(&u) && t * length > 1e-6 && (1.0 - t) * length > 1e-6 {
                        out.push((t, a + d * t));
                    }
                }
            }
        }
        out.sort_by(|x, y| x.0.total_cmp(&y.0));
        out.dedup_by(|x, y| (x.0 - y.0).abs() * length < 1e-6);
        out.into_iter().map(|(_, p)| p).collect()
    }
}

/// `run` with a needle point added at every crossing of its stitches with `lines` (upstream
/// `_apply_stroke_patterns` at interval 1, offset 0), and how many were added.
#[must_use]
pub fn add_pattern_points(run: &[Point], lines: &PatternLines) -> (Vec<Point>, usize) {
    let mut out = Vec::with_capacity(run.len());
    let mut added = 0;
    for (i, &p) in run.iter().enumerate() {
        out.push(p);
        if let Some(&next) = run.get(i + 1) {
            let points = lines.crossings(p, next);
            added += points.len();
            out.extend(points);
        }
    }
    (out, added)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stitch_across_a_square_gains_its_two_crossings_in_order() {
        let square = vec![
            Point::new(1.0, -1.0),
            Point::new(3.0, -1.0),
            Point::new(3.0, 1.0),
            Point::new(1.0, 1.0),
            Point::new(1.0, -1.0),
        ];
        let lines = PatternLines::new(&[square]);
        let (run, added) =
            add_pattern_points(&[Point::new(0.0, 0.0), Point::new(5.0, 0.0)], &lines);
        assert_eq!(added, 2);
        assert_eq!(
            run,
            vec![
                Point::new(0.0, 0.0),
                Point::new(1.0, 0.0),
                Point::new(3.0, 0.0),
                Point::new(5.0, 0.0)
            ]
        );
    }
}
