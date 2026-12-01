// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/elements/satin_column/satin_column.py`
// (`inset_short_stitches_sawtooth`, `_get_offset_px`) (https://github.com/inkstitch/inkstitch);
// Copyright (c) 2010 Authors (see git history); changed for Curvyo (see `NOTICE.md`).

//! Short stitches: on a rail where needle points crowd, every point closer than the distance to
//! the last one kept there is moved toward the other rail.

use kurbo::Point;

use super::compensation::offset_points;

/// The offset of `point` (paired with `other`) and the rail's new last kept point.
fn offset_of(
    point: Point,
    other: Point,
    last: Option<Point>,
    inset: f64,
    distance: f64,
) -> (f64, Point) {
    match last {
        Some(kept) if point.distance(kept) < distance => (-inset * point.distance(other), kept),
        _ => (0.0, point),
    }
}

/// `pairs` with short stitches inset (upstream `inset_short_stitches_sawtooth` with one inset
/// level): `inset` is the fraction (at most 0.5) of a pair's distance, `distance` in mm; 0
/// switches them off.
pub(crate) fn inset_short_stitches(
    pairs: &[(Point, Point)],
    inset: f64,
    distance: f64,
) -> Vec<(Point, Point)> {
    if distance <= 0.0 {
        return pairs.to_vec();
    }
    let inset = inset.min(0.5);
    let (mut last_a, mut last_b) = (None, None);
    pairs
        .iter()
        .map(|&(a, b)| {
            let (offset_a, kept_a) = offset_of(a, b, last_a, inset, distance);
            let (offset_b, kept_b) = offset_of(b, a, last_b, inset, distance);
            last_a = Some(kept_a);
            last_b = Some(kept_b);
            offset_points(a, b, (offset_a, offset_b), (0.0, 0.0))
        })
        .collect()
}
