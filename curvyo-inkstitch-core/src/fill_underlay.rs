// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/elements/fill_stitch.py` (`do_underlay`, `fill_underlay_angle`,
// `fill_underlay_row_spacing`, `fill_underlay_max_stitch_length`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The fill underlay (`specs/0160-embroidery` criterion 73): a tatami of its own angle, row
//! spacing and stitch length under a fill, in the area the caller has already shrunk by the
//! inset.

use kurbo::Point;

use crate::{Angle, Mm, Tatami, TravelEnds, tatami_fill, tatami_fill_travel};

/// The numbers of a fill underlay (criterion 73).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FillUnderlay {
    /// The underlay's row angle, the fill's angle plus the underlay angle.
    pub angle: Angle,
    /// The distance between the underlay's rows.
    pub row_spacing: Mm,
    /// The longest underlay stitch along a row.
    pub max_stitch: Mm,
}

/// The underlay of the even-odd area of `rings`: one section of needle points per tatami
/// section, its rows `staggers` as the fill's (upstream `do_underlay` with one angle, the row
/// spacing as its end row spacing, so no growth).
#[must_use]
pub fn fill_underlay(
    rings: &[Vec<Point>],
    underlay: &FillUnderlay,
    staggers: u8,
) -> Vec<Vec<Point>> {
    tatami_fill(
        rings,
        &Tatami {
            angle: underlay.angle,
            row_spacing: underlay.row_spacing,
            end_row_spacing: None,
            max_stitch: underlay.max_stitch,
            staggers,
        },
    )
}

/// The underlay of `rings` with Travel on (upstream `do_underlay` with `underlay_underpath` on):
/// one block per polygon from `ends.start`, the rows joined by travel.
#[must_use]
pub fn fill_underlay_travel(
    rings: &[Vec<Point>],
    underlay: &FillUnderlay,
    staggers: u8,
    ends: TravelEnds,
) -> Vec<Vec<Point>> {
    tatami_fill_travel(
        rings,
        &Tatami {
            angle: underlay.angle,
            row_spacing: underlay.row_spacing,
            end_row_spacing: None,
            max_stitch: underlay.max_stitch,
            staggers,
        },
        ends,
    )
}
