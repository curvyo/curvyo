//! The corner-free runs of a drawn stroke and their verified fits (ADR 0095 decision 5, moved out
//! of `stroke_fit` by amendment S11): corners, the accuracy ladder per run and the measure of a
//! fit against its points.

use kurbo::{BezPath, ParamCurveNearest, PathSeg, Point, Vec2};

use super::MIN_ACCURACY_MM;
use crate::cubic_fit::fit_piece_between;

/// A turn sharper than this between the chords before and after a sample is a corner.
pub const CORNER_DEGREES: f64 = 60.0;
/// The corner reach in multiples of the accuracy, and its floor in millimetres (Proposal).
const CORNER_REACH: (f64, f64) = (4.0, 1.0);
/// Accuracy shares a run is refitted at before it is split at its worst sample.
const RETRY_SHARES: [f64; 2] = [1.0, 0.5];
/// How many segments past the last nearest one a sample is measured against first.
const SEGMENT_WINDOW: usize = 3;
/// The fit tries every accuracy on this grid (mm, one Smoothing percent) from the asked one down
/// to [`LADDER_FLOOR`] of it and keeps the fewest nodes, so a larger Smoothing never gives more
/// nodes than a smaller one on the grid (criterion 9): its candidates include all of the smaller's
/// but the lowest.
const LADDER_STEP_MM: f64 = 0.01;
/// The lowest share of the asked accuracy the ladder tries.
const LADDER_FLOOR: f64 = 0.5;

/// The tangent directions a run's fit must leave its first point with and reach its last point
/// with (a seam of the live fit, ADR 0095 amendment S2); `None` leaves an end free.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Ends {
    pub(crate) start: Option<Vec2>,
    pub(crate) end: Option<Vec2>,
}

/// The corner reach at `accuracy` (mm).
pub(crate) fn corner_reach(accuracy: f64) -> f64 {
    (CORNER_REACH.0 * accuracy).max(CORNER_REACH.1)
}

/// The indices of corner samples: where the chords to the samples `reach` before and after
/// turn by more than [`CORNER_DEGREES`]; the sharpest of each run within `reach` is kept.
pub(crate) fn corners(points: &[Point], accuracy: f64) -> Vec<usize> {
    let reach = corner_reach(accuracy);
    let limit = CORNER_DEGREES.to_radians().cos();
    let n = points.len();
    // The turn at each sample as the cosine between its chords, `None` near the ends.
    let mut back = 0;
    let mut ahead = 0;
    let mut found: Vec<(usize, f64)> = Vec::new();
    for i in 1..n.saturating_sub(1) {
        while back + 1 < i && (points[i] - points[back + 1]).hypot() >= reach {
            back += 1;
        }
        ahead = ahead.max(i + 1);
        while ahead < n - 1 && (points[ahead] - points[i]).hypot() < reach {
            ahead += 1;
        }
        let (a, b) = (points[i] - points[back], points[ahead] - points[i]);
        let (la, lb) = (a.hypot(), b.hypot());
        if la < reach || lb < reach {
            continue;
        }
        let cos = a.dot(b) / (la * lb);
        if cos < limit {
            found.push((i, cos));
        }
    }
    let mut kept: Vec<(usize, f64)> = Vec::new();
    for (i, cos) in found {
        match kept.last_mut() {
            Some(last) if (points[i] - points[last.0]).hypot() < reach => {
                if cos < last.1 {
                    *last = (i, cos);
                }
            }
            _ => kept.push((i, cos)),
        }
    }
    kept.into_iter().map(|(i, _)| i).collect()
}

/// The verified fit of a corner-free run with the fewest segments among the accuracies of the
/// ladder from `accuracy` down (see [`LADDER_STEP_MM`]); a rung of one segment cannot be beaten,
/// so the ladder stops there. Of the fits with that many segments, the one at the least accuracy
/// on the grid a bisection finds is kept: the closest to the points, so that the chunks of a live
/// fit join again at the release whatever the Smoothing (ADR 0095 amendment S2).
pub(crate) fn ladder_fit(points: &[Point], accuracy: f64, ends: Ends) -> BezPath {
    let lowest = (accuracy * LADDER_FLOOR).max(MIN_ACCURACY_MM);
    let mut best = verified_fit(points, accuracy, ends);
    // The grid values below the asked accuracy, highest first.
    let mut k = (accuracy / LADDER_STEP_MM - 1e-9).floor();
    let mut best_k = k + 1.0;
    while k * LADDER_STEP_MM >= lowest - 1e-12 {
        if best.elements().len() <= 2 {
            break;
        }
        let candidate = verified_fit(points, k * LADDER_STEP_MM, ends);
        if candidate.elements().len() < best.elements().len() {
            best = candidate;
            best_k = k;
        }
        k -= 1.0;
    }
    // The least grid accuracy that still gives as few segments (a bisection).
    let count = best.elements().len();
    let (mut low, mut high) = ((MIN_ACCURACY_MM / LADDER_STEP_MM).round(), best_k);
    while low < high {
        let mid = f64::midpoint(low, high).floor();
        let candidate = verified_fit(points, mid * LADDER_STEP_MM, ends);
        if candidate.elements().len() <= count {
            best = candidate;
            high = mid;
        } else {
            low = mid + 1.0;
        }
    }
    best
}

/// The piece fit of a corner-free run, measured against every one of its points: refitted at a
/// tighter accuracy, then split at its worst point, until every point lies within `accuracy`.
fn verified_fit(points: &[Point], accuracy: f64, ends: Ends) -> BezPath {
    let mut worst = (0, 0.0);
    for share in RETRY_SHARES {
        let path = fit_piece_between(points, accuracy * share, ends.start, ends.end);
        worst = farthest(&path, points, accuracy);
        if worst.1 <= accuracy {
            return path;
        }
    }
    if points.len() < 3 {
        let mut line = BezPath::new();
        line.move_to(points[0]);
        line.line_to(points[points.len() - 1]);
        return line;
    }
    let at = worst.0.clamp(1, points.len() - 2);
    let left = Ends {
        start: ends.start,
        end: None,
    };
    let right = Ends {
        start: None,
        end: ends.end,
    };
    let mut out = verified_fit(&points[..=at], accuracy, left);
    for element in verified_fit(&points[at..], accuracy, right)
        .elements()
        .iter()
        .skip(1)
    {
        out.push(*element);
    }
    out
}

/// The point of `points` farthest from `path` and its distance; the points run along the path,
/// so each is measured against a few segments past the last one's nearest first, and against
/// all of them only when those are farther than `limit`.
pub(crate) fn farthest(path: &BezPath, points: &[Point], limit: f64) -> (usize, f64) {
    let segments: Vec<PathSeg> = path.segments().collect();
    if segments.is_empty() {
        return (0, 0.0);
    }
    let near = |seg: &PathSeg, p: Point| seg.nearest(p, 1e-9).distance_sq.sqrt();
    let mut current = 0;
    let mut worst = (0, 0.0_f64);
    for (i, &p) in points.iter().enumerate() {
        let window = current..(current + SEGMENT_WINDOW).min(segments.len());
        let (mut best, mut at) = (f64::INFINITY, current);
        for k in window {
            let d = near(&segments[k], p);
            if d < best {
                (best, at) = (d, k);
            }
        }
        if best > limit {
            // Far from the window: the full scan decides (rare; a fit that doubles back).
            for (k, seg) in segments.iter().enumerate() {
                let d = near(seg, p);
                if d < best {
                    (best, at) = (d, k);
                }
            }
        }
        current = at;
        if best > worst.1 {
            worst = (i, best);
        }
    }
    worst
}
