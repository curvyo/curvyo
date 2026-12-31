//! Circles and ellipses fitted to drawn points (ADR 0095 amendment H1; the maths of 0088's
//! classifier, duplicated because vectrace keeps its fit private, `docs/technical-debt.md`).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Angle, Length, Point};

use super::{
    Bands, DrawnShape, ELLIPSE_BOW_SHARE, ELLIPSE_END_SHARPNESS, ELLIPSE_FLANK_SHARE,
    ELLIPSE_FLATNESS_RMS, ELLIPSE_SQUARENESS_BANDS, ELLIPSE_SYMMETRY_BANDS, FIT_SHARE, SNAP_SHARE,
    area_agrees, closing, snap_index,
};

/// Newton steps of the nearest point on an ellipse.
const NEAREST_STEPS: usize = 12;

/// The algebraic least-squares circle through `points` (Kåsa): centre and radius, `None` when
/// they are collinear or too few.
pub(super) fn circle_fit(points: &[Point]) -> Option<(Point, f64)> {
    if points.len() < 3 {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = points.len() as f64;
    let mx = points.iter().map(|p| p.x).sum::<f64>() / n;
    let my = points.iter().map(|p| p.y).sum::<f64>() / n;
    let (mut sxx, mut syy, mut sxy, mut sxz, mut syz, mut sz) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for p in points {
        let (x, y) = (p.x - mx, p.y - my);
        let z = x * x + y * y;
        sxx += x * x;
        syy += y * y;
        sxy += x * y;
        sxz += x * z;
        syz += y * z;
        sz += z;
    }
    // Centred, Σx = Σy = 0, so F = −Σz / n and the 2 × 2 system gives D and E.
    let det = sxx * syy - sxy * sxy;
    if det.abs() <= f64::EPSILON * (sxx * syy).max(1.0) {
        return None;
    }
    let d = -(sxz * syy - syz * sxy) / det;
    let e = -(syz * sxx - sxz * sxy) / det;
    let f = -sz / n;
    let r2 = (d * d + e * e) / 4.0 - f;
    (r2 > 0.0 && r2.is_finite()).then(|| (Point::new(mx - d / 2.0, my - e / 2.0), r2.sqrt()))
}

/// The ellipse of the ring's second area moments (0088): centre, semi-axes `a ≥ b` and the turn
/// of `a`; `None` for a ring without area.
fn moment_ellipse(ring: &[Point]) -> Option<(Point, f64, f64, f64)> {
    let n = ring.len();
    #[allow(clippy::cast_precision_loss)]
    let count = n as f64;
    let ox = ring.iter().map(|p| p.x).sum::<f64>() / count;
    let oy = ring.iter().map(|p| p.y).sum::<f64>() / count;
    let (mut area, mut cx, mut cy, mut ixx, mut iyy, mut ixy) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..n {
        let (x0, y0) = (ring[i].x - ox, ring[i].y - oy);
        let (x1, y1) = (ring[(i + 1) % n].x - ox, ring[(i + 1) % n].y - oy);
        let cross = x0 * y1 - x1 * y0;
        area += cross;
        cx += (x0 + x1) * cross;
        cy += (y0 + y1) * cross;
        ixx += (x0 * x0 + x0 * x1 + x1 * x1) * cross;
        iyy += (y0 * y0 + y0 * y1 + y1 * y1) * cross;
        ixy += (x0 * y1 + 2.0 * x0 * y0 + 2.0 * x1 * y1 + x1 * y0) * cross;
    }
    area /= 2.0;
    if area.abs() <= f64::EPSILON {
        return None;
    }
    let (cx, cy) = (cx / (6.0 * area), cy / (6.0 * area));
    let cxx = ixx / (12.0 * area) - cx * cx;
    let cyy = iyy / (12.0 * area) - cy * cy;
    let cxy = ixy / (24.0 * area) - cx * cy;
    let mean = f64::midpoint(cxx, cyy);
    let spread = libm::hypot((cxx - cyy) / 2.0, cxy);
    let (l1, l2) = (mean + spread, mean - spread);
    if l2 <= 0.0 {
        return None;
    }
    let rotation = 0.5 * libm::atan2(2.0 * cxy, cxx - cyy);
    Some((
        Point::new(cx + ox, cy + oy),
        2.0 * l1.sqrt(),
        2.0 * l2.sqrt(),
        rotation,
    ))
}

/// The distance from `point` to the ellipse of semi-axes `a`, `b` turned by `rotation` about
/// `centre` (Newton on the nearest parameter, from the point's own angle).
fn ellipse_distance(point: Point, centre: Point, axes: (f64, f64), rotation: f64) -> f64 {
    let (major, minor) = axes;
    let (sin, cos) = libm::sincos(rotation);
    let (dx, dy) = (point.x - centre.x, point.y - centre.y);
    let (along, across) = ((dx * cos + dy * sin).abs(), (-dx * sin + dy * cos).abs());
    let spread = major * major - minor * minor;
    let mut param = libm::atan2(major * across, minor * along);
    for _ in 0..NEAREST_STEPS {
        let (st, ct) = libm::sincos(param);
        let value = spread * st * ct - along * major * st + across * minor * ct;
        let slope = spread * (ct * ct - st * st) - along * major * ct - across * minor * st;
        if slope.abs() <= f64::EPSILON {
            break;
        }
        param = (param - value / slope).clamp(0.0, std::f64::consts::FRAC_PI_2);
    }
    let (st, ct) = libm::sincos(param);
    libm::hypot(along - major * ct, across - minor * st)
}

/// The fourfold part of the ring's radial residual about the ellipse, mm: a rounded rectangle
/// lies outside at its four diagonals and inside on its axes, a hand's jitter does not.
fn squareness(ring: &[Point], centre: Point, (major, minor): (f64, f64), rotation: f64) -> f64 {
    let (sin, cos) = libm::sincos(rotation);
    let (mut re, mut im) = (0.0, 0.0);
    for p in ring {
        let (dx, dy) = (p.x - centre.x, p.y - centre.y);
        let (along, across) = (dx * cos + dy * sin, -dx * sin + dy * cos);
        let param = libm::atan2(across / minor, along / major);
        let (st, ct) = libm::sincos(param);
        // The radial residual along the ray at `param`, signed outward.
        let residual = libm::hypot(along, across) - libm::hypot(major * ct, minor * st);
        re += residual * libm::cos(4.0 * param);
        im += residual * libm::sin(4.0 * param);
    }
    #[allow(clippy::cast_precision_loss)]
    let n = ring.len().max(1) as f64;
    2.0 * libm::hypot(re, im) / n
}

/// The least-squares circle through `ring` when it holds the ring within its bands.
fn closed_circle(ring: &[Point]) -> Option<DrawnShape> {
    let (centre, r) = circle_fit(ring)?;
    let bands = Bands::of(2.0 * r, FIT_SHARE);
    let fits = bands.hold(ring, |p| {
        (libm::hypot(p.x - centre.x, p.y - centre.y) - r).abs()
    });
    let area = std::f64::consts::PI * r * r;
    let perimeter = std::f64::consts::TAU * r;
    (fits && area_agrees(ring, area, perimeter, bands.max)).then_some(DrawnShape::Ellipse {
        centre,
        rx: Length::from_mm(r),
        ry: Length::from_mm(r),
        rotation: Angle::from_radians(0.0),
    })
}

/// The ring resampled evenly as `(param, residual)` about the ellipse: each point's parameter
/// angle and its radial distance outside the outline along that ray, mm.
fn residuals(
    ring: &[Point],
    centre: Point,
    (major, minor): (f64, f64),
    rotation: f64,
) -> Vec<(f64, f64)> {
    let (sin, cos) = libm::sincos(rotation);
    closing::resampled(ring)
        .0
        .iter()
        .map(|p| {
            let (dx, dy) = (p.x - centre.x, p.y - centre.y);
            let (along, across) = (dx * cos + dy * sin, -dx * sin + dy * cos);
            let param = libm::atan2(across / minor, along / major);
            let (st, ct) = libm::sincos(param);
            (
                param,
                libm::hypot(along, across) - libm::hypot(major * ct, minor * st),
            )
        })
        .collect()
}

/// The odd part of the ring's radial residual about the ellipse, mm: the larger amplitude of its
/// harmonics of one and three turns, weighted by the parameter's steps. An ellipse drawn by hand
/// is symmetric about both its axes; an egg is wider at one end.
fn asymmetry(ring: &[Point], centre: Point, axes: (f64, f64), rotation: f64) -> f64 {
    let samples = residuals(ring, centre, axes, rotation);
    let n = samples.len();
    let wrap = |d: f64| libm::atan2(libm::sin(d), libm::cos(d));
    let mut largest = 0.0_f64;
    for k in [1.0, 3.0] {
        let (mut re, mut im, mut total) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let step = wrap(samples[(i + 1) % n].0 - samples[(i + n - 1) % n].0).abs() / 2.0;
            let (param, residual) = samples[i];
            re += residual * libm::cos(k * param) * step;
            im += residual * libm::sin(k * param) * step;
            total += step;
        }
        if total > 0.0 {
            largest = largest.max(2.0 * libm::hypot(re, im) / total);
        }
    }
    largest
}

/// The second-order coefficient of the least-squares parabola `v = c0 + c1 u + c2 u²` through
/// `points`; `None` for fewer than three or a degenerate spread.
fn parabola_curvature(points: &[(f64, f64)]) -> Option<f64> {
    if points.len() < 3 {
        return None;
    }
    let mut s = [0.0; 5];
    let mut t = [0.0; 3];
    for &(u, v) in points {
        let mut power = 1.0;
        for (k, sum) in s.iter_mut().enumerate() {
            if k < 3 {
                t[k] += v * power;
            }
            *sum += power;
            power *= u;
        }
    }
    let det3 = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let normal = [[s[0], s[1], s[2]], [s[1], s[2], s[3]], [s[2], s[3], s[4]]];
    let det = det3(normal);
    if det.abs() <= f64::EPSILON * s[4].abs().max(1.0) {
        return None;
    }
    let mut third = normal;
    for (row, &value) in third.iter_mut().zip(&t) {
        row[2] = value;
    }
    Some(det3(third) / det)
}

/// How much the ring bows across the middle `share` of its outline about the `u` axis, as a
/// share of how much the ellipse of semi-axes `(along_u, along_v)` bows there: the curvature of
/// the parabola `v(u)` through the ring's points on each side over the same parabola through the
/// ellipse at the same `u`, the mean of both sides. Straight or blunt, about 0; an ellipse, 1.
fn bow_share(local: &[(f64, f64)], share: f64, (along_u, along_v): (f64, f64)) -> f64 {
    let reach = share * along_u;
    let mut total = 0.0;
    for side in [1.0, -1.0] {
        let drawn: Vec<(f64, f64)> = local
            .iter()
            .copied()
            .filter(|&(u, v)| u.abs() <= reach && v * side > 0.0)
            .collect();
        let outline: Vec<(f64, f64)> = drawn
            .iter()
            .map(|&(u, _)| {
                (
                    u,
                    side * along_v * (1.0 - (u / along_u) * (u / along_u)).max(0.0).sqrt(),
                )
            })
            .collect();
        total += parabola_curvature(&drawn)
            .zip(parabola_curvature(&outline))
            .map_or(
                0.0,
                |(drawn, own)| if own == 0.0 { 0.0 } else { drawn / own },
            );
    }
    total / 2.0
}

/// Whether the ring bows as the ellipse does: its long flanks by at least [`ELLIPSE_BOW_SHARE`]
/// of the ellipse's own bow (a stadium's are straight), its ends by that share up to
/// [`ELLIPSE_END_SHARPNESS`] (a stadium's are blunt, a lemon's pointed), each over the middle
/// [`ELLIPSE_FLANK_SHARE`] (see [`bow_share`]).
fn bows_as_an_ellipse(
    ring: &[Point],
    centre: Point,
    (major, minor): (f64, f64),
    rotation: f64,
) -> bool {
    let (sin, cos) = libm::sincos(rotation);
    let local: Vec<(f64, f64)> = closing::resampled(ring)
        .0
        .iter()
        .map(|p| {
            let (dx, dy) = (p.x - centre.x, p.y - centre.y);
            (dx * cos + dy * sin, -dx * sin + dy * cos)
        })
        .collect();
    let flanks = bow_share(&local, ELLIPSE_FLANK_SHARE, (major, minor));
    let swapped: Vec<(f64, f64)> = local.iter().map(|&(u, v)| (v, u)).collect();
    let ends = bow_share(&swapped, ELLIPSE_FLANK_SHARE, (minor, major));
    flanks >= ELLIPSE_BOW_SHARE && (ELLIPSE_BOW_SHARE..=ELLIPSE_END_SHARPNESS).contains(&ends)
}

/// The root mean square distance of the evenly resampled ring from the ellipse, mm.
fn ellipse_rms(ring: &[Point], centre: Point, axes: (f64, f64), rotation: f64) -> f64 {
    let (points, _) = closing::resampled(ring);
    #[allow(clippy::cast_precision_loss)]
    let n = points.len().max(1) as f64;
    (points
        .iter()
        .map(|&p| {
            let v = ellipse_distance(p, centre, axes, rotation);
            v * v
        })
        .sum::<f64>()
        / n)
        .sqrt()
}

/// A circle (radii within [`SNAP_SHARE`]) or an ellipse through the corner-free `ring`
/// (criteria 4 to 7), or `None`. The fit is judged on the ellipse as drawn; the snaps to a
/// circle and to the axes come after it, so there is no gap between a circle and an ellipse.
pub(super) fn closed_conic(ring: &[Point]) -> Option<DrawnShape> {
    let (centre, a, b, rotation) = moment_ellipse(ring)?;
    // The simplest first (criterion 6): a circle when it fits, whatever the moments say.
    if let Some(circle) = closed_circle(ring) {
        return Some(circle);
    }
    let bands = Bands::of(2.0 * a, FIT_SHARE);
    let axes = (a, b);
    let round = (a - b) / a <= SNAP_SHARE;
    // Beyond the circle snap but flatter than the hand's own scatter, it is a rough circle: not
    // sure.
    let fits = (round || a - b >= ELLIPSE_FLATNESS_RMS * ellipse_rms(ring, centre, axes, rotation))
        && bands.hold(ring, |p| ellipse_distance(p, centre, axes, rotation))
        && squareness(ring, centre, axes, rotation) <= ELLIPSE_SQUARENESS_BANDS * bands.max
        && asymmetry(ring, centre, axes, rotation) <= ELLIPSE_SYMMETRY_BANDS * bands.max
        && bows_as_an_ellipse(ring, centre, axes, rotation);
    let area = std::f64::consts::PI * a * b;
    // Ramanujan's perimeter.
    let h = ((a - b) / (a + b)) * ((a - b) / (a + b));
    let perimeter =
        std::f64::consts::PI * (a + b) * (1.0 + 3.0 * h / (10.0 + (4.0 - 3.0 * h).sqrt()));
    if !fits || !area_agrees(ring, area, perimeter, bands.max) {
        return None;
    }
    if round {
        let r = Length::from_mm(f64::midpoint(a, b));
        return Some(DrawnShape::Ellipse {
            centre,
            rx: r,
            ry: r,
            rotation: Angle::from_radians(0.0),
        });
    }
    // The a axis on the nearest of the two axes when within the snap (criterion 7).
    let half = std::f64::consts::FRAC_PI_2;
    let (rx, ry, rotation) = match snap_index(rotation, 0.0, half) {
        Some(k) if k.rem_euclid(2) == 1 => (b, a, 0.0),
        Some(_) => (a, b, 0.0),
        None => (a, b, rotation),
    };
    Some(DrawnShape::Ellipse {
        centre,
        rx: Length::from_mm(rx),
        ry: Length::from_mm(ry),
        rotation: Angle::from_radians(rotation),
    })
}
