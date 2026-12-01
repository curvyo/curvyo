// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/utils/geometry.py` (`offset_points`) and
// `lib/elements/satin_column/compensation.py` (`_extend_line`, `apply_push_comp`)
// (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! Moving a pair of needle points apart or together (pull compensation, underlay inset) and
//! shortening a line at its ends (the contour underlay's ends).

use kurbo::Point;

use super::PX;
use crate::line::Line;

/// `a` and `b` moved apart along the line joining them by `offset` (mm, first and second side)
/// plus `proportional` of their distance; never contracted past their midpoint (upstream
/// `offset_points`).
pub(crate) fn offset_points(
    a: Point,
    b: Point,
    offset: (f64, f64),
    proportional: (f64, f64),
) -> (Point, Point) {
    let distance = a.distance(b);
    if distance < 0.0001 * PX {
        return (a, b);
    }
    let mut offset_a = offset.0 + distance * proportional.0;
    let mut offset_b = offset.1 + distance * proportional.1;
    let total = offset_a + offset_b;
    if total < -distance {
        let scale = -distance / total;
        offset_a *= scale;
        offset_b *= scale;
    }
    let unit = (a - b) / distance;
    (a + unit * offset_a, b - unit * offset_b)
}

/// `line` with its first segment (its last when `at_end`) extended by `-value` (upstream
/// `_extend_line`, `value` negative).
fn extend_line(line: &Line, value: f64, at_end: bool) -> Line {
    let line = if at_end {
        line.reversed()
    } else {
        line.clone()
    };
    let points = line.points();
    if points.len() < 2 {
        return line;
    }
    let (first, second) = (points[0], points[1]);
    let length = first.distance(second);
    if length <= 0.0 {
        return line;
    }
    let scale = (length - value) / length;
    let mut out = vec![second + (first - second) * scale];
    out.extend_from_slice(points);
    let extended = Line::new(&out);
    if at_end {
        extended.reversed()
    } else {
        extended
    }
}

/// `line` shortened by `start` at its start and `end` at its end, a negative value extending it
/// (upstream `apply_push_comp`); unchanged when the cuts would leave under 0.5 px.
pub(crate) fn apply_push_comp(line: &Line, start: f64, end: f64) -> Line {
    let mut line = line.clone();
    let (mut start, mut end) = (start, end);
    if start < 0.0 {
        line = extend_line(&line, start, false);
        start = 0.0;
    }
    if end < 0.0 {
        line = extend_line(&line, end, true);
        end = 0.0;
    }
    if start == 0.0 && end == 0.0 {
        return line;
    }
    if start + end >= line.length() - 0.5 * PX {
        return line;
    }
    line.substring(start, line.length() - end)
}
