//! Regular polygons and five-point stars fitted to the corners of a drawn ring (ADR 0095
//! amendment H1, criteria 5, 7, 8).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Angle, Length, Point};

use super::{
    Bands, DrawnShape, FIT_SHARE, REGULAR_SHARE, SIDE_BULGE_SHARE, STAR_FIT_SHARE, STAR_POINTS,
    STAR_RATIO, area_agrees, closing, ring_distance, snapped,
};

/// The mean of `points`.
fn centroid(points: &[Point]) -> Point {
    #[allow(clippy::cast_precision_loss)]
    let n = points.len() as f64;
    Point::new(
        points.iter().map(|p| p.x).sum::<f64>() / n,
        points.iter().map(|p| p.y).sum::<f64>() / n,
    )
}

/// Whether every value lies within [`REGULAR_SHARE`] of `expected`.
fn all_near(values: impl IntoIterator<Item = f64>, expected: f64) -> bool {
    values
        .into_iter()
        .all(|v| (v - expected).abs() <= REGULAR_SHARE * expected.abs())
}

fn mean(values: &[f64]) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let n = values.len().max(1) as f64;
    values.iter().sum::<f64>() / n
}

/// The vertices at `radii` (cycled) from `centre`, vertex 0 at `angle0`, `count` vertices
/// equally spaced in the direction of increasing angle.
fn vertices(centre: Point, radii: &[f64], angle0: f64, count: usize) -> Vec<Point> {
    #[allow(clippy::cast_precision_loss)]
    let step = std::f64::consts::TAU / count as f64;
    (0..count)
        .map(|k| {
            #[allow(clippy::cast_precision_loss)]
            let theta = angle0 + step * k as f64;
            let r = radii[k % radii.len()];
            Point::new(
                centre.x + r * libm::cos(theta),
                centre.y + r * libm::sin(theta),
            )
        })
        .collect()
}

/// The longer side of the axis-aligned box of `points`.
fn longer_side(points: &[Point]) -> f64 {
    let (w, h) = closing::extent(points);
    w.max(h)
}

/// Whether the outline through `outline` holds `ring` within the bands of `share` and covers its
/// area.
fn outline_fits(ring: &[Point], outline: &[Point], share: f64) -> bool {
    let bands = Bands::of(longer_side(outline), share);
    let n = outline.len();
    let perimeter: f64 = (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            libm::hypot(b.x - a.x, b.y - a.y)
        })
        .sum();
    let area = closing::signed_area(outline).abs();
    bands.hold(ring, |p| ring_distance(p, outline)) && area_agrees(ring, area, perimeter, bands.max)
}

/// The interior angles of the closed polygon through `corners`, radians, or `None` when it is
/// not convex.
fn interior_angles(corners: &[Point]) -> Option<Vec<f64>> {
    let n = corners.len();
    let mut turning: Option<bool> = None;
    let mut angles = Vec::with_capacity(n);
    for i in 0..n {
        let (prev, here, next) = (corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n]);
        let (ax, ay) = (prev.x - here.x, prev.y - here.y);
        let (bx, by) = (next.x - here.x, next.y - here.y);
        let cross = ax * by - ay * bx;
        let left = cross > 0.0;
        if turning.is_some_and(|t| t != left) {
            return None;
        }
        turning = Some(left);
        angles.push(libm::atan2(cross.abs(), ax * bx + ay * by));
    }
    Some(angles)
}

/// The side lengths of the closed polygon through `corners`.
fn side_lengths(corners: &[Point]) -> Vec<f64> {
    let n = corners.len();
    (0..n)
        .map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % n]);
            libm::hypot(b.x - a.x, b.y - a.y)
        })
        .collect()
}

/// Whether four corners make a convex quadrilateral with right angles and equal opposite sides
/// within [`REGULAR_SHARE`] (a trapezoid or a kite is no rectangle).
pub(super) fn four_square_corners(corners: &[Point]) -> bool {
    let Some(angles) = interior_angles(corners) else {
        return false;
    };
    let sides = side_lengths(corners);
    let pair = |a: f64, b: f64| (a - b).abs() <= REGULAR_SHARE * a.max(b);
    all_near(angles, std::f64::consts::FRAC_PI_2)
        && pair(sides[0], sides[2])
        && pair(sides[1], sides[3])
}

/// A regular polygon through the `corners` of `ring` (3, 5 or 6 of them; criterion 5): equal
/// sides and equal angles within [`REGULAR_SHARE`], convex, vertex 0 at the stroke's first
/// corner unless it is within the snap of an upright one (criterion 7).
pub(super) fn polygon(ring: &[Point], corners: &[Point]) -> Option<DrawnShape> {
    let n = corners.len();
    let sides = side_lengths(corners);
    if !all_near(sides.iter().copied(), mean(&sides)) {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let interior = std::f64::consts::PI - std::f64::consts::TAU / n as f64;
    if !all_near(interior_angles(corners)?, interior) {
        return None;
    }
    let centre = centroid(corners);
    let radii: Vec<f64> = corners
        .iter()
        .map(|c| libm::hypot(c.x - centre.x, c.y - centre.y))
        .collect();
    let radius = mean(&radii);
    let first = libm::atan2(corners[0].y - centre.y, corners[0].x - centre.x);
    #[allow(clippy::cast_precision_loss)]
    let angle = snapped(
        first,
        -std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI / n as f64,
    );
    let outline = vertices(centre, &[radius], angle, n);
    outline_fits(ring, &outline, FIT_SHARE).then(|| DrawnShape::Polygon {
        centre,
        radius: Length::from_mm(radius),
        angle: Angle::from_radians(Angle::from_radians(angle).normalized().as_radians()),
        // invariant: n is between 3 and TIMED_POLYGON_POINTS here.
        #[allow(clippy::cast_possible_truncation)]
        points: n as u32,
    })
}

/// Whether the sides of a polygon `shape` hold `ring` straight: the tips lie out from the
/// polygon by at most [`SIDE_BULGE_SHARE`] of the way to its circumcircle, summed over the ring
/// (a hand's jitter scatters both ways, an arc bulges all along). Any other kind passes.
pub(super) fn sides_are_straight(ring: &[Point], shape: &DrawnShape) -> bool {
    let DrawnShape::Polygon {
        centre,
        radius,
        angle,
        points,
    } = *shape
    else {
        return true;
    };
    let step = std::f64::consts::TAU / f64::from(points);
    let radius = radius.as_mm();
    let apothem = radius * libm::cos(step / 2.0);
    let (mut out, mut room) = (0.0, 0.0);
    for p in ring {
        let towards = libm::atan2(p.y - centre.y, p.x - centre.x) - angle.as_radians();
        // The angle from the middle of the side this ray crosses.
        let off = towards.rem_euclid(step) - step / 2.0;
        let polygon = apothem / libm::cos(off);
        out += libm::hypot(p.x - centre.x, p.y - centre.y) - polygon;
        room += radius - polygon;
    }
    out <= SIDE_BULGE_SHARE * room
}

/// A five-point star through the ten `corners` of `ring` (criterion 5): outer and inner corners
/// alternate, each set within [`REGULAR_SHARE`] of its mean radius and equally spaced, the
/// ratio within [`STAR_RATIO`]; the first outer corner gives the turn unless an upright one is
/// within the snap.
pub(super) fn star(ring: &[Point], corners: &[Point]) -> Option<DrawnShape> {
    let centre = centroid(corners);
    let radii: Vec<f64> = corners
        .iter()
        .map(|c| libm::hypot(c.x - centre.x, c.y - centre.y))
        .collect();
    let even: Vec<f64> = radii.iter().step_by(2).copied().collect();
    let odd: Vec<f64> = radii.iter().skip(1).step_by(2).copied().collect();
    let (outer_parity, outer, inner) = if mean(&even) >= mean(&odd) {
        (0, even, odd)
    } else {
        (1, odd, even)
    };
    let (big, small) = (mean(&outer), mean(&inner));
    let ratio = small / big;
    if !all_near(outer, big)
        || !all_near(inner, small)
        || !(STAR_RATIO.0..=STAR_RATIO.1).contains(&ratio)
    {
        return None;
    }
    let angles: Vec<f64> = corners
        .iter()
        .map(|c| libm::atan2(c.y - centre.y, c.x - centre.x))
        .collect();
    let n = corners.len();
    let gaps: Vec<f64> = (0..n)
        .map(|i| {
            let d = angles[(i + 1) % n] - angles[i];
            libm::atan2(libm::sin(d), libm::cos(d)).abs()
        })
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let spacing = std::f64::consts::PI / STAR_POINTS as f64;
    if !all_near(gaps, spacing) {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let angle = snapped(
        angles[outer_parity],
        -std::f64::consts::FRAC_PI_2,
        std::f64::consts::TAU / STAR_POINTS as f64,
    );
    let outline = vertices(centre, &[big, small], angle, n);
    outline_fits(ring, &outline, STAR_FIT_SHARE).then(|| DrawnShape::Star {
        centre,
        radius: Length::from_mm(big),
        angle: Angle::from_radians(Angle::from_radians(angle).normalized().as_radians()),
        ratio,
    })
}
