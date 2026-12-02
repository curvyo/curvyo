// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces the shapely `intersection`, `area` and `intersects` calls of
// `lib/stitches/utils/cross_stitch.py` and `lib/stitches/tartan_fill.py`; see `NOTICE.md`.

//! Areas cut to bands and boxes: the even-odd area of rings intersected with a band through
//! `i_overlay` on a fixed 0.001 mm grid, a polygon's area inside an axis-aligned box, and a line
//! cut to the inside of rings.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay::{Overlay, ShapeType};
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::i_float::int::point::IntPoint;
use kurbo::Point;

use crate::polygon::Polygon;

/// Grid units per mm: the overlay works in integers so every platform rounds alike.
const SCALE: f64 = 1_000.0;

fn snap(p: Point) -> IntPoint<i64> {
    #[allow(clippy::cast_possible_truncation)] // coordinates of a page, far inside i64
    IntPoint::new((p.x * SCALE).round() as i64, (p.y * SCALE).round() as i64)
}

fn unsnap(p: &IntPoint<i64>) -> Point {
    #[allow(clippy::cast_precision_loss)] // grid units of a page
    Point::new(p.x as f64 / SCALE, p.y as f64 / SCALE)
}

/// The even-odd area of `rings` intersected with the convex polygon `window`, as polygons (each
/// an outline with its holes).
pub(crate) fn intersect(rings: &[Vec<Point>], window: &[Point]) -> Vec<Polygon> {
    let capacity = rings.iter().map(Vec::len).sum::<usize>() + window.len();
    let mut overlay = Overlay::<i64>::new(capacity);
    for ring in rings.iter().filter(|r| r.len() >= 3) {
        let contour: Vec<IntPoint<i64>> = ring.iter().copied().map(snap).collect();
        overlay.add_contour(&contour, ShapeType::Subject);
    }
    let clip: Vec<IntPoint<i64>> = window.iter().copied().map(snap).collect();
    overlay.add_contour(&clip, ShapeType::Clip);
    overlay
        .overlay(OverlayRule::Intersect, FillRule::EvenOdd)
        .into_iter()
        .filter_map(|shape| {
            let mut contours = shape
                .iter()
                .map(|c| c.iter().map(unsnap).collect::<Vec<_>>());
            let exterior = contours.next()?;
            Some(Polygon {
                exterior,
                holes: contours.collect(),
            })
        })
        .collect()
}

/// The union of the boxes `boxes` (each `(min, max)`), as polygons.
pub(crate) fn union_of_boxes(boxes: &[(Point, Point)]) -> Vec<Polygon> {
    let mut overlay = Overlay::<i64>::new(boxes.len() * 4);
    for &(a, b) in boxes {
        let contour = [
            snap(a),
            snap(Point::new(b.x, a.y)),
            snap(b),
            snap(Point::new(a.x, b.y)),
        ];
        overlay.add_contour(&contour, ShapeType::Subject);
    }
    overlay
        .overlay(OverlayRule::Subject, FillRule::NonZero)
        .into_iter()
        .filter_map(|shape| {
            let mut contours = shape
                .iter()
                .map(|c| c.iter().map(unsnap).collect::<Vec<_>>());
            let exterior = contours.next()?;
            Some(Polygon {
                exterior,
                holes: contours.collect(),
            })
        })
        .collect()
}

/// `ring` cut to the half-plane where `inside` holds, `at` giving the crossing of an edge
/// (Sutherland-Hodgman, one side).
fn clip_side(
    ring: &[Point],
    inside: impl Fn(Point) -> bool,
    at: impl Fn(Point, Point) -> Point,
) -> Vec<Point> {
    let mut out = Vec::with_capacity(ring.len() + 2);
    for (i, &b) in ring.iter().enumerate() {
        let a = ring[(i + ring.len() - 1) % ring.len()];
        match (inside(a), inside(b)) {
            (true, true) => out.push(b),
            (true, false) => out.push(at(a, b)),
            (false, true) => {
                out.push(at(a, b));
                out.push(b);
            }
            (false, false) => {}
        }
    }
    out
}

fn x_cut(x: f64) -> impl Fn(Point, Point) -> Point {
    move |a: Point, b: Point| Point::new(x, a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x))
}

/// Twice the signed area of `ring`.
fn double_area(ring: &[Point]) -> f64 {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            a.x * b.y - b.x * a.y
        })
        .sum()
}

/// `ring` cut to the band `x0 <= x <= x1`.
pub(crate) fn ring_in_columns(ring: &[Point], x0: f64, x1: f64) -> Vec<Point> {
    let left = clip_side(ring, |p| p.x >= x0, x_cut(x0));
    clip_side(&left, |p| p.x <= x1, x_cut(x1))
}

/// The area of `polygon` between `x0` and `x1`: the outline's cut less its holes'.
pub(crate) fn area_in_columns(polygon: &Polygon, x0: f64, x1: f64) -> f64 {
    let part = |ring: &[Point]| double_area(&ring_in_columns(ring, x0, x1)).abs() / 2.0;
    part(&polygon.exterior) - polygon.holes.iter().map(|h| part(h)).sum::<f64>()
}

/// The pieces of the segment `a`-`b` inside the even-odd area of `rings`, each as its two ends,
/// in order from `a`.
#[allow(clippy::many_single_char_names)] // the textbook names of the segment intersection
pub(crate) fn segment_inside(rings: &[Vec<Point>], a: Point, b: Point) -> Vec<(Point, Point)> {
    let d = b - a;
    let mut cuts = vec![0.0, 1.0];
    for ring in rings {
        for (i, &p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let e = q - p;
            let denom = d.cross(e);
            if denom.abs() < 1e-15 {
                continue;
            }
            let t = (p - a).cross(e) / denom;
            let u = (p - a).cross(d) / denom;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                cuts.push(t);
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|x, y| (*x - *y).abs() < 1e-12);
    let inside = |p: Point| {
        rings
            .iter()
            .filter(|r| crate::polygon::ring_contains(r, p))
            .count()
            % 2
            == 1
    };
    let mut out: Vec<(Point, Point)> = Vec::new();
    for w in cuts.windows(2) {
        let (from, to) = (a + d * w[0], a + d * w[1]);
        if (w[1] - w[0]) * d.hypot() < 1e-9 || !inside(from.midpoint(to)) {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.1.distance(from) < 1e-9 => last.1 = to,
            _ => out.push((from, to)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, side: f64) -> Vec<Point> {
        vec![
            Point::new(x, y),
            Point::new(x + side, y),
            Point::new(x + side, y + side),
            Point::new(x, y + side),
        ]
    }

    #[test]
    fn a_square_cut_to_a_band_keeps_the_band_s_share_of_its_area() {
        let parts = intersect(&[square(0.0, 0.0, 10.0)], &square(-5.0, 2.0, 20.0)[..]);
        assert_eq!(parts.len(), 1);
        assert!((area_in_columns(&parts[0], 0.0, 4.0) - 32.0).abs() < 1e-6);
    }

    #[test]
    fn a_segment_through_a_ring_with_a_hole_keeps_two_pieces() {
        let rings = [square(0.0, 0.0, 10.0), square(4.0, 4.0, 2.0)];
        let pieces = segment_inside(&rings, Point::new(-1.0, 5.0), Point::new(11.0, 5.0));
        assert_eq!(pieces.len(), 2);
        assert!((pieces[0].0.x - 0.0).abs() < 1e-9 && (pieces[0].1.x - 4.0).abs() < 1e-9);
        assert!((pieces[1].0.x - 6.0).abs() < 1e-9 && (pieces[1].1.x - 10.0).abs() < 1e-9);
    }

    #[test]
    fn two_touching_boxes_are_one_polygon() {
        let parts = union_of_boxes(&[
            (Point::new(0.0, 0.0), Point::new(1.0, 1.0)),
            (Point::new(1.0, 0.0), Point::new(2.0, 1.0)),
        ]);
        assert_eq!(parts.len(), 1);
        assert!((parts[0].area() - 2.0).abs() < 1e-9);
    }
}
