//! The closed ring of a drawn stroke and its corners (ADR 0095 amendment H1): whether the ends
//! meet, the overshoot dropped, and where the ring turns sharply.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::Point;

use super::{CLOSE_SHARE, segment_distance};

/// The most points the corner search resamples a ring to.
const MAX_RESAMPLED: usize = 600;
/// The finest resampling step, mm.
const MIN_STEP_MM: f64 = 0.25;

/// `points` without consecutive repeats.
pub(super) fn without_repeats(points: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    for &point in points {
        if !(point.x.is_finite() && point.y.is_finite()) {
            continue;
        }
        if out.last().is_none_or(|last| *last != point) {
            out.push(point);
        }
    }
    out
}

/// The width and height of the axis-aligned box of `points`, mm.
pub(super) fn extent(points: &[Point]) -> (f64, f64) {
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in points {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    if points.is_empty() {
        (0.0, 0.0)
    } else {
        (max_x - min_x, max_y - min_y)
    }
}

/// The polyline length of `points`, mm.
pub(super) fn path_length(points: &[Point]) -> f64 {
    points
        .windows(2)
        .map(|w| libm::hypot(w[1].x - w[0].x, w[1].y - w[0].y))
        .sum()
}

/// The signed area of the closed polygon through `points` (positive counter-clockwise in Y-up
/// terms, i.e. clockwise on a Y-down screen).
pub(super) fn signed_area(points: &[Point]) -> f64 {
    let n = points.len();
    let mut twice = 0.0;
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        twice += a.x * b.y - b.x * a.y;
    }
    twice / 2.0
}

/// The ring of a closed stroke: the tips up to the one nearest the start within the last
/// [`CLOSE_SHARE`] of the length, when it lies within that share of the length from the start
/// (criterion 4: an overshoot is dropped); `None` for an open stroke.
pub(super) fn closed_ring(tips: &[Point], length: f64) -> Option<&[Point]> {
    if tips.len() < 3 || length <= 0.0 {
        return None;
    }
    let gap = CLOSE_SHARE * length;
    let first = tips[0];
    let mut along = 0.0;
    let mut best: Option<(usize, f64)> = None;
    for i in 1..tips.len() {
        along += libm::hypot(tips[i].x - tips[i - 1].x, tips[i].y - tips[i - 1].y);
        if along < length - gap {
            continue;
        }
        let d = libm::hypot(tips[i].x - first.x, tips[i].y - first.y);
        if best.is_none_or(|(_, b)| d < b) {
            best = Some((i, d));
        }
    }
    let (end, d) = best?;
    (d <= gap).then(|| &tips[..=end])
}

/// `ring` resampled at equal steps along its closed outline (the closing chord included), and
/// the step, mm.
pub(super) fn resampled(ring: &[Point]) -> (Vec<Point>, f64) {
    let n = ring.len();
    let total =
        path_length(ring) + libm::hypot(ring[n - 1].x - ring[0].x, ring[n - 1].y - ring[0].y);
    #[allow(clippy::cast_precision_loss)]
    let step = (total / MAX_RESAMPLED as f64).max(MIN_STEP_MM);
    let mut out = vec![ring[0]];
    let mut carried = 0.0;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let piece = libm::hypot(b.x - a.x, b.y - a.y);
        let mut at = step - carried;
        while at <= piece {
            let t = at / piece;
            out.push(Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)));
            at += step;
        }
        carried = piece - (at - step);
    }
    // The last point can repeat the first after a whole number of steps.
    if out.len() > 1 {
        let last = out[out.len() - 1];
        if libm::hypot(last.x - out[0].x, last.y - out[0].y) < step / 2.0 {
            out.pop();
        }
    }
    (out, step)
}

/// The turn, radians, between the chords from `n` steps before `i` and to `n` steps after it.
fn turn_at(points: &[Point], i: usize, k: usize) -> f64 {
    let n = points.len();
    let (back, here, ahead) = (points[(i + n - k) % n], points[i], points[(i + k) % n]);
    let (ax, ay) = (here.x - back.x, here.y - back.y);
    let (bx, by) = (ahead.x - here.x, ahead.y - here.y);
    let (la, lb) = (libm::hypot(ax, ay), libm::hypot(bx, by));
    if la <= 0.0 || lb <= 0.0 {
        return 0.0;
    }
    libm::acos(((ax * bx + ay * by) / (la * lb)).clamp(-1.0, 1.0))
}

/// The corners of `ring` in order from its start, as points: where the chords `reach` before and
/// after turn by more than `degrees`, the sharpest within `reach` kept; with `sharpness` above 0
/// only those that turn over half the reach by that share of their turn (a corner, not a bend).
pub(super) fn ring_corners(ring: &[Point], reach: f64, degrees: f64, sharpness: f64) -> Vec<Point> {
    let (points, step) = resampled(ring);
    let n = points.len();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let k = ((reach / step).round() as usize).max(1);
    if n < 2 * k + 3 {
        return Vec::new();
    }
    let turns: Vec<f64> = (0..n).map(|i| turn_at(&points, i, k)).collect();
    let limit = degrees * (core::f64::consts::PI / 180.0);
    let mut corners = Vec::new();
    for i in 0..n {
        if turns[i] <= limit {
            continue;
        }
        // The sharpest within the reach, the first of equals.
        let sharpest = (1..=k).all(|d| {
            let (before, after) = (turns[(i + n - d) % n], turns[(i + d) % n]);
            turns[i] > before && turns[i] >= after
        });
        // A corner turns nearly as much over half the reach; a bend turns about half as much.
        if sharpest && turn_at(&points, i, k.div_ceil(2)) >= sharpness * turns[i] {
            corners.push(points[i]);
        }
    }
    corners
}

/// The sharpest turn of the closed `ring`, radians, between the chords `reach` before and after
/// any point.
pub(super) fn max_turn(ring: &[Point], reach: f64) -> f64 {
    if ring.len() < 3 {
        return 0.0;
    }
    let (points, step) = resampled(ring);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let k = ((reach / step).round() as usize).max(1);
    if points.len() < 2 * k + 3 {
        return 0.0;
    }
    (0..points.len())
        .map(|i| turn_at(&points, i, k))
        .fold(0.0, f64::max)
}

/// Whether every side between consecutive `corners` (closed) holds at least `count` tips of
/// `ring` nearest it and farther than half the `reach` from both its corners.
pub(super) fn sides_hold_tips(ring: &[Point], corners: &[Point], reach: f64, count: usize) -> bool {
    let n = corners.len();
    if n < 2 {
        return true;
    }
    let mut held = vec![0_usize; n];
    for &point in ring {
        let side = (0..n)
            .map(|i| (i, segment_distance(point, corners[i], corners[(i + 1) % n])))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |(i, _)| i);
        let (a, b) = (corners[side], corners[(side + 1) % n]);
        let clear = |c: Point| libm::hypot(point.x - c.x, point.y - c.y) > reach / 2.0;
        if clear(a) && clear(b) {
            held[side] += 1;
        }
    }
    held.iter().all(|&h| h >= count)
}
