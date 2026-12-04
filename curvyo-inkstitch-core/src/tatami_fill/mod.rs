// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/fill.py` (`legacy_fill`, `section_to_stitches`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The tatami fill (`specs/0160-embroidery` criteria 8, 72): an area cut by a grating of parallel
//! rows, the rows pulled into contiguous sections stitched back and forth with staggered ends.

mod fill_graph;
mod grating;
mod runs;
mod stitch_path;
mod travel_edges;
mod travel_fill;
mod travel_graph;

use kurbo::Point;

use grating::intersect_region_with_grating;
use runs::{RowStitch, pull_runs, stitch_row};

pub(crate) use fill_graph::Shape;
pub use travel_fill::{TravelEnds, tatami_fill_rows_travel, tatami_fill_travel};
pub(crate) use travel_fill::{drawn_rows_travel, per_polygon, stitched_rows_travel};

use crate::{Angle, Mm};

/// The numbers of a tatami fill (criteria 8, 72).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tatami {
    /// The row angle.
    pub angle: Angle,
    /// The spacing of the rows at the side the grating starts from.
    pub row_spacing: Mm,
    /// The spacing the rows grow to at the other side, if any (upstream `end_row_spacing`).
    pub end_row_spacing: Option<Mm>,
    /// The longest stitch along a row.
    pub max_stitch: Mm,
    /// The rows before the stitch-end stagger repeats (upstream `staggers`, its default 4).
    pub staggers: u8,
}

/// The tatami fill of the even-odd area of `rings` (closed polygons in mm, Y down as on the
/// page): one needle point list per section, each row stitched against the last, so every stitch
/// is at most `max_stitch` long along a row. A section is entered by a jump (upstream
/// `legacy_fill`; no travel graph in slice 1).
#[must_use]
pub fn tatami_fill(rings: &[Vec<Point>], t: &Tatami) -> Vec<Vec<Point>> {
    tatami_fill_rows(rings, t, &|_| true)
}

/// How many grating lines cross the even-odd area of `rings`, from the first that does to the
/// last (`adrs.md` EM22: the rows' indices are `0 .. n`).
#[must_use]
pub fn tatami_row_count(rings: &[Vec<Point>], t: &Tatami) -> usize {
    let rings: Vec<Vec<Point>> = rings.iter().filter(|r| r.len() >= 3).cloned().collect();
    let spacing = t.row_spacing.get().max(0.1);
    let end_spacing = t.end_row_spacing.map(|e| e.get().max(0.1));
    intersect_region_with_grating(&rings, t.angle.radians(), spacing, end_spacing)
        .last()
        .map_or(0, |row| row.index + 1)
}

/// The tatami fill of `rings` sewing only the grating rows whose index `sewn` keeps, each whole
/// (a Gradient's share, `specs/0160` criterion 85): the kept rows are pulled into sections as if
/// they were neighbours, so a gap of skipped rows does not break a section.
#[must_use]
pub fn tatami_fill_rows(
    rings: &[Vec<Point>],
    t: &Tatami,
    sewn: &dyn Fn(usize) -> bool,
) -> Vec<Vec<Point>> {
    let angle = t.angle.radians();
    let spacing = t.row_spacing.get().max(0.1);
    let end_spacing = t.end_row_spacing.map(|e| e.get().max(0.1));
    let rings: Vec<Vec<Point>> = rings.iter().filter(|r| r.len() >= 3).cloned().collect();
    let kept: Vec<_> = intersect_region_with_grating(&rings, angle, spacing, end_spacing)
        .into_iter()
        .filter(|row| sewn(row.index))
        .collect();
    let widest_gap = kept
        .windows(2)
        .map(|w| w[1].index - w[0].index)
        .max()
        .unwrap_or(1);
    #[allow(clippy::cast_precision_loss)] // a row count
    let gap = widest_gap.max(1) as f64;
    let rows: Vec<_> = kept.into_iter().map(|row| row.runs).collect();
    let same_run_spacing = end_spacing.map_or(spacing, |e| e.max(spacing)) * gap;
    let row = RowStitch {
        angle,
        spacing,
        max_stitch: t.max_stitch.get().max(0.1),
        staggers: f64::from(t.staggers),
    };
    pull_runs(rows, &rings, same_run_spacing, angle)
        .into_iter()
        .map(|section| {
            let mut stitches = Vec::new();
            for (index, &(beg, end)) in section.iter().enumerate() {
                let (beg, end) = if index % 2 == 1 {
                    (end, beg)
                } else {
                    (beg, end)
                };
                stitch_row(&mut stitches, beg, end, row);
            }
            stitches
        })
        .filter(|stitches| !stitches.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Point> {
        vec![
            Point::new(x, y),
            Point::new(x + w, y),
            Point::new(x + w, y + h),
            Point::new(x, y + h),
        ]
    }

    fn numbers(degrees: f64, spacing: f64) -> Tatami {
        Tatami {
            angle: Angle::from_degrees(degrees).unwrap(),
            row_spacing: Mm::new(spacing).unwrap(),
            end_row_spacing: None,
            max_stitch: Mm::new(3.0).unwrap(),
            staggers: 4,
        }
    }

    fn fill(rings: &[Vec<Point>]) -> Vec<Vec<Point>> {
        tatami_fill(rings, &numbers(0.0, 0.25))
    }

    #[test]
    fn a_rectangle_fills_with_horizontal_rows_inside_with_short_stitches() {
        let sections = fill(&[rect(10.0, 20.0, 50.0, 30.0)]);
        assert_eq!(sections.len(), 1);
        let points = &sections[0];
        for p in points {
            assert!(
                p.x >= 10.0 - 0.1 && p.x <= 60.0 + 0.1 && p.y >= 20.0 - 0.1 && p.y <= 50.0 + 0.1
            );
        }
        for pair in points.windows(2) {
            assert!(pair[0].distance(pair[1]) <= 3.0 + 1e-9, "criterion 8");
        }
        let mut ys: Vec<f64> = points.iter().map(|p| p.y).collect();
        ys.sort_by(f64::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        assert!(ys.len() > 100);
        for pair in ys.windows(2) {
            assert!(
                (pair[1] - pair[0] - 0.25).abs() < 0.05,
                "rows 0.25 mm apart"
            );
        }
    }

    #[test]
    fn the_stitch_ends_of_neighbouring_rows_are_offset() {
        let sections = fill(&[rect(10.0, 20.0, 50.0, 30.0)]);
        let points = &sections[0];
        // The x of the first inner stitch of each row, modulo the stitch length.
        let mut phases = Vec::new();
        let mut row_y: Option<f64> = None;
        for p in points {
            if row_y.is_none_or(|y| (p.y - y).abs() > 1e-9) {
                row_y = Some(p.y);
                phases.push(None);
            } else if let Some(slot @ None) = phases.last_mut()
                && p.x > 10.0 + 1e-6
                && p.x < 60.0 - 1e-6
            {
                *slot = Some(p.x.rem_euclid(3.0));
            }
        }
        let phases: Vec<f64> = phases.into_iter().flatten().collect();
        for pair in phases[..8].windows(2) {
            assert!((pair[0] - pair[1]).abs() > 0.5, "staggered: {phases:?}");
        }
    }

    #[test]
    fn a_hole_stays_unstitched_and_splits_the_rows_into_sections() {
        let outer = rect(0.0, 0.0, 40.0, 40.0);
        let mut hole = rect(10.0, 10.0, 20.0, 20.0);
        hole.reverse();
        let sections = fill(&[outer, hole]);
        assert!(sections.len() >= 2, "{}", sections.len());
        for p in sections.iter().flatten() {
            let strictly_inside_hole = p.x > 10.01 && p.x < 29.99 && p.y > 10.01 && p.y < 29.99;
            assert!(!strictly_inside_hole, "{p:?}");
        }
        // No stitch inside a section crosses the hole.
        for section in &sections {
            for pair in section.windows(2) {
                let mid = pair[0].midpoint(pair[1]);
                assert!(!(mid.x > 10.01 && mid.x < 29.99 && mid.y > 10.01 && mid.y < 29.99));
            }
        }
    }

    #[test]
    fn an_angle_turns_the_rows() {
        let sections = tatami_fill(&[rect(0.0, 0.0, 30.0, 30.0)], &numbers(90.0, 0.5));
        let points = &sections[0];
        // At 90 degrees the rows are vertical: the first stitches share one x.
        assert!((points[0].x - points[1].x).abs() < 1e-9);
    }

    /// The distinct row heights of the needle points, top first.
    fn row_ys(points: &[Point]) -> Vec<f64> {
        let mut ys: Vec<f64> = points.iter().map(|p| p.y).collect();
        ys.sort_by(f64::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        ys
    }

    #[test]
    fn end_row_spacing_grows_the_gaps_across_the_area() {
        // Criterion 72: the grating starts at the top edge (angle 0, Y down).
        let t = Tatami {
            end_row_spacing: Mm::new(0.5),
            ..numbers(0.0, 0.25)
        };
        let sections = tatami_fill(&[rect(10.0, 20.0, 50.0, 30.0)], &t);
        let ys = row_ys(&sections.concat());
        assert_eq!(ys.len(), 84);
        assert_eq!(
            row_ys(&fill(&[rect(10.0, 20.0, 50.0, 30.0)]).concat()).len(),
            120
        );
        let gaps: Vec<f64> = ys.windows(2).map(|w| w[1] - w[0]).collect();
        assert!((gaps[0] - 0.25).abs() < 0.01, "{}", gaps[0]);
        assert!(
            (gaps[gaps.len() - 1] - 0.494).abs() < 0.01,
            "{}",
            gaps[gaps.len() - 1]
        );
        for w in gaps.windows(2) {
            assert!(w[1] >= w[0] - 1e-9);
        }
    }

    #[test]
    fn two_staggers_repeat_every_second_row() {
        let t = Tatami {
            staggers: 2,
            ..numbers(0.0, 0.25)
        };
        let points = tatami_fill(&[rect(10.0, 20.0, 50.0, 30.0)], &t).concat();
        // The first inner stitch of each row, modulo the stitch length.
        let mut phases: Vec<f64> = Vec::new();
        for y in row_ys(&points) {
            let xs: Vec<f64> = points
                .iter()
                .filter(|p| (p.y - y).abs() < 1e-6 && p.x > 10.0 + 1e-6 && p.x < 60.0 - 1e-6)
                .map(|p| p.x)
                .collect();
            phases.push(xs.iter().copied().fold(f64::MAX, f64::min).rem_euclid(3.0));
        }
        let circular = |a: f64, b: f64| {
            let d = (a - b).rem_euclid(3.0);
            d.min(3.0 - d)
        };
        for k in 0..phases.len() - 2 {
            assert!(circular(phases[k], phases[k + 2]) < 0.05);
            assert!((circular(phases[k], phases[k + 1]) - 1.5).abs() < 0.05);
        }
    }
}
