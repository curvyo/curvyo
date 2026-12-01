// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/elements/satin_column/underlay.py` (`do_underlay_stitch_groups`,
// `_do_center_walk`, `_do_contour_underlay`, `_do_zigzag_underlay`) and
// `lib/elements/satin_column/satin_column.py` (`get_center_line_stitches`)
// (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The underlays of a satin column, in sewing order: centre walk, contour, zigzag.

use kurbo::Point;

use super::compensation::apply_push_comp;
use super::rails::{SatinColumn, plot_points_on_rails};
use super::{RAIL_TOLERANCE, SatinColumnSettings, add_running_stitches};
use crate::line::Line;
use crate::{Mm, running_stitch};

/// Upstream's default centre walk position between the rails, 50 %.
const CENTRE_POSITION: f64 = 0.5;

/// The underlay stitch groups in sewing order (upstream `do_underlay_stitch_groups` without an
/// end point).
pub(crate) fn underlays(column: &SatinColumn, s: &SatinColumnSettings) -> Vec<Vec<Point>> {
    let mut groups = Vec::new();
    if let Some(walk) = s.centre_walk {
        groups.push(centre_walk(column, walk.stitch_length, walk.repeats));
    }
    if let Some(contour) = s.contour {
        groups.extend(contour_underlay(
            column,
            s,
            contour.stitch_length,
            contour.inset.get(),
        ));
    }
    if let Some(zigzag) = s.zigzag {
        groups.extend(zigzag_underlay(
            column,
            s,
            zigzag.spacing.get(),
            zigzag.inset.get(),
        ));
    }
    groups.retain(|g| !g.is_empty());
    groups
}

/// A running stitch on the centre line, there and back `repeats` times in all (upstream
/// `_do_center_walk` over `get_center_line_stitches`).
fn centre_walk(column: &SatinColumn, stitch_length: Mm, repeats: u8) -> Vec<Point> {
    let pairs = plot_points_on_rails(
        column,
        RAIL_TOLERANCE.get(),
        (0.0, 0.0),
        (-CENTRE_POSITION, -(1.0 - CENTRE_POSITION)),
    );
    let centre: Vec<Point> = pairs.iter().map(|p| p.0).collect();
    let mut stitches = running_stitch(&centre, stitch_length, RAIL_TOLERANCE);
    if stitches.len() == 1 {
        stitches.push(stitches[0]);
    }
    let count = stitches.len();
    for i in 0..repeats.max(1) - 1 {
        if i % 2 == 0 {
            let back: Vec<Point> = stitches[..count].iter().rev().copied().collect();
            stitches.extend(back);
        } else {
            let forth: Vec<Point> = stitches[..count].to_vec();
            stitches.extend(forth);
        }
    }
    stitches
}

/// Up one rail and down the other, inset from each by `inset` (upstream `_do_contour_underlay`
/// without an end point and not for the zigzag method).
fn contour_underlay(
    column: &SatinColumn,
    s: &SatinColumnSettings,
    stitch_length: Mm,
    inset: f64,
) -> Vec<Vec<Point>> {
    let pairs = plot_points_on_rails(column, RAIL_TOLERANCE.get(), (-inset, -inset), (0.0, 0.0));
    if pairs.is_empty() {
        return Vec::new();
    }
    let side = |pick: fn(&(Point, Point)) -> Point| {
        let points: Vec<Point> = pairs.iter().map(pick).collect();
        let stitched = running_stitch(&points, stitch_length, RAIL_TOLERANCE);
        apply_push_comp(&Line::new(&stitched), inset, inset)
            .points()
            .to_vec()
    };
    let mut first = side(|p| p.0);
    let mut second = side(|p| p.1);
    if s.centre_walk_is_odd() {
        first.reverse();
    } else {
        second.reverse();
    }
    let (Some(&end), Some(&start)) = (first.last(), second.first()) else {
        return vec![first, second];
    };
    let mut group = first;
    add_running_stitches(end, start, &mut group);
    group.extend(second);
    vec![group]
}

/// A zigzag from rail to rail and back over the points between, `spacing` peak to peak, inset
/// by `inset` (upstream `_do_zigzag_underlay` without an end point or maximum stitch length).
fn zigzag_underlay(
    column: &SatinColumn,
    s: &SatinColumnSettings,
    spacing: f64,
    inset: f64,
) -> Vec<Vec<Point>> {
    let mut pairs = plot_points_on_rails(column, spacing / 2.0, (-inset, -inset), (0.0, 0.0));
    if s.centre_walk_is_odd() {
        pairs.reverse();
    }
    let pick = |i: usize, p: &(Point, Point)| if i.is_multiple_of(2) { p.0 } else { p.1 };
    let forth: Vec<Point> = pairs.iter().enumerate().map(|(i, p)| pick(i, p)).collect();
    let back: Vec<Point> = pairs
        .iter()
        .enumerate()
        .map(|(i, p)| pick(i + 1, p))
        .rev()
        .collect();
    vec![forth, back]
}
