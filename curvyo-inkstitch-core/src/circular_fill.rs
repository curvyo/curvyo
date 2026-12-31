// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/circular_fill.py` (`circular_fill`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The circular fill (`specs/0160-embroidery` criterion 84): circles around a centre, from beyond
//! the area's farthest point inward, sewn as contour fill's double spiral and cut to the area.

use std::f64::consts::TAU;

use kurbo::Point;

use crate::contour_fill::make_fermat_spiral;
use crate::guided_fill::inside_parts;
use crate::line::Line;
use crate::tatami_fill::{per_polygon, stitched_rows_travel};
use crate::{Mm, RUNNING_TOLERANCE, TravelEnds, running_stitch};

/// Shapely's `buffer` default: 16 segments a quarter circle.
const CIRCLE_SEGMENTS: u32 = 64;

/// The numbers of a circular fill (criterion 84).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circular {
    /// The distance between circles near the centre.
    pub row_spacing: Mm,
    /// The distance the circles grow to at the area's farthest point, if any.
    pub end_row_spacing: Option<Mm>,
    /// The running stitch along the spiral.
    pub stitch_length: Mm,
}

/// The closed circle of `radius` about `centre` (shapely `Point.buffer(radius).exterior`).
fn circle(centre: Point, radius: f64) -> Line {
    let points: Vec<Point> = (0..=CIRCLE_SEGMENTS)
        .map(|k| {
            let a = TAU * f64::from(k % CIRCLE_SEGMENTS) / f64::from(CIRCLE_SEGMENTS);
            Point::new(
                centre.x + radius * libm::cos(a),
                centre.y + radius * libm::sin(a),
            )
        })
        .collect();
    Line::new(&points)
}

/// The circular fill of the even-odd area of `rings` about `centre`: one run of needle points
/// per part of the spiral inside the area, each entered by a jump as the tatami's sections are
/// (`adrs.md` EM21; upstream's travel graph is slice 9).
#[must_use]
pub fn circular_fill(rings: &[Vec<Point>], centre: Point, c: &Circular) -> Vec<Vec<Point>> {
    let spacing = c.row_spacing.get().max(0.1);
    let end_spacing = c.end_row_spacing.map(|e| e.get().max(0.1));
    let length = c.stitch_length;
    // Upstream `hausdorff_distance` of the shape and the centre: its farthest vertex.
    let distance = rings
        .iter()
        .flatten()
        .map(|p| p.distance(centre))
        .fold(0.0, f64::max);
    if distance == 0.0 {
        return Vec::new();
    }
    if spacing > distance {
        let ring = circle(centre, spacing);
        return vec![running_stitch(ring.points(), length, RUNNING_TOLERANCE)];
    }
    let mut circles = vec![circle(centre, 0.1)];
    let stop = distance + end_spacing.unwrap_or(spacing) * 2.0;
    let mut radius = spacing;
    while radius < stop {
        circles.push(circle(centre, radius));
        radius += match end_spacing {
            Some(end) => spacing + (end - spacing) * (radius / distance),
            None => spacing,
        };
    }
    circles.reverse();
    let refs: Vec<&Line> = circles.iter().collect();
    let start = circles[0].first().unwrap_or(centre);
    let spiral = Line::new(&make_fermat_spiral(&refs, length.get().max(0.1), start));
    let closed: Vec<Line> = rings
        .iter()
        .filter(|r| r.len() >= 3)
        .map(|r| {
            let mut points = r.clone();
            points.push(r[0]);
            Line::new(&points)
        })
        .collect();
    inside_parts(&spiral, &closed)
        .into_iter()
        .map(|(from, to)| {
            running_stitch(
                spiral.substring(from, to).points(),
                length,
                RUNNING_TOLERANCE,
            )
        })
        .filter(|run| run.len() >= 2)
        .collect()
}

/// The circular fill of `rings` about `centre` with Travel on (upstream `circular_fill`'s graph
/// and `path_to_stitches`, `adrs.md` EM21, EM41): per polygon the spiral's parts joined by travel
/// with underpath, from `ends.start` to `ends.end`; a spiral in one part stays one run.
#[must_use]
pub fn circular_fill_travel(
    rings: &[Vec<Point>],
    centre: Point,
    c: &Circular,
    ends: TravelEnds,
) -> Vec<Vec<Point>> {
    per_polygon(rings, ends, &mut |shape, ends| {
        let parts = circular_fill(&shape.rings, centre, c);
        if parts.len() <= 1 {
            return parts;
        }
        stitched_rows_travel(shape, &parts, ends, c.stitch_length)
    })
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)] // radii of a few mm
mod tests {
    use super::*;

    fn numbers(spacing: f64) -> Circular {
        Circular {
            row_spacing: Mm::new(spacing).unwrap(),
            end_row_spacing: None,
            stitch_length: Mm::new(2.5).unwrap(),
        }
    }

    fn polygon(centre: Point, r: f64, n: u32) -> Vec<Point> {
        (0..n)
            .map(|k| {
                let a = TAU * f64::from(k) / f64::from(n);
                Point::new(centre.x + r * libm::cos(a), centre.y + r * libm::sin(a))
            })
            .collect()
    }

    #[test]
    fn a_circle_fills_with_rows_one_row_spacing_apart_around_its_centre() {
        // Criterion 84: each arm of upstream's double spiral falls by twice the Row spacing per
        // turn, the two arms interleaved, so the rows lie one Row spacing apart (`plan.md`).
        let centre = Point::new(30.0, 30.0);
        let runs = circular_fill(&[polygon(centre, 20.0, 256)], centre, &numbers(1.0));
        for p in runs.iter().flatten() {
            assert!(p.distance(centre) <= 20.0 + 0.1, "{p:?}");
        }
        // The outermost circle of the spiral runs along the outline and leaves it in slivers;
        // the turns are in the longest part.
        let run = runs.iter().max_by_key(|r| r.len()).unwrap();
        // Per arm: the distance after one turn is 2 mm less (in) or more (out).
        let mut unwrapped = Vec::new();
        let (mut total, mut last) = (0.0_f64, None::<f64>);
        for p in run {
            let a = libm::atan2(p.y - centre.y, p.x - centre.x);
            if let Some(l) = last {
                let mut d = a - l;
                d -= TAU * (d / TAU).round();
                total += d;
            }
            last = Some(a);
            unwrapped.push((total, p.distance(centre)));
        }
        let mut checked = 0;
        for (i, &(a, r)) in unwrapped.iter().enumerate() {
            if !(3.0..19.0).contains(&r) {
                continue;
            }
            let Some(j) = (i + 1..unwrapped.len()).find(|&j| (unwrapped[j].0 - a).abs() >= TAU)
            else {
                continue;
            };
            // Interpolated at exactly one turn.
            let (a0, r0) = unwrapped[j - 1];
            let (a1, r1) = unwrapped[j];
            let target = a + TAU * (a1 - a).signum();
            let r2 = r0 + (r1 - r0) * ((target - a0) / (a1 - a0));
            if !(3.0..19.0).contains(&r2) {
                continue;
            }
            assert!(((r - r2).abs() - 2.0).abs() < 0.05, "{r} then {r2}");
            checked += 1;
        }
        assert!(checked > 50);
        // The rows of both arms together: every needle point is on a 1 mm step circle.
        let mut radii: Vec<f64> = run.iter().map(|p| p.distance(centre)).collect();
        radii.retain(|r| (2.0..19.0).contains(r));
        assert!(
            radii
                .iter()
                .any(|r| (r - r.round()).abs() < 0.05 && r.round() as i64 % 2 == 0)
        );
        assert!(
            radii
                .iter()
                .any(|r| (r - r.round()).abs() < 0.05 && r.round() as i64 % 2 == 1)
        );
    }

    #[test]
    fn a_rectangle_fills_around_the_given_centre_and_stays_inside() {
        let area = vec![vec![
            Point::new(10.0, 20.0),
            Point::new(60.0, 20.0),
            Point::new(60.0, 50.0),
            Point::new(10.0, 50.0),
        ]];
        let runs = circular_fill(&area, Point::new(35.0, 35.0), &numbers(0.5));
        assert!(runs.len() > 1);
        for p in runs.iter().flatten() {
            assert!(
                p.x >= 9.9 && p.x <= 60.1 && p.y >= 19.9 && p.y <= 50.1,
                "{p:?}"
            );
        }
    }
}
