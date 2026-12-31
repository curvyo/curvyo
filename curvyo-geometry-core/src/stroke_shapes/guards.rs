//! The checks a fitted closed shape passes after its band (ADR 0095 amendment H1, Proposals
//! beyond criterion 4): its gap hides no dent, and a conic lacks almost nothing of its hull.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Angle, Point};

use super::{
    Bands, DENT_SHARE, DrawnShape, FIT_SHARE, GAP_BANDS, STAR_POINTS, closing, ring_distance,
};

/// The gap's chord is tested every this many mm.
const GAP_STEP_MM: f64 = 0.5;
/// The points a conic's outline is tested with along a gap.
const CONIC_OUTLINE_POINTS: usize = 360;

/// The point `(along, across)` of a frame turned by `rotation` about `centre`.
fn turned(centre: Point, rotation: Angle, along: f64, across: f64) -> Point {
    let (sin, cos) = libm::sincos(rotation.as_radians());
    Point::new(
        centre.x + along * cos - across * sin,
        centre.y + along * sin + across * cos,
    )
}

/// Whether the ring of a conic `shape` encloses nearly its own convex hull: the hull's extra
/// area is at most [`DENT_SHARE`] of the band times the perimeter (a bean is no ellipse).
pub(super) fn has_no_dent(ring: &[Point], shape: &DrawnShape) -> bool {
    let outline = outline_points(shape);
    let (w, h) = closing::extent(&outline);
    let band = Bands::of(w.max(h), FIT_SHARE).max;
    let hull = crate::convex_hull::convex_hull(ring);
    let perimeter = closing::path_length(ring);
    closing::signed_area(&hull).abs() - closing::signed_area(ring).abs()
        <= DENT_SHARE * band * perimeter
}

/// Whether the chord that closes the ring's gap lies within [`GAP_BANDS`] bands of `shape`'s
/// outline: a gap does not hide a dent.
pub(super) fn bridges_its_gap(ring: &[Point], shape: &DrawnShape) -> bool {
    let outline = outline_points(shape);
    let (w, h) = closing::extent(&outline);
    let band = GAP_BANDS * Bands::of(w.max(h), FIT_SHARE).max;
    let (from, to) = (ring[ring.len() - 1], ring[0]);
    let gap = libm::hypot(to.x - from.x, to.y - from.y);
    // invariant: the gap is shorter than the stroke, so the count is small and positive.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = (gap / GAP_STEP_MM).ceil().max(1.0) as usize;
    (0..=steps).all(|step| {
        #[allow(clippy::cast_precision_loss)]
        let part = step as f64 / steps as f64;
        let point = Point::new(
            from.x + part * (to.x - from.x),
            from.y + part * (to.y - from.y),
        );
        ring_distance(point, &outline) <= band
    })
}

/// The closed outline of a closed `shape` as a polygon (a conic by [`CONIC_OUTLINE_POINTS`]
/// points); empty for a line or an arc.
pub(super) fn outline_points(shape: &DrawnShape) -> Vec<Point> {
    let ring = |count: usize, at: &dyn Fn(f64) -> Point| -> Vec<Point> {
        (0..count)
            .map(|k| {
                #[allow(clippy::cast_precision_loss)]
                let t = std::f64::consts::TAU * k as f64 / count as f64;
                at(t)
            })
            .collect()
    };
    match *shape {
        DrawnShape::Line { .. } | DrawnShape::Arc { .. } => Vec::new(),
        DrawnShape::Ellipse {
            centre,
            rx,
            ry,
            rotation,
        } => ring(CONIC_OUTLINE_POINTS, &|param| {
            turned(
                centre,
                rotation,
                rx.as_mm() * libm::cos(param),
                ry.as_mm() * libm::sin(param),
            )
        }),
        DrawnShape::Rect {
            centre,
            width,
            height,
            rotation,
        } => {
            let (hw, hh) = (width.as_mm() / 2.0, height.as_mm() / 2.0);
            [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
                .iter()
                .map(|&(along, across)| turned(centre, rotation, along, across))
                .collect()
        }
        DrawnShape::Polygon {
            centre,
            radius,
            angle,
            points,
        } => {
            let reach = radius.as_mm();
            ring(points as usize, &|param| {
                let towards = angle.as_radians() + param;
                Point::new(
                    centre.x + reach * libm::cos(towards),
                    centre.y + reach * libm::sin(towards),
                )
            })
        }
        DrawnShape::Star {
            centre,
            radius,
            angle,
            ratio,
        } => {
            let count = 2 * STAR_POINTS;
            (0..count)
                .map(|k| {
                    #[allow(clippy::cast_precision_loss)]
                    let towards =
                        angle.as_radians() + std::f64::consts::PI * k as f64 / STAR_POINTS as f64;
                    let reach = radius.as_mm() * if k % 2 == 0 { 1.0 } else { ratio };
                    Point::new(
                        centre.x + reach * libm::cos(towards),
                        centre.y + reach * libm::sin(towards),
                    )
                })
                .collect()
        }
    }
}
