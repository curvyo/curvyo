// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history); changed for Curvyo. The upstream commit and the ported files are in
// `NOTICE.md`.

//! The port of the Ink/Stitch stitch algorithms (ADR 0097 decision 7, `specs/0160-embroidery`):
//! plain geometry in millimetres goes in, stitch point lists come out.
//!
//! Pure and wasm-compatible (`CLAUDE.md` §6): no filesystem, clock, threads or UI, and no
//! `curvyo-*` dependency. Code of Curvyo's own that is not derived from Ink/Stitch belongs in
//! `curvyo-embroidery-core`: block order, ties between blocks, rounding and the file formats.

#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)
)]

mod circular_fill;
mod clamp_path;
mod clip;
mod contour_fill;
mod cross_stitch;
mod eulerize;
mod fill_underlay;
mod graph;
mod guided_fill;
pub mod lettering;
mod line;
mod meander_fill;
mod multigraph;
mod offset;
mod patterns;
mod polygon;
mod prng;
mod running_stitch;
mod satin_column;
mod satin_zigzag;
mod segment_index;
mod smoothing;
mod tartan;
mod tatami_fill;
mod ties;
mod tile_svg;
mod tiles;
mod units;

/// This crate's notice: the upstream, its pin and every ported file (`NOTICE.md`), compiled in
/// for the app's Licences view (`specs/0160-embroidery` criterion 124, `adrs.md` EM36).
pub const NOTICE: &str = include_str!("../NOTICE.md");
/// The full text of this crate's licence, GPL-3.0-or-later (`LICENSE`).
pub const LICENSE_TEXT: &str = include_str!("../LICENSE");

pub use circular_fill::{Circular, circular_fill, circular_fill_travel};
pub use contour_fill::{ContourFill, ContourStrategy, contour_fill};
pub use cross_stitch::{CrossMethod, CrossStitch, cross_stitch};
pub use fill_underlay::{FillUnderlay, fill_underlay, fill_underlay_travel};
pub use guided_fill::{
    Guided, extend_guide, guided_copy_rows, guided_fallback, guided_fallback_travel, guided_fill,
    guided_fill_travel,
};
pub use meander_fill::{Meander, meander_fill};
pub use offset::Join;
pub use patterns::{PatternLines, add_pattern_points};
pub use running_stitch::{RUNNING_TOLERANCE, bean_stitch, repeat_passes, running_stitch};
pub use satin_column::{
    CentreWalk, ContourUnderlay, SatinColumn, SatinColumnSettings, Subpath, ZigzagUnderlay,
    satin_column,
};
pub use satin_zigzag::satin_zigzag;
pub use tartan::{Stripe, Tartan, TartanRun, tartan_fill};
pub use tatami_fill::{
    Tatami, TravelEnds, tatami_fill, tatami_fill_rows, tatami_fill_rows_travel, tatami_fill_travel,
    tatami_row_count,
};
pub use ties::{tie_in, tie_off};
pub use tiles::{Tile, meander_tiles};
pub use units::{Angle, Mm, Offset};
