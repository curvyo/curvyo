// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/elements/satin_column/satin_column.py` (`to_stitch_groups`,
// `center_walk_is_odd`, `add_running_stitches`, `connect_and_add`) and
// `lib/stitches/running_stitch.py` (`split_segment_even_dist`, `split_segment_even_n`)
// (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The satin column (`specs/0160-embroidery` criteria 56 to 61): a zigzag between two rails
//! with pull compensation, short stitches and the underlays, sewn as one run.

mod compensation;
mod rails;
mod short_stitches;
mod top;
mod underlay;

#[cfg(test)]
mod tests;

use kurbo::Point;

pub use rails::{SatinColumn, Subpath};

use crate::{Mm, Offset};

/// One SVG pixel (1/96 inch) in mm: upstream's bare pixel thresholds converted.
const PX: f64 = 25.4 / 96.0;
/// Upstream's default stitch tolerance of the contour underlay and the centre line, 0.2 mm.
const RAIL_TOLERANCE: Mm = Mm::literal(0.2);
/// Upstream's default running stitch length between the groups, 2.5 mm.
const RUNNING_JOIN: f64 = 2.5;

/// The centre walk underlay's numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CentreWalk {
    /// The stitch length.
    pub stitch_length: Mm,
    /// How often it runs, there and back alternating (1 to 9).
    pub repeats: u8,
}

/// The contour underlay's numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContourUnderlay {
    /// The stitch length.
    pub stitch_length: Mm,
    /// How far inside each rail (negative: outside).
    pub inset: Offset,
}

/// The zigzag underlay's numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZigzagUnderlay {
    /// The spacing peak to peak.
    pub spacing: Mm,
    /// How far inside each rail (negative: outside).
    pub inset: Offset,
}

/// The numbers of a satin column (criteria 57, 61); an underlay that is off is `None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SatinColumnSettings {
    /// The top layer's spacing peak to peak on the longer rail.
    pub zigzag_spacing: Mm,
    /// How far each pair of top points is moved apart, each side.
    pub pull_compensation: Offset,
    /// The fraction of a pair's distance a short stitch is moved in (at most 0.5).
    pub short_stitch_inset: f64,
    /// Points closer than this on a rail are short stitches; 0 switches them off.
    pub short_stitch_distance: Mm,
    /// The centre walk underlay.
    pub centre_walk: Option<CentreWalk>,
    /// The contour underlay.
    pub contour: Option<ContourUnderlay>,
    /// The zigzag underlay.
    pub zigzag: Option<ZigzagUnderlay>,
}

impl SatinColumnSettings {
    /// An odd centre walk ends at the column's end, so everything after it runs backwards
    /// (upstream `center_walk_is_odd`).
    fn centre_walk_is_odd(&self) -> bool {
        self.centre_walk.is_some_and(|w| w.repeats % 2 == 1)
    }
}

/// `group` continued from `start` to `end` with running stitches no longer than 2.5 mm when the
/// two lie further apart (upstream `add_running_stitches`).
fn add_running_stitches(start: Point, end: Point, group: &mut Vec<Point>) {
    let distance = start.distance(end);
    if distance > RUNNING_JOIN {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: a finite distance over 2.5 mm
        let segments = (distance / RUNNING_JOIN).ceil() as u32;
        for k in 1..segments {
            group.push(start.lerp(end, f64::from(k) / f64::from(segments)));
        }
        group.push(end);
    }
}

/// The needle points of `column` with `settings`: the underlays that are on, then the top layer,
/// joined into one run (upstream `to_stitch_groups` without start or end point).
#[must_use]
pub fn satin_column(column: &SatinColumn, settings: &SatinColumnSettings) -> Vec<Point> {
    let mut groups = underlay::underlays(column, settings);
    groups.push(top::top_layer(column, settings));
    let mut out: Vec<Point> = Vec::new();
    for group in groups.into_iter().filter(|g| !g.is_empty()) {
        if let (Some(&last), Some(&first)) = (out.last(), group.first()) {
            add_running_stitches(last, first, &mut out);
        }
        out.extend(group);
    }
    out
}
