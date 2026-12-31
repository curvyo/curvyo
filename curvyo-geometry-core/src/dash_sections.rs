//! The corner points of an outline on its arc length, where a fitted dash pattern centres a dash
//! (`specs/0180-dash-corners` `adrs.md` decision 3, Frage 564 A).
//!
//! A corner is a junction of two pieces whose directions differ by more than
//! [`FIT_CORNER_DEGREES`], or a rounded corner: a run of curved pieces, smooth inside and at both
//! ends, with a straight piece on each side; its corner point is the run's arc-length middle. The
//! directions are the pieces' own end tangents, not the anchors' handles, so a closed path whose
//! last node repeats the first (a piece of no length, left out) has no false corner at its seam.

use kurbo::{PathSeg, Vec2};

use crate::offset_pieces::{end_tangent, start_tangent};

/// A junction that turns by more than this is a corner, degrees.
pub(crate) const FIT_CORNER_DEGREES: f64 = 1.0;

/// Two corner points closer than this along the outline are one, millimetres.
const SAME_POINT_MM: f64 = 1e-9;

/// Whether the junction from `before` into `after` is smooth (turns by at most
/// [`FIT_CORNER_DEGREES`]); a piece without a direction does not turn.
fn smooth(before: &PathSeg, after: &PathSeg) -> bool {
    let (a, b): (Vec2, Vec2) = (end_tangent(before), start_tangent(after));
    if a == Vec2::ZERO || b == Vec2::ZERO {
        return true;
    }
    let turn = libm::atan2(a.cross(b).abs(), a.dot(b)) * (180.0 / core::f64::consts::PI);
    turn <= FIT_CORNER_DEGREES
}

/// The corner points of the outline `segments` (their lengths `lengths`, together `total`) as
/// ascending arc lengths in `[0, total)`. An open outline's ends are not corners.
pub(crate) fn corner_points(segments: &[PathSeg], lengths: &[f64], closed: bool) -> Vec<f64> {
    let count = segments.len();
    let mut starts = Vec::with_capacity(count);
    let mut total = 0.0;
    for &length in lengths {
        starts.push(total);
        total += length;
    }
    let previous = |index: usize| -> Option<usize> {
        match index {
            0 if closed => Some(count - 1),
            0 => None,
            _ => Some(index - 1),
        }
    };
    // `smooth_in[i]`: the junction into piece `i` exists and is smooth.
    let smooth_in: Vec<bool> = (0..count)
        .map(|i| previous(i).is_some_and(|p| smooth(&segments[p], &segments[i])))
        .collect();
    let mut corners: Vec<f64> = (0..count)
        .filter(|&i| previous(i).is_some() && !smooth_in[i])
        .map(|i| starts[i])
        .collect();
    let curved = |i: usize| !matches!(segments[i], PathSeg::Line(_));
    for first in 0..count {
        let starts_run =
            curved(first) && previous(first).is_none_or(|p| !curved(p) || !smooth_in[first]);
        if !starts_run {
            continue;
        }
        let mut last = first;
        let mut length = lengths[first];
        loop {
            let next = (last + 1) % count;
            let more =
                (closed || last + 1 < count) && next != first && curved(next) && smooth_in[next];
            if !more {
                break;
            }
            last = next;
            length += lengths[next];
        }
        let next = (last + 1) % count;
        let line_before = previous(first).is_some_and(|p| !curved(p)) && smooth_in[first];
        let line_after = (closed || last + 1 < count) && !curved(next) && smooth_in[next];
        if line_before && line_after {
            corners.push((starts[first] + length / 2.0) % total);
        }
    }
    corners.sort_by(f64::total_cmp);
    corners.dedup_by(|b, a| *b - *a <= SAME_POINT_MM);
    corners
}

#[cfg(test)]
mod tests {
    use kurbo::{CubicBez, Line, Point};

    use super::*;

    fn line(a: (f64, f64), b: (f64, f64)) -> PathSeg {
        PathSeg::Line(Line::new(a, b))
    }

    fn lengths(segments: &[PathSeg]) -> Vec<f64> {
        use kurbo::ParamCurveArclen;
        segments.iter().map(|s| s.arclen(1e-9)).collect()
    }

    #[test]
    fn a_straight_pass_is_no_corner_and_a_turn_of_two_degrees_is() {
        let turn = 2.0_f64 * (core::f64::consts::PI / 180.0);
        let bent = [
            line((0.0, 0.0), (10.0, 0.0)),
            line(
                (10.0, 0.0),
                (10.0 + 10.0 * libm::cos(turn), 10.0 * libm::sin(turn)),
            ),
        ];
        assert_eq!(corner_points(&bent, &lengths(&bent), false), [10.0]);
        let straight = [
            line((0.0, 0.0), (10.0, 0.0)),
            line((10.0, 0.0), (20.0, 0.0)),
        ];
        assert_eq!(
            corner_points(&straight, &lengths(&straight), false),
            [0.0_f64; 0]
        );
    }

    #[test]
    fn a_rounded_corner_is_one_corner_at_the_middle_of_its_arc() {
        let k = 0.552_284_749_830_793_4 * 5.0;
        let segments = [
            line((0.0, 0.0), (10.0, 0.0)),
            PathSeg::Cubic(CubicBez::new(
                Point::new(10.0, 0.0),
                Point::new(10.0 + k, 0.0),
                Point::new(15.0, 5.0 - k),
                Point::new(15.0, 5.0),
            )),
            line((15.0, 5.0), (15.0, 15.0)),
        ];
        let lengths = lengths(&segments);
        let corners = corner_points(&segments, &lengths, false);
        assert_eq!(corners.len(), 1);
        assert!((corners[0] - (10.0 + lengths[1] / 2.0)).abs() < 1e-12);
    }
}
