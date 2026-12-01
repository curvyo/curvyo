// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Replaces the shapely `offset_curve`, `polygonize` and `difference` calls of
// `lib/stitches/contour_fill.py` (`_offset_linear_ring`, `_match_polygons_and_holes`); changed for
// Curvyo (see `NOTICE.md`).

//! A polygon with holes moved inward by a distance (its outline shrunk and its holes grown) with
//! round or mitered joins, through `i_overlay` on a fixed 0.001 mm grid in integer math.

use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::style::{LineJoin, OutlineStyle};
use i_overlay::mesh::math::MathMode;
use kurbo::Point;

use crate::polygon::{Polygon, double_area};

/// The fixed scale onto the integer grid: 0.001 mm, so every platform rounds alike.
const SCALE: f64 = 1_000.0;

/// Shapely's `resolution=5` upstream: a quarter circle in 5 steps, 18 degrees.
const ROUND_STEP_RAD: f64 = std::f64::consts::PI / 10.0;

/// Upstream's `mitre_limit=10`: the smallest interior angle that keeps a miter, 2 asin(1/10).
const MITER_MIN_ANGLE_RAD: f64 = 0.200_334_842_323_119_4;

/// How the offset closes a corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// Arcs (upstream's default).
    Round,
    /// Sharp corners, cut where they would reach more than ten times the distance.
    Miter,
}

/// `ring` as the library's contour, wound positive (`outer`) or negative.
fn contour(ring: &[Point], outer: bool) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = ring.iter().map(|p| [p.x, p.y]).collect();
    if (double_area(ring) > 0.0) != outer {
        points.reverse();
    }
    points
}

/// The polygons `polygon` becomes when its outline moves `distance` inward and its holes as far
/// outward; a negative distance grows it. Empty when it vanishes.
pub(crate) fn inset(polygon: &Polygon, distance: f64, join: Join) -> Vec<Polygon> {
    if polygon.exterior.len() < 3 {
        return Vec::new();
    }
    let mut shape = vec![contour(&polygon.exterior, true)];
    shape.extend(
        polygon
            .holes
            .iter()
            .filter(|h| h.len() >= 3)
            .map(|h| contour(h, false)),
    );
    let join = match join {
        Join::Round => LineJoin::Round(ROUND_STEP_RAD),
        Join::Miter => LineJoin::Miter(MITER_MIN_ANGLE_RAD),
    };
    let style = OutlineStyle::new(-distance)
        .line_join(join)
        .math(MathMode::Integer);
    let Ok(shapes) = shape.outline_fixed_scale_as::<i32>(&style, SCALE) else {
        return Vec::new();
    };
    let ring = |c: &Vec<[f64; 2]>| c.iter().map(|p| Point::new(p[0], p[1])).collect::<Vec<_>>();
    shapes
        .iter()
        .filter_map(|s| {
            let (outer, holes) = s.split_first()?;
            Some(Polygon {
                exterior: ring(outer),
                holes: holes.iter().map(ring).collect(),
            })
        })
        .collect()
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
    fn a_square_shrinks_by_the_distance_on_every_side() {
        let p = Polygon {
            exterior: square(0.0, 0.0, 40.0),
            holes: Vec::new(),
        };
        let out = inset(&p, 1.0, Join::Round);
        assert_eq!(out.len(), 1);
        assert!((double_area(&out[0].exterior).abs() / 2.0 - 38.0 * 38.0).abs() < 1e-3);
        assert_eq!(inset(&p, 20.5, Join::Round), Vec::new());
    }

    #[test]
    fn a_hole_grows_while_the_outline_shrinks() {
        let mut hole = square(10.0, 10.0, 10.0);
        hole.reverse();
        let p = Polygon {
            exterior: square(0.0, 0.0, 30.0),
            holes: vec![hole],
        };
        let out = inset(&p, 1.0, Join::Miter);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].holes.len(), 1);
        assert!((double_area(&out[0].holes[0]).abs() / 2.0 - 144.0).abs() < 1e-3);
    }
}
