//! Recognises a circle, a regular polygon of 16 or more sides and a rectangle from an item's
//! anchors (`specs/bn46-cnc-flat-and-round-operations` FR7).

use curvyo_document_core::{KAPPA, Point};
use curvyo_geometry_core::OutlineTriple;

use crate::profile_toolpath::ItemOutline;

/// How far a shape may differ from its form, in mm (criteria 17, 34).
pub const FORM_TOLERANCE_MM: f64 = 0.01;
/// The fewest sides of a regular polygon Bore takes as a circle (criterion 17).
pub const MIN_POLYGON_SIDES: usize = 16;

/// A circle in page mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    /// The centre.
    pub centre: Point,
    /// The radius.
    pub radius: f64,
}

/// A rectangle's corners in page mm, in outline order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rectangle {
    /// The four corners; side `k` runs from `corners[k]` to `corners[(k + 1) % 4]`.
    pub corners: [Point; 4],
}

/// The one closed outline's anchors of an item, else `None`.
fn single(outlines: &[ItemOutline]) -> Option<&[OutlineTriple]> {
    match outlines {
        [o] if o.closed => Some(&o.anchors),
        _ => None,
    }
}

fn dist(a: Point, b: Point) -> f64 {
    libm::hypot(a.x - b.x, a.y - b.y)
}

fn straight(a: &OutlineTriple) -> bool {
    libm::hypot(a.1.x, a.1.y) < 1e-6 && libm::hypot(a.2.x, a.2.y) < 1e-6
}

/// The centre of the anchors and the radius when they all lie on one circle.
fn on_circle(anchors: &[OutlineTriple]) -> Option<Circle> {
    #[allow(clippy::cast_precision_loss)] // invariant: a handful of anchors
    let n = anchors.len() as f64;
    let (sx, sy) = anchors
        .iter()
        .fold((0.0, 0.0), |(x, y), a| (x + a.0.x, y + a.0.y));
    let centre = Point::new(sx / n, sy / n);
    let radius = anchors.iter().map(|a| dist(a.0, centre)).sum::<f64>() / n;
    anchors
        .iter()
        .all(|a| (dist(a.0, centre) - radius).abs() <= FORM_TOLERANCE_MM)
        .then_some(Circle { centre, radius })
}

/// The circle `outlines` is, as the primitive builds it: four anchors on a circle with tangent
/// handles of length `KAPPA x r` (an ellipse or an arc fails).
#[must_use]
pub fn circle(outlines: &[ItemOutline]) -> Option<Circle> {
    let anchors = single(outlines)?;
    if anchors.len() != 4 {
        return None;
    }
    let c = on_circle(anchors)?;
    let spaced = (0..4).all(|k| {
        (dist(anchors[k].0, anchors[(k + 1) % 4].0) - c.radius * std::f64::consts::SQRT_2).abs()
            <= FORM_TOLERANCE_MM
    });
    let handles = anchors.iter().all(|a| {
        let radial = (a.0.x - c.centre.x, a.0.y - c.centre.y);
        [a.1, a.2].iter().all(|h| {
            let along = (h.x * radial.0 + h.y * radial.1) / c.radius.max(1e-9);
            (libm::hypot(h.x, h.y) - KAPPA * c.radius).abs() <= FORM_TOLERANCE_MM
                && along.abs() <= FORM_TOLERANCE_MM
        })
    });
    (spaced && handles).then_some(c)
}

/// The circle through the vertices of a regular polygon of at least [`MIN_POLYGON_SIDES`] sides.
#[must_use]
pub fn regular_polygon(outlines: &[ItemOutline]) -> Option<Circle> {
    let anchors = single(outlines)?;
    let n = anchors.len();
    if n < MIN_POLYGON_SIDES || !anchors.iter().all(straight) {
        return None;
    }
    let c = on_circle(anchors)?;
    let side = dist(anchors[0].0, anchors[1].0);
    (0..n)
        .all(|k| (dist(anchors[k].0, anchors[(k + 1) % n].0) - side).abs() <= FORM_TOLERANCE_MM)
        .then_some(c)
}

/// The circle an item is for a Bore: [`circle`] or [`regular_polygon`].
#[must_use]
pub fn round_form(outlines: &[ItemOutline]) -> Option<Circle> {
    circle(outlines).or_else(|| regular_polygon(outlines))
}

/// The rectangle `outlines` is: four straight sides, opposite sides and diagonals equal.
#[must_use]
pub fn rectangle(outlines: &[ItemOutline]) -> Option<Rectangle> {
    let anchors = single(outlines)?;
    if anchors.len() != 4 || !anchors.iter().all(straight) {
        return None;
    }
    let p = |k: usize| anchors[k % 4].0;
    let equal = |a: f64, b: f64| (a - b).abs() <= FORM_TOLERANCE_MM;
    let ok = equal(dist(p(0), p(1)), dist(p(2), p(3)))
        && equal(dist(p(1), p(2)), dist(p(3), p(0)))
        && equal(dist(p(0), p(2)), dist(p(1), p(3)))
        && dist(p(0), p(1)) > FORM_TOLERANCE_MM
        && dist(p(1), p(2)) > FORM_TOLERANCE_MM;
    ok.then(|| Rectangle {
        corners: [p(0), p(1), p(2), p(3)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_document_core::Vec2;

    fn poly(points: &[(f64, f64)]) -> Vec<ItemOutline> {
        vec![ItemOutline {
            anchors: points
                .iter()
                .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
                .collect(),
            closed: true,
        }]
    }

    fn primitive_circle(cx: f64, cy: f64, r: f64) -> Vec<ItemOutline> {
        let k = KAPPA * r;
        vec![ItemOutline {
            anchors: vec![
                (
                    Point::new(cx + r, cy),
                    Vec2::new(0.0, -k),
                    Vec2::new(0.0, k),
                ),
                (
                    Point::new(cx, cy + r),
                    Vec2::new(k, 0.0),
                    Vec2::new(-k, 0.0),
                ),
                (
                    Point::new(cx - r, cy),
                    Vec2::new(0.0, k),
                    Vec2::new(0.0, -k),
                ),
                (
                    Point::new(cx, cy - r),
                    Vec2::new(-k, 0.0),
                    Vec2::new(k, 0.0),
                ),
            ],
            closed: true,
        }]
    }

    #[test]
    fn a_primitive_circle_is_a_circle_and_an_ellipse_is_not() {
        let c = circle(&primitive_circle(10.0, 20.0, 7.0)).unwrap();
        assert!((c.radius - 7.0).abs() < 1e-9 && (c.centre.x - 10.0).abs() < 1e-9);
        let mut e = primitive_circle(0.0, 0.0, 7.0);
        e[0].anchors[0].0 = Point::new(9.0, 0.0);
        assert!(circle(&e).is_none());
    }

    #[test]
    fn a_regular_polygon_of_16_sides_is_a_circle_and_one_of_15_is_not() {
        let ngon = |n: u32| -> Vec<(f64, f64)> {
            (0..n)
                .map(|k| {
                    let a = std::f64::consts::TAU * f64::from(k) / f64::from(n);
                    (5.0 * libm::cos(a), 5.0 * libm::sin(a))
                })
                .collect()
        };
        let c = regular_polygon(&poly(&ngon(16))).unwrap();
        assert!((c.radius - 5.0).abs() < 1e-9);
        assert!(regular_polygon(&poly(&ngon(15))).is_none());
    }

    #[test]
    fn a_rotated_rectangle_is_one_and_a_parallelogram_is_not() {
        let (s, c) = libm::sincos(std::f64::consts::FRAC_PI_6);
        let at = |x: f64, y: f64| (x * c - y * s, x * s + y * c);
        let r = poly(&[at(0.0, 0.0), at(20.0, 0.0), at(20.0, 6.0), at(0.0, 6.0)]);
        assert!(rectangle(&r).is_some());
        let p = poly(&[(0.0, 0.0), (20.0, 0.0), (22.0, 6.0), (2.0, 6.0)]);
        assert!(rectangle(&p).is_none());
    }
}
