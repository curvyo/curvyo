// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/utils/smoothing.py` (`smooth_path`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! A travel path smoothed: resampled to even steps, then cut at its corners five times, with its
//! own first and last point kept.

use kurbo::Point;

use crate::running_stitch::stitch_curve_evenly;
use crate::units::PX_MM;

/// `path` smoothed by `smoothness` (in px, as upstream): resampled every `5 × smoothness` within
/// `2 × smoothness`, then `iterations` rounds of corner cutting (numpy's `0.75 × ll + 0.25 × r`);
/// the first and last point of `path` are put back at the ends.
pub(crate) fn smooth_path(path: &[Point], smoothness: f64, iterations: usize) -> Vec<Point> {
    let (Some(&first), Some(&last)) = (path.first(), path.last()) else {
        return Vec::new();
    };
    if smoothness == 0.0 {
        return path.to_vec();
    }
    let mut points = stitch_curve_evenly(path, smoothness * 5.0 * PX_MM, smoothness * 2.0 * PX_MM);
    for _ in 0..iterations {
        if points.is_empty() {
            continue;
        }
        let n = points.len();
        let mut next = Vec::with_capacity(2 * n);
        for k in 0..n {
            let before = if k == 0 { points[0] } else { points[k - 1] };
            let after = if k + 1 == n { points[k] } else { points[k + 1] };
            // numpy's `ll * 0.75 + r * 0.25` at both copies of point `k`.
            let cut = |q: Point| {
                Point::new(
                    points[k].x * 0.75 + q.x * 0.25,
                    points[k].y * 0.75 + q.y * 0.25,
                )
            };
            next.push(cut(before));
            next.push(cut(after));
        }
        points = next;
    }
    let mut out = Vec::with_capacity(points.len() + 2);
    out.push(first);
    out.extend(points);
    out.push(last);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_is_rounded_and_the_ends_stay() {
        let path = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
        ];
        let smooth = smooth_path(&path, 2.0, 5);
        assert_eq!(smooth.first(), Some(&path[0]));
        assert_eq!(smooth.last(), Some(&path[2]));
        let corner = smooth
            .iter()
            .map(|p| p.distance(path[1]))
            .fold(f64::INFINITY, f64::min);
        assert!(corner > 0.3, "the corner is cut: {corner}");
    }
}
