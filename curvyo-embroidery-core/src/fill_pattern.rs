//! A fill's Pattern group applied to its rows (`specs/0160-embroidery` criterion 149, `adrs.md`
//! EM49): the motif tiled across the area from its bounding-box corner (Curvyo's own), its
//! crossings with the rows added (the port's Add) or taken by the nearest needle point (Shift,
//! Curvyo's own).

use curvyo_inkstitch_core::{PatternLines, add_pattern_points};
use kurbo::{Point, Vec2};

use crate::fill_area::Ring;
use crate::op_patterns::PatternMode;
use crate::pattern_input::FillPatternInput;

/// The motif's copies over the bounding box of `rings`, from its corner at `spacing` steps.
fn tiled(rings: &[Ring], p: &FillPatternInput) -> Vec<Vec<Point>> {
    let points = || rings.iter().flatten();
    let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
        points().map(|q| q.x).reduce(f64::min),
        points().map(|q| q.y).reduce(f64::min),
        points().map(|q| q.x).reduce(f64::max),
        points().map(|q| q.y).reduce(f64::max),
    ) else {
        return Vec::new();
    };
    let (sx, sy) = (p.spacing.0.max(0.1), p.spacing.1.max(0.1));
    let mut out = Vec::new();
    let mut y = y0;
    while y <= y1 {
        let mut x = x0;
        while x <= x1 {
            let by = Vec2::new(x, y);
            out.extend(
                p.lines
                    .iter()
                    .map(|l| l.iter().map(|&q| q + by).collect::<Vec<_>>()),
            );
            x += sx;
        }
        y += sy;
    }
    out
}

/// `runs` with the fill pattern `p` over the area `rings` (criterion 149): Add puts a needle
/// point at every crossing of a stitch with a tiled motif line; Shift moves the nearer end of
/// the stitch onto the crossing when it lies within `max_stitch / 2` and is no run's end, else
/// adds one.
#[must_use]
pub fn apply_fill_pattern(
    runs: Vec<Vec<Point>>,
    rings: &[Ring],
    p: &FillPatternInput,
    max_stitch: f64,
) -> Vec<Vec<Point>> {
    let lines = PatternLines::new(&tiled(rings, p));
    runs.into_iter()
        .map(|run| match p.mode {
            PatternMode::Add => add_pattern_points(&run, &lines).0,
            PatternMode::Shift => shifted(&run, &lines, max_stitch / 2.0),
        })
        .collect()
}

/// Shift: each crossing taken by the nearer end of its stitch within `reach`, else added.
fn shifted(run: &[Point], lines: &PatternLines, reach: f64) -> Vec<Point> {
    let mut points: Vec<Point> = run.to_vec();
    let mut moved = vec![false; run.len()];
    let mut added: Vec<Vec<Point>> = vec![Vec::new(); run.len()];
    let last = run.len().saturating_sub(1);
    for i in 0..last {
        for c in lines.crossings(run[i], run[i + 1]) {
            let ends = [(i, run[i].distance(c)), (i + 1, run[i + 1].distance(c))];
            let take = ends
                .into_iter()
                .filter(|&(k, d)| d <= reach && k != 0 && k != last && !moved[k])
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match take {
                Some((k, _)) => {
                    points[k] = c;
                    moved[k] = true;
                }
                None => added[i].push(c),
            }
        }
    }
    let mut out = Vec::with_capacity(run.len());
    for (i, p) in points.into_iter().enumerate() {
        out.push(p);
        out.append(&mut added[i]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation_settings::EmbroiderySettings;
    use curvyo_inkstitch_core::{Mm, tatami_fill};

    fn circle(r: f64) -> Vec<Point> {
        (0..=360)
            .map(|k| {
                let a = f64::from(k) * (std::f64::consts::PI / 180.0);
                Point::new(r + r * libm::cos(a), r + r * libm::sin(a))
            })
            .collect()
    }

    fn square(side: f64) -> Ring {
        vec![
            Point::new(0.0, 0.0),
            Point::new(side, 0.0),
            Point::new(side, side),
            Point::new(0.0, side),
        ]
    }

    #[test]
    fn every_row_crossing_of_four_circles_gets_a_needle_point() {
        // Criterion 149: a 40 x 40 mm Tatami at angle 0, Row spacing 0.4 mm, a 10 mm circle
        // tiled at 20 mm.
        let mut t = EmbroiderySettings::default().tatami();
        t.row_spacing = Mm::new(0.4).unwrap();
        let rings = vec![square(40.0)];
        let runs = tatami_fill(&rings, &t);
        let p = FillPatternInput {
            lines: vec![circle(5.0)],
            spacing: (20.0, 20.0),
            mode: PatternMode::Add,
        };
        let lines = PatternLines::new(&tiled(&rings, &p));
        let crossings: usize = runs
            .iter()
            .flat_map(|r| r.windows(2).map(|w| lines.crossings(w[0], w[1]).len()))
            .sum();
        assert!(crossings > 0);
        let before: usize = runs.iter().map(Vec::len).sum();
        let out = apply_fill_pattern(runs, &rings, &p, t.max_stitch.get());
        let after: usize = out.iter().map(Vec::len).sum();
        assert_eq!(after - before, crossings);
        // Every crossing of a row with a circle is a needle point (0.1 mm).
        let centres = [(5.0, 5.0), (25.0, 5.0), (5.0, 25.0), (25.0, 25.0)];
        for run in &out {
            for w in run.windows(2) {
                if (w[0].y - w[1].y).abs() > 1e-9 {
                    continue;
                }
                for &(cx, cy) in &centres {
                    let dy: f64 = w[0].y - cy;
                    if dy.abs() >= 5.0 {
                        continue;
                    }
                    let dx = (25.0 - dy * dy).sqrt();
                    for x in [cx - dx, cx + dx] {
                        let (lo, hi) = (w[0].x.min(w[1].x), w[0].x.max(w[1].x));
                        assert!(
                            !(x > lo + 0.1 && x < hi - 0.1),
                            "a crossing at {x} inside a stitch"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn shift_moves_a_near_needle_point_onto_the_crossing() {
        let line = vec![vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)]];
        let lines = PatternLines::new(&line);
        let run = [
            Point::new(0.0, 5.0),
            Point::new(0.0, 0.5),
            Point::new(0.0, -5.0),
        ];
        let out = shifted(&run, &lines, 1.0);
        assert_eq!(
            out,
            vec![
                Point::new(0.0, 5.0),
                Point::new(0.0, 0.0),
                Point::new(0.0, -5.0)
            ]
        );
    }
}
