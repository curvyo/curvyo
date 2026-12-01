// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/fill.py` (`row_num`, `adjust_stagger`, `stitch_row`,
// `is_same_run`, `pull_runs`; https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history); changed for Curvyo (see `NOTICE.md`).

//! The runs of a tatami fill's rows pulled into contiguous sections, and each row's stitches
//! with its staggered first stitch.

use kurbo::Point;

use super::grating::{Segment, east, inside, north};

/// The last stitch of a row is left out when it would be shorter than this (upstream 0.1 mm).
const MIN_LAST_STITCH_MM: f64 = 0.1;

/// The distance from `p` to the segment `s`.
fn point_segment_distance(p: Point, s: Segment) -> f64 {
    let d = s.1 - s.0;
    let len2 = d.dot(d);
    if len2 == 0.0 {
        return p.distance(s.0);
    }
    let t = ((p - s.0).dot(d) / len2).clamp(0.0, 1.0);
    p.distance(s.0 + d * t)
}

/// Whether two runs of neighbouring rows belong to one section: close enough, overlapping along
/// the rows, and the area between them inside the shape (the port's stand-in for upstream's
/// 90 % quadrilateral area test). `spacing` is the larger of the row and end row spacing.
#[allow(clippy::many_single_char_names)] // upstream's names
fn is_same_run(a: Segment, b: Segment, rings: &[Vec<Point>], spacing: f64, angle: f64) -> bool {
    let distance = [
        point_segment_distance(a.0, b),
        point_segment_distance(a.1, b),
        point_segment_distance(b.0, a),
        point_segment_distance(b.1, a),
    ]
    .into_iter()
    .fold(f64::MAX, f64::min);
    if distance > spacing * 1.1 {
        return false;
    }
    let e = east(angle);
    let span = |s: Segment| {
        let (x, y) = (s.0.to_vec2().dot(e), s.1.to_vec2().dot(e));
        (x.min(y), x.max(y))
    };
    let (sa, sb) = (span(a), span(b));
    let (from, to) = (sa.0.max(sb.0), sa.1.min(sb.1));
    if to <= from {
        return false;
    }
    let mid_a = a.0.midpoint(a.1);
    let mid_b = b.0.midpoint(b.1);
    inside(rings, mid_a.midpoint(mid_b))
}

/// The rows broken into contiguous sections by repeatedly pulling the first run off each row
/// (upstream `pull_runs`).
pub(super) fn pull_runs(
    mut rows: Vec<Vec<Segment>>,
    rings: &[Vec<Point>],
    spacing: f64,
    angle: f64,
) -> Vec<Vec<Segment>> {
    for row in &mut rows {
        row.reverse();
    }
    let mut sections = Vec::new();
    while !rows.is_empty() {
        let mut section = Vec::new();
        let mut prev: Option<Segment> = None;
        for row in &mut rows {
            let Some(&first) = row.last() else {
                continue;
            };
            if prev.is_some_and(|p| !is_same_run(p, first, rings, spacing, angle)) {
                break;
            }
            section.push(first);
            prev = Some(first);
            row.pop();
        }
        sections.push(section);
        rows.retain(|row| !row.is_empty());
    }
    sections
}

/// How a row is stitched: its angle, the row spacing the stagger counts rows by, the longest
/// stitch and the rows before the stagger repeats.
#[derive(Clone, Copy)]
pub(super) struct RowStitch {
    pub(super) angle: f64,
    pub(super) spacing: f64,
    pub(super) max_stitch: f64,
    pub(super) staggers: f64,
}

/// The first stitch of a row moved back onto the stagger grid (upstream `adjust_stagger`).
fn adjust_stagger(stitch: Point, r: RowStitch) -> Point {
    let staggers = if r.staggers == 0.0 { 1.0 } else { r.staggers };
    let row = (stitch.to_vec2().dot(north(r.angle)) / r.spacing).round();
    let phase = (row / staggers).rem_euclid(1.0);
    let stagger_offset = phase * r.max_stitch;
    let offset = (stitch.to_vec2().dot(east(r.angle)) - stagger_offset).rem_euclid(r.max_stitch);
    stitch - east(r.angle) * offset
}

/// The stitches of one row from `beg` to `end` onto `stitches` (upstream `stitch_row`, without
/// the random stitch length; the row start is pushed once, not twice).
pub(super) fn stitch_row(stitches: &mut Vec<Point>, beg: Point, end: Point, r: RowStitch) {
    stitches.push(beg);
    if end == beg {
        return;
    }
    let along = end - beg;
    let row_length = along.hypot();
    let direction = along / row_length;
    let mut first = adjust_stagger(beg, r);
    // The first stitch may lie just before this row: move it back in.
    if (first - beg).dot(direction) < 0.0 {
        first += direction * r.max_stitch;
    }
    let mut offset = (first - beg).hypot();
    while offset < row_length {
        stitches.push(beg + direction * offset);
        offset += r.max_stitch;
    }
    if stitches
        .last()
        .is_some_and(|last| end.distance(*last) > MIN_LAST_STITCH_MM)
    {
        stitches.push(end);
    }
}
