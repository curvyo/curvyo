// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/elements/satin_column/stitches.py` (`_do_satin`)
// (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The top layer of a satin column: the zigzag from rail to rail, pull compensated, short
//! stitches inset.

use kurbo::Point;

use super::SatinColumnSettings;
use super::rails::{SatinColumn, plot_points_on_rails};
use super::short_stitches::inset_short_stitches;

/// The top layer's needle points, alternating first rail, second rail (upstream `_do_satin`
/// without split stitches or randomness).
pub(crate) fn top_layer(column: &SatinColumn, s: &SatinColumnSettings) -> Vec<Point> {
    let pull = s.pull_compensation.get();
    let pairs = plot_points_on_rails(column, s.zigzag_spacing.get(), (pull, pull), (0.0, 0.0));
    let short = inset_short_stitches(&pairs, s.short_stitch_inset, s.short_stitch_distance.get());
    let mut points: Vec<Point> = short.iter().flat_map(|&(a, b)| [a, b]).collect();
    if s.centre_walk_is_odd() {
        points.reverse();
    }
    points
}
