// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces the shapely `Polygon` construction, `area`, `centroid` and
// `contains` that `lib/stitches/contour_fill.py` relies on; see `NOTICE.md`.

//! Polygons with holes in mm: the even-odd rings of an item grouped into outlines and their
//! holes, with area, centroid and point-in-ring.

use kurbo::Point;

/// A polygon in mm: its outline and its holes, each an open ring (the last point is not the
/// first again).
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Polygon {
    pub(crate) exterior: Vec<Point>,
    pub(crate) holes: Vec<Vec<Point>>,
}

/// Twice the signed area of `ring` (positive counter-clockwise with Y up).
pub(crate) fn double_area(ring: &[Point]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum()
}

/// Whether `p` lies inside the ring (even-odd).
pub(crate) fn ring_contains(ring: &[Point], p: Point) -> bool {
    let mut odd = false;
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < x {
                odd = !odd;
            }
        }
    }
    odd
}

/// The centroid of the area of `ring` (its first point when it has none).
pub(crate) fn ring_centroid(ring: &[Point]) -> Point {
    let n = ring.len();
    let (mut cx, mut cy, mut a2) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (p, q) = (ring[i], ring[(i + 1) % n]);
        let cross = p.x * q.y - q.x * p.y;
        a2 += cross;
        cx += (p.x + q.x) * cross;
        cy += (p.y + q.y) * cross;
    }
    if a2 == 0.0 {
        return ring.first().copied().unwrap_or(Point::ORIGIN);
    }
    Point::new(cx / (3.0 * a2), cy / (3.0 * a2))
}

impl Polygon {
    /// The area: the outline's less the holes'.
    pub(crate) fn area(&self) -> f64 {
        (double_area(&self.exterior).abs()
            - self.holes.iter().map(|h| double_area(h).abs()).sum::<f64>())
            / 2.0
    }
}

/// The even-odd area of `rings` as polygons: a ring inside an even number of others is an
/// outline, one inside an odd number a hole of the smallest outline around it. Rings are taken
/// not to cross (flattened outlines of one item).
pub(crate) fn polygons(rings: &[Vec<Point>]) -> Vec<Polygon> {
    let rings: Vec<&Vec<Point>> = rings.iter().filter(|r| r.len() >= 3).collect();
    let inside_of = |i: usize| -> Vec<usize> {
        (0..rings.len())
            .filter(|&j| j != i && ring_contains(rings[j], rings[i][0]))
            .collect()
    };
    let depths: Vec<Vec<usize>> = (0..rings.len()).map(inside_of).collect();
    let mut out: Vec<(usize, Polygon)> = Vec::new();
    for (i, around) in depths.iter().enumerate() {
        if around.len() % 2 == 0 {
            out.push((
                i,
                Polygon {
                    exterior: rings[i].clone(),
                    holes: Vec::new(),
                },
            ));
        }
    }
    for (i, around) in depths.iter().enumerate() {
        if around.len() % 2 == 1 {
            let owner = around
                .iter()
                .filter(|&&j| depths[j].len() + 1 == around.len())
                .min_by(|&&a, &&b| {
                    double_area(rings[a])
                        .abs()
                        .total_cmp(&double_area(rings[b]).abs())
                });
            if let Some(&j) = owner
                && let Some((_, polygon)) = out.iter_mut().find(|(k, _)| *k == j)
            {
                polygon.holes.push(rings[i].clone());
            }
        }
    }
    out.into_iter().map(|(_, p)| p).collect()
}
