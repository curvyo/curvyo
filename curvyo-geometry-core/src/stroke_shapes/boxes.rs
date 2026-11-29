//! The minimum-area box of drawn points and the rectangle fitted from it (ADR 0095 amendment
//! H1, criteria 5, 7, 8).

use curvyo_document_core::{Angle, Length, Point};

use super::{
    Bands, DrawnShape, FIT_SHARE, RECT_CORNER_DEGREES, SNAP_SHARE, area_agrees, ring_distance,
    segment_distance, snapped,
};

/// The minimum-area box of a set of points, turned by `rotation` about its centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeBox {
    /// The centre.
    pub centre: Point,
    /// The side along `rotation`.
    pub width: Length,
    /// The other side.
    pub height: Length,
    /// The turn of the width side from the x axis, in (−45°, 45°].
    pub rotation: Angle,
}

impl StrokeBox {
    /// The longer side.
    #[must_use]
    pub fn longer_side(&self) -> Length {
        Length::from_mm(self.width.as_mm().max(self.height.as_mm()))
    }
}

/// The convex hull of `points`, counter-clockwise in Y-up terms (monotone chain).
pub(super) fn hull(points: &[Point]) -> Vec<Point> {
    let mut sorted: Vec<Point> = points.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let cross =
        |o: Point, a: Point, b: Point| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut lower: Vec<Point> = Vec::new();
    for &p in &sorted {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<Point> = Vec::new();
    for &p in sorted.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// The extent of `points` along the unit direction `(cos, sin)` and across it:
/// `(min_u, max_u, min_v, max_v)`.
fn extent_along(points: &[Point], (cos, sin): (f64, f64)) -> (f64, f64, f64, f64) {
    let mut e = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for p in points {
        let (u, v) = (p.x * cos + p.y * sin, -p.x * sin + p.y * cos);
        e = (e.0.min(u), e.1.max(u), e.2.min(v), e.3.max(v));
    }
    e
}

/// The box from local extents along `rotation`.
fn box_of((u0, u1, v0, v1): (f64, f64, f64, f64), rotation: f64) -> StrokeBox {
    let (sin, cos) = rotation.sin_cos();
    let (u, v) = (f64::midpoint(u0, u1), f64::midpoint(v0, v1));
    StrokeBox {
        centre: Point::new(u * cos - v * sin, u * sin + v * cos),
        width: Length::from_mm(u1 - u0),
        height: Length::from_mm(v1 - v0),
        rotation: Angle::from_radians(rotation),
    }
}

/// The minimum-area box of `points` (rotating calipers over the hull: one side of the box lies on
/// a hull edge), its rotation in (−45°, 45°]; `None` for fewer than two distinct points.
#[must_use]
pub fn minimum_area_box(points: &[Point]) -> Option<StrokeBox> {
    let hull = hull(points);
    if hull.len() < 2 {
        return None;
    }
    let quarter = std::f64::consts::FRAC_PI_2;
    let mut best: Option<(f64, f64)> = None;
    for i in 0..hull.len() {
        let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
        if a == b {
            continue;
        }
        // The edge direction folded into (−45°, 45°]: a box is the same every quarter turn.
        let mut angle = (b.y - a.y).atan2(b.x - a.x);
        angle -= (angle / quarter).round() * quarter;
        if angle <= -quarter / 2.0 {
            angle += quarter;
        }
        let e = extent_along(&hull, (angle.cos(), angle.sin()));
        let area = (e.1 - e.0) * (e.3 - e.2);
        if best.is_none_or(|(least, _)| area < least - 1e-12) {
            best = Some((area, angle));
        }
    }
    let (_, angle) = best?;
    Some(box_of(
        extent_along(&hull, (angle.cos(), angle.sin())),
        angle,
    ))
}

/// Each side of `frame` moved to the mean of the points nearest it, so a hand's jitter does not
/// push the rectangle out to its peaks.
fn sides_at_means(ring: &[Point], frame: &StrokeBox) -> StrokeBox {
    let rotation = frame.rotation.as_radians();
    let (sin, cos) = rotation.sin_cos();
    let local = |p: &Point| (p.x * cos + p.y * sin, -p.x * sin + p.y * cos);
    let (cu, cv) = local(&frame.centre);
    let (hw, hh) = (frame.width.as_mm() / 2.0, frame.height.as_mm() / 2.0);
    let mut sums = [(0.0, 0_usize); 4];
    for p in ring {
        let (u, v) = local(p);
        let gaps = [
            (u - (cu - hw)).abs(),
            (u - (cu + hw)).abs(),
            (v - (cv - hh)).abs(),
            (v - (cv + hh)).abs(),
        ];
        let side = (0..4)
            .min_by(|&i, &j| gaps[i].total_cmp(&gaps[j]))
            .unwrap_or(0);
        sums[side].0 += if side < 2 { u } else { v };
        sums[side].1 += 1;
    }
    #[allow(clippy::cast_precision_loss)]
    let mean = |k: usize, fallback: f64| {
        if sums[k].1 == 0 {
            fallback
        } else {
            sums[k].0 / sums[k].1 as f64
        }
    };
    let e = (
        mean(0, cu - hw),
        mean(1, cu + hw),
        mean(2, cv - hh),
        mean(3, cv + hh),
    );
    box_of(e, rotation)
}

/// The corners of the rectangle `w` × `h` turned by `rotation` about `centre`, in order.
fn rect_corners(centre: Point, (w, h): (f64, f64), rotation: f64) -> [Point; 4] {
    let (sin, cos) = rotation.sin_cos();
    let corner = |su: f64, sv: f64| {
        let (u, v) = (su * w / 2.0, sv * h / 2.0);
        Point::new(centre.x + u * cos - v * sin, centre.y + u * sin + v * cos)
    };
    [
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ]
}

/// The direction, radians, of the total least-squares line through `points`; `None` for fewer
/// than two.
fn fitted_direction(points: &[Point]) -> Option<f64> {
    if points.len() < 2 {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = points.len() as f64;
    let (mx, my) = (
        points.iter().map(|p| p.x).sum::<f64>() / n,
        points.iter().map(|p| p.y).sum::<f64>() / n,
    );
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for p in points {
        let (x, y) = (p.x - mx, p.y - my);
        sxx += x * x;
        syy += y * y;
        sxy += x * y;
    }
    Some(0.5 * (2.0 * sxy).atan2(sxx - syy))
}

/// Whether the sides of `ring` fitted between the four `corners` (each by its tips farther than
/// half the `reach` from both ends) meet at right angles within [`RECT_CORNER_DEGREES`].
fn right_angled(ring: &[Point], corners: &[Point; 4], reach: f64) -> bool {
    let mut sides: [Vec<Point>; 4] = Default::default();
    for &point in ring {
        let side = (0..4)
            .map(|i| (i, segment_distance(point, corners[i], corners[(i + 1) % 4])))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |(i, _)| i);
        let clear = |c: Point| (point.x - c.x).hypot(point.y - c.y) > reach / 2.0;
        if clear(corners[side]) && clear(corners[(side + 1) % 4]) {
            sides[side].push(point);
        }
    }
    let Some(directions) = sides
        .iter()
        .map(|side| fitted_direction(side))
        .collect::<Option<Vec<f64>>>()
    else {
        return false;
    };
    let tolerance = RECT_CORNER_DEGREES.to_radians();
    (0..4).all(|i| {
        let d = (directions[(i + 1) % 4] - directions[i]).rem_euclid(std::f64::consts::PI);
        (d - std::f64::consts::FRAC_PI_2).abs() <= tolerance
    })
}

/// The rectangle through the four-cornered `ring` (criteria 5, 7, 8), or `None`. The fit is
/// judged on the rectangle as drawn; the snaps to a square and to the axes come after it, so a
/// rectangle within a snap is snapped, never refused.
pub(super) fn rectangle(ring: &[Point], reach: f64) -> Option<DrawnShape> {
    let frame = sides_at_means(ring, &minimum_area_box(ring)?);
    let (w, h) = (frame.width.as_mm(), frame.height.as_mm());
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (centre, turn) = (frame.centre, frame.rotation.as_radians());
    let corners = rect_corners(centre, (w, h), turn);
    let bands = Bands::of(w.max(h), FIT_SHARE);
    let fits = bands.hold(ring, |p| ring_distance(p, &corners))
        && area_agrees(ring, w * h, 2.0 * (w + h), bands.max)
        && right_angled(ring, &corners, reach);
    if !fits {
        return None;
    }
    let (w, h) = if (w - h).abs() / w.max(h) <= SNAP_SHARE {
        let side = f64::midpoint(w, h);
        (side, side)
    } else {
        (w, h)
    };
    let rotation = snapped(turn, 0.0, std::f64::consts::FRAC_PI_2);
    Some(DrawnShape::Rect {
        centre,
        width: Length::from_mm(w),
        height: Length::from_mm(h),
        rotation: Angle::from_radians(rotation),
    })
}
