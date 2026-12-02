// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/tatami_fill.py` (`tatami_fill`, `path_to_stitches`),
// `lib/stitches/guided_fill.py` (`guided_fill`'s component loop, `path_to_stitches`),
// `lib/stitches/circular_fill.py` (`path_to_stitches`), `lib/stitches/linear_gradient_fill.py`
// (`_get_stitch_groups`, `remove_start_end_travel`) and `lib/elements/fill_stitch.py` (the
// shapes in order of their distance from the start; https://github.com/inkstitch/inkstitch);
// Copyright (c) 2010 Authors (see git history); changed for Curvyo (see `NOTICE.md`).

//! The travel fills (`specs/0160-embroidery` criteria 108, 110, 112): rows sewn in one block per
//! polygon, joined by travel stitches routed inside the area instead of jumps.

use kurbo::Point;

use super::Tatami;
use super::fill_graph::{FillGraph, Shape, build_fill_stitch_graph, graph_make_valid};
use super::grating::intersect_region_with_grating;
use super::runs::{RowStitch, stitch_row};
use super::stitch_path::{collapse_sequential_outline_edges, find_stitch_path, travel};
use super::travel_graph::build_travel_graph;
use crate::multigraph::Key;
use crate::polygon::polygons;
use crate::units::Mm;

/// Where a travel fill's needle begins and ends, in mm; `None` is upstream's default (the start
/// at the graph's first node, the end back near the start).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TravelEnds {
    /// Where the fill begins (upstream `starting_point`).
    pub start: Option<Point>,
    /// Where the fill ends (upstream `ending_point`).
    pub end: Option<Point>,
}

/// How a row edge is sewn.
#[derive(Clone, Copy)]
pub(crate) enum Rows {
    /// A tatami row from end to end with staggered stitches (upstream `stitch_row`).
    Tatami(RowStitch),
    /// The row's own needle points (Guided and Circular, whose rows are stitched already).
    AsDrawn,
}

/// A travel fill's settings beside its rows.
#[derive(Clone, Copy)]
pub(crate) struct Plan {
    /// The fill angle the travel gratings turn with.
    pub(crate) angle: f64,
    /// Travel may run inside the area under the rows (upstream `underpath`).
    pub(crate) underpath: bool,
    /// The travel running stitch's length.
    pub(crate) running: Mm,
    pub(crate) rows: Rows,
}

/// One needle point and whether it is travel.
type Tagged = (Point, bool);

fn push(out: &mut Vec<Tagged>, p: Point, travel: bool) {
    match out.last_mut() {
        // The same point again is one needle point (no stitch of length 0); a row's start keeps
        // its row.
        Some(last) if last.0 == p => last.1 &= travel,
        _ => out.push((p, travel)),
    }
}

/// The stitches of `path` (upstream `path_to_stitches`): rows sewn, other steps travelled, and
/// each sewn row's travel edges taken out of the travel graph.
fn path_to_stitches(
    shape: &Shape,
    path: &[super::fill_graph::PathEdge],
    travel_graph: &mut crate::multigraph::MultiGraph,
    fill: &FillGraph,
    plan: Plan,
) -> Vec<Tagged> {
    let path = collapse_sequential_outline_edges(path, fill);
    let mut out: Vec<Tagged> = Vec::new();
    if let Some(first) = path.first()
        && !first.is_segment()
    {
        push(&mut out, first.from, true);
    }
    for edge in &path {
        if edge.is_segment() {
            let mut row = Vec::new();
            match plan.rows {
                Rows::Tatami(r) => stitch_row(&mut row, edge.from, edge.to, r),
                Rows::AsDrawn => {
                    let mut line = fill
                        .segment(edge.from, edge.to)
                        .map_or_else(|| vec![edge.from, edge.to], |s| s.geometry.clone());
                    if line.first() != Some(&edge.from) {
                        line.reverse();
                    }
                    row = line;
                }
            }
            for p in row {
                push(&mut out, p, false);
            }
            if let Some(data) = fill.segment(edge.from, edge.to) {
                for &(u, v) in &data.underpath {
                    travel_graph.remove_edge(u, v, Key::Travel);
                }
            }
        } else {
            for p in travel(shape, travel_graph, edge, plan.running, plan.underpath) {
                push(&mut out, p, true);
            }
        }
    }
    out
}

/// The rows `segments` of `shape` sewn as travel fills: one stitch list per connected part of the
/// fill graph (upstream raises on a disconnected tatami graph; Guided plans each part, as here),
/// empty when the rows give no graph.
fn plan_rows(
    shape: &Shape,
    segments: &[Vec<Point>],
    ends: TravelEnds,
    plan: Plan,
) -> Vec<Vec<Tagged>> {
    let fill = build_fill_stitch_graph(shape, segments, ends.start, ends.end);
    if fill.graph.has_no_edge() {
        return Vec::new();
    }
    let components = fill.graph.components();
    let parts: Vec<FillGraph> = if components.len() == 1 && matches!(plan.rows, Rows::Tatami(_)) {
        vec![fill]
    } else {
        components.iter().map(|mask| fill.component(mask)).collect()
    };
    let mut out = Vec::new();
    for mut part in parts {
        if part.graph.has_no_edge() {
            continue;
        }
        graph_make_valid(&mut part.graph);
        let mut travel_graph = build_travel_graph(&mut part, shape, plan.angle, plan.underpath);
        let path = find_stitch_path(&part, &travel_graph, ends.start, ends.end, plan.underpath);
        let stitches = path_to_stitches(shape, &path, &mut travel_graph, &part, plan);
        if stitches.len() >= 2 {
            out.push(stitches);
        }
    }
    out
}

/// The polygons of `rings` in order (by distance from the start when one is set, as upstream's
/// shapes), each filled by `fill` from where the last one ended; the set end goes to the last.
pub(crate) fn per_polygon(
    rings: &[Vec<Point>],
    ends: TravelEnds,
    fill: &mut dyn FnMut(&Shape, TravelEnds) -> Vec<Vec<Point>>,
) -> Vec<Vec<Point>> {
    let mut shapes: Vec<Shape> = polygons(rings).iter().map(Shape::new).collect();
    if let Some(start) = ends.start {
        let distance = |s: &Shape| {
            if s.contains(start) {
                0.0
            } else {
                s.outlines
                    .iter()
                    .map(|o| o.nearest(start).1.distance(start))
                    .fold(f64::INFINITY, f64::min)
            }
        };
        shapes.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
    }
    let count = shapes.len();
    let mut start = ends.start;
    let mut out = Vec::new();
    for (i, shape) in shapes.iter().enumerate() {
        let end = if i + 1 == count { ends.end } else { None };
        let runs = fill(shape, TravelEnds { start, end });
        if let Some(&last) = runs.last().and_then(|r| r.last()) {
            start = Some(last);
        }
        out.extend(runs);
    }
    out
}

fn untagged(runs: Vec<Vec<Tagged>>) -> Vec<Vec<Point>> {
    runs.into_iter()
        .map(|r| r.into_iter().map(|(p, _)| p).collect())
        .collect()
}

/// The tatami rows of `shape` that `sewn` keeps, as two-point lines.
fn tatami_segments(shape: &Shape, t: &Tatami, sewn: &dyn Fn(usize) -> bool) -> Vec<Vec<Point>> {
    let spacing = t.row_spacing.get().max(0.1);
    let end_spacing = t.end_row_spacing.map(|e| e.get().max(0.1));
    intersect_region_with_grating(&shape.rings, t.angle.radians(), spacing, end_spacing)
        .into_iter()
        .filter(|row| sewn(row.index))
        .flat_map(|row| row.runs)
        .map(|(a, b)| vec![a, b])
        .collect()
}

fn row_stitch(t: &Tatami) -> RowStitch {
    RowStitch {
        angle: t.angle.radians(),
        spacing: t.row_spacing.get().max(0.1),
        max_stitch: t.max_stitch.get().max(0.1),
        staggers: f64::from(t.staggers),
    }
}

/// The tatami fill of the even-odd area of `rings` with Travel on (upstream `tatami_fill`): per
/// polygon one block of rows from `ends.start` to `ends.end`, the rows joined by travel stitches
/// routed inside the area under the rows still to come, at most `t.max_stitch` long. An area the
/// rows miss sews nothing (the Travel-off fill's behaviour, not upstream's outline run).
#[must_use]
pub fn tatami_fill_travel(rings: &[Vec<Point>], t: &Tatami, ends: TravelEnds) -> Vec<Vec<Point>> {
    let plan = Plan {
        angle: t.angle.radians(),
        underpath: true,
        running: t.max_stitch,
        rows: Rows::Tatami(row_stitch(t)),
    };
    per_polygon(rings, ends, &mut |shape, ends| {
        untagged(plan_rows(
            shape,
            &tatami_segments(shape, t, &|_| true),
            ends,
            plan,
        ))
    })
}

/// The tatami rows of `rings` that `sewn` keeps with Travel on, as a Gradient sews its share
/// (`adrs.md` EM41, upstream `linear_gradient_fill.py`): travel along the outlines only, and the
/// travel before the first row and after the last left out (upstream `remove_start_end_travel`).
#[must_use]
pub fn tatami_fill_rows_travel(
    rings: &[Vec<Point>],
    t: &Tatami,
    sewn: &dyn Fn(usize) -> bool,
    ends: TravelEnds,
) -> Vec<Vec<Point>> {
    let plan = Plan {
        angle: t.angle.radians(),
        underpath: false,
        running: t.max_stitch,
        rows: Rows::Tatami(row_stitch(t)),
    };
    per_polygon(rings, ends, &mut |shape, ends| {
        let runs = plan_rows(shape, &tatami_segments(shape, t, sewn), ends, plan);
        runs.into_iter()
            .map(|run| {
                let first = run.iter().position(|s| !s.1).unwrap_or(0);
                let last = run.iter().rposition(|s| !s.1).map_or(run.len(), |i| i + 1);
                run[first..last.max(first)]
                    .iter()
                    .map(|s| s.0)
                    .collect::<Vec<Point>>()
            })
            .filter(|r| r.len() >= 2)
            .collect()
    })
}

/// Already stitched rows (Guided parts, Circular spiral parts) of one polygon joined by travel
/// with underpath (upstream `guided_fill`'s and `circular_fill`'s graphs and `path_to_stitches`).
pub(crate) fn stitched_rows_travel(
    shape: &Shape,
    rows: &[Vec<Point>],
    ends: TravelEnds,
    running: Mm,
) -> Vec<Vec<Point>> {
    drawn_rows_travel(shape, rows, ends, running, (0.0, true))
}

/// Already stitched rows of one polygon joined by travel along gratings at `travel.0` radians,
/// under the rows when `travel.1` (the half cross and tartan routes, upstream `path_to_stitches`
/// of `cross_stitch_half.py` and `circular_fill.py` without underpath).
pub(crate) fn drawn_rows_travel(
    shape: &Shape,
    rows: &[Vec<Point>],
    ends: TravelEnds,
    running: Mm,
    travel: (f64, bool),
) -> Vec<Vec<Point>> {
    let plan = Plan {
        angle: travel.0,
        underpath: travel.1,
        running,
        rows: Rows::AsDrawn,
    };
    let rows: Vec<Vec<Point>> = rows.iter().filter(|r| r.len() >= 2).cloned().collect();
    untagged(plan_rows(shape, &rows, ends, plan))
}

#[cfg(test)]
#[path = "travel_tests.rs"]
mod tests;
