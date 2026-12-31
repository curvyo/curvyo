// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/fill.py` (`east`, `north`, `intersect_region_with_grating`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The grating of a tatami fill: the area cut by parallel rows, each row's runs inside it, with
//! the row spacing growing toward the end row spacing across the area.

use std::f64::consts::FRAC_PI_2;

use kurbo::{Point, Vec2};

/// One row run: where it begins and ends.
pub(crate) type Segment = (Point, Point);

/// `v` turned by `angle` (upstream `Point.rotate`).
pub(crate) fn rotate(v: Vec2, angle: f64) -> Vec2 {
    let (sin, cos) = libm::sincos(angle);
    Vec2::new(v.x * cos - v.y * sin, v.y * cos + v.x * sin)
}

/// The direction along a row, to the right.
pub(crate) fn east(angle: f64) -> Vec2 {
    rotate(Vec2::new(1.0, 0.0), -angle)
}

/// The direction across the rows.
pub(crate) fn north(angle: f64) -> Vec2 {
    rotate(east(angle), FRAC_PI_2)
}

/// Whether `p` lies inside the even-odd area of `rings`.
pub(super) fn inside(rings: &[Vec<Point>], p: Point) -> bool {
    let mut odd = false;
    for ring in rings {
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if (a.y > p.y) != (b.y > p.y) {
                let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
                if p.x < x {
                    odd = !odd;
                }
            }
        }
    }
    odd
}

/// The runs of the line `p0`, `p1` inside the even-odd area of `rings`, from `p0` on (the
/// port's own scanline clip in place of upstream's shapely intersection).
fn clip_line(rings: &[Vec<Point>], p0: Point, p1: Point) -> Vec<Segment> {
    let along = p1 - p0;
    let length = along.hypot();
    if length == 0.0 {
        return Vec::new();
    }
    let unit = along / length;
    let normal = Vec2::new(-unit.y, unit.x);
    let mut hits = Vec::new();
    for ring in rings {
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let (sa, sb) = ((a - p0).dot(normal), (b - p0).dot(normal));
            if (sa > 0.0) != (sb > 0.0) {
                let crossing = a + (b - a) * (sa / (sa - sb));
                hits.push((crossing - p0).dot(unit).clamp(0.0, length));
            }
        }
    }
    hits.sort_by(f64::total_cmp);
    hits.as_chunks::<2>()
        .0
        .iter()
        .filter(|pair| pair[1] > pair[0])
        .map(|pair| (p0 + unit * pair[0], p0 + unit * pair[1]))
        .collect()
}

/// The bounds `(min, max)` of every point of `rings`.
fn bounds(rings: &[Vec<Point>]) -> Option<(Point, Point)> {
    let mut points = rings.iter().flatten();
    let first = *points.next()?;
    Some(points.fold((first, first), |(lo, hi), p| {
        (
            Point::new(lo.x.min(p.x), lo.y.min(p.y)),
            Point::new(hi.x.max(p.x), hi.y.max(p.y)),
        )
    }))
}

/// One grating line that crosses the area: its index from the first such line and its runs.
pub(crate) struct Row {
    /// The grating line's index, the first line that crosses the area being 0 (`adrs.md` EM22).
    pub(crate) index: usize,
    /// The runs inside the area, nearest the area's top left first.
    pub(crate) runs: Vec<Segment>,
}

/// The rows of the grating at `angle`, `spacing` apart and growing toward `end_spacing` across
/// the area, each with its runs inside the area (upstream `intersect_region_with_grating`,
/// without flip). The rows start at the side the normal points away from: at angle 0 the top of
/// the area on the page (Y down).
pub(crate) fn intersect_region_with_grating(
    rings: &[Vec<Point>],
    angle: f64,
    spacing: f64,
    end_spacing: Option<f64>,
) -> Vec<Row> {
    let Some((lo, hi)) = bounds(rings) else {
        return Vec::new();
    };
    let half_length = lo.distance(hi) / 2.0;
    let direction = rotate(Vec2::new(-1.0, 0.0), -angle);
    let normal = rotate(direction, -FRAC_PI_2);
    let centre = lo.midpoint(hi);
    // The bounds of the area turned by `angle` about the centre: how far the rows reach.
    let (sin, cos) = libm::sincos(angle);
    let turned_y = |p: &Point| centre.y + (p.x - centre.x) * sin + (p.y - centre.y) * cos;
    let (mut start, end) = rings
        .iter()
        .flatten()
        .fold((f64::MAX, f64::MIN), |(a, b), p| {
            (a.min(turned_y(p)), b.max(turned_y(p)))
        });
    start -= centre.y;
    let end = end - centre.y;
    let height = (end - start).abs();
    if height == 0.0 {
        return Vec::new();
    }
    // Rows on whole multiples of the spacing from the origin, so abutting areas line up.
    start -= (start + normal.dot(centre.to_vec2())).rem_euclid(spacing);
    let mut rows = Vec::new();
    let mut line = 0_usize;
    let mut first: Option<usize> = None;
    let mut y = start;
    while y < end {
        let p0 = centre + normal * y + direction * half_length;
        let p1 = centre + normal * y - direction * half_length;
        let mut runs = clip_line(rings, p0, p1);
        if !runs.is_empty() {
            runs.sort_by(|a, b| a.0.distance(lo).total_cmp(&b.0.distance(lo)));
            let index = line - *first.get_or_insert(line);
            rows.push(Row { index, runs });
        }
        line += 1;
        y += match end_spacing {
            Some(end_spacing) => spacing + (end_spacing - spacing) * ((y - start) / height),
            None => spacing,
        };
    }
    rows
}
