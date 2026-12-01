// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/elements/satin_column/rails.py` (`get_rails_to_reverse`,
// `_stitch_distance`, `plot_points_on_rails`) and `lib/elements/satin_column/satin_column.py`
// (`rail_indices`, `_synthesize_rungs`, `flattened_sections`) (https://github.com/inkstitch/inkstitch);
// Copyright (c) 2010 Authors (see git history); changed for Curvyo (see `NOTICE.md`).

//! The rails of a satin column: which subpaths are rails and which rungs, the rails cut into
//! sections at the rungs, and the needle point pairs plotted along each pair of sections.

use kurbo::Point;

use super::PX;
use super::compensation::offset_points;
use crate::line::Line;

/// One subpath of an item: its flattened points in mm and its nodes (the anchors, a closed
/// subpath's first again at its end).
#[derive(Debug, Clone, Copy)]
pub struct Subpath<'a> {
    /// The flattened points; a closed subpath ends on its start.
    pub line: &'a [Point],
    /// The nodes in order.
    pub nodes: &'a [Point],
}

/// A satin column: its rails cut at the rungs into pairs of sections.
#[derive(Debug, Clone, PartialEq)]
pub struct SatinColumn {
    pub(crate) sections: Vec<(Line, Line)>,
}

impl SatinColumn {
    /// The column of an item's subpaths (`specs/0160` criterion 56 (a), (b)): exactly two are the
    /// rails, paired by their nodes when both have as many, else along their lengths; of three
    /// or more the rungs are the subpaths crossing exactly two others. `None` when no two rails
    /// are found: fewer than two subpaths, or three or more of which no other crosses both
    /// rails.
    #[must_use]
    pub fn from_subpaths(subpaths: &[Subpath<'_>]) -> Option<Self> {
        let paths: Vec<(Line, &[Point])> = subpaths
            .iter()
            .map(|s| (Line::new(s.line), s.nodes))
            .filter(|(l, _)| l.points().len() > 1)
            .collect();
        if paths.len() < 2 {
            return None;
        }
        let lines: Vec<&Line> = paths.iter().map(|(l, _)| l).collect();
        let indices = rail_indices(&lines);
        let rails = [paths[indices[0]].0.clone(), paths[indices[1]].0.clone()];
        let reverse = rails_to_reverse(&rails);
        let [a, b] = rails;
        let rails = [
            if reverse.0 { a.reversed() } else { a },
            if reverse.1 { b.reversed() } else { b },
        ];
        if paths.len() == 2 {
            let cuts = node_cuts(&rails, [paths[0].1, paths[1].1], reverse);
            return Self::sections(&rails, &cuts);
        }
        let rungs: Vec<Line> = paths
            .iter()
            .enumerate()
            .filter(|(i, _)| !indices.contains(i))
            .map(|(_, (l, _))| l.clone())
            .collect();
        // Own rule (criterion 56): rungs that cross neither pair of rails make no column.
        if !rungs
            .iter()
            .any(|r| r.intersects(&rails[0]) && r.intersects(&rails[1]))
        {
            return None;
        }
        Self::sections(&rails, &rung_cuts(&rails, &rungs))
    }

    /// The column of two rails drawn in the same direction and sampled alike, paired at the
    /// vertices `cuts` (indices into both), for the rails Curvyo makes from one path (criterion
    /// 56 (c), (d)); between two cuts the rails pair along their lengths. `None` for a rail
    /// without length.
    #[must_use]
    pub fn from_rails(first: &[Point], second: &[Point], cuts: &[usize]) -> Option<Self> {
        let arcs = |points: &[Point]| -> Vec<f64> {
            let mut total = 0.0;
            let mut at = Vec::with_capacity(points.len());
            for (i, p) in points.iter().enumerate() {
                if i > 0 {
                    total += points[i - 1].distance(*p);
                }
                at.push(total);
            }
            cuts.iter().filter_map(|&i| at.get(i).copied()).collect()
        };
        let rails = [Line::new(first), Line::new(second)];
        Self::sections(&rails, &[arcs(first), arcs(second)])
    }

    /// The rails cut at the distances `cuts`, paired section by section, empty pairs left out
    /// (the end of upstream `flattened_sections`; no push compensation).
    fn sections(rails: &[Line; 2], cuts: &[Vec<f64>; 2]) -> Option<Self> {
        if rails.iter().any(|r| r.length() <= 0.0) {
            return None;
        }
        let first = rails[0].cut_multiple(&cuts[0]);
        let second = rails[1].cut_multiple(&cuts[1]);
        let sections: Vec<(Line, Line)> = first
            .into_iter()
            .zip(second)
            .filter_map(|(a, b)| Some((a?, b?)))
            .collect();
        (!sections.is_empty()).then_some(Self { sections })
    }
}

/// Which two of `paths` are the rails (upstream `rail_indices`).
fn rail_indices(paths: &[&Line]) -> [usize; 2] {
    let n = paths.len();
    if n <= 2 {
        return [0, 1];
    }
    let counts: Vec<usize> = (0..n)
        .map(|i| {
            (0..n)
                .filter(|&j| i != j && paths[i].intersects(paths[j]))
                .count()
        })
        .collect();
    let long = |i: usize| paths[i].length() > 0.1 * PX;
    let possible: Vec<usize> = if n == 3 {
        (0..n).filter(|&i| counts[i] == 1 && long(i)).collect()
    } else {
        (0..n).filter(|&i| counts[i] > 2 && long(i)).collect()
    };
    if let [a, b] = possible[..] {
        return [a, b];
    }
    let mut by_length: Vec<usize> = (0..n).collect();
    by_length.sort_by(|&a, &b| paths[b].length().total_cmp(&paths[a].length()));
    [by_length[0], by_length[1]]
}

/// Whether to reverse the first and the second rail (upstream `get_rails_to_reverse`,
/// "automatic"): the second when the rails sampled at ten fractions lie closer with it reversed.
fn rails_to_reverse(rails: &[Line; 2]) -> (bool, bool) {
    let mut lengths = 0.0;
    let mut lengths_reverse = 0.0;
    for i in 0..10 {
        let distance = f64::from(i) / 10.0;
        let p0 = rails[0].interpolate_normalized(distance);
        let p1 = rails[1].interpolate_normalized(distance);
        let p1_reverse = rails[1].interpolate_normalized(1.0 - distance);
        lengths += p0.distance(p1);
        lengths_reverse += p0.distance(p1_reverse);
    }
    (false, lengths > lengths_reverse)
}

/// Where the implied rungs of two rails without rungs cut them (upstream `_synthesize_rungs`):
/// at the inner nodes when both rails have as many nodes (or more than two), else 0.2 px from
/// the start; node `k` of one rail pairs with node `k` of the other. A synthesized rung runs
/// from node to node, so it crosses each rail at its node: the cut is the node's distance along
/// the (reversed) rail, found by a forward scan of its vertices.
fn node_cuts(rails: &[Line; 2], nodes: [&[Point]; 2], reverse: (bool, bool)) -> [Vec<f64>; 2] {
    let equal_length = nodes[0].len() == nodes[1].len();
    let mut cuts: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
    for (i, (points, rev)) in nodes.iter().zip([reverse.0, reverse.1]).enumerate() {
        let mut points: Vec<Point> = points.to_vec();
        if rev {
            points.reverse();
        }
        cuts[i] = if points.len() > 2 || !equal_length {
            let inner = points
                .get(1..points.len().saturating_sub(1))
                .unwrap_or_default();
            let mut from = 0;
            inner
                .iter()
                .map(|&p| rails[i].vertex_arc(p, &mut from))
                .collect()
        } else {
            vec![0.2 * PX]
        };
    }
    let n = cuts[0].len().min(cuts[1].len());
    cuts[0].truncate(n);
    cuts[1].truncate(n);
    cuts
}

/// Where the rungs `rungs` cut the rails (upstream `flattened_sections`): each rail at its
/// crossing with the rung, or its point nearest the rung; a rung that cuts the rails more than
/// twice in all is ignored.
fn rung_cuts(rails: &[Line; 2], rungs: &[Line]) -> [Vec<f64>; 2] {
    let mut cuts: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
    for rung in rungs {
        let crossings = [rails[0].crossings(rung), rails[1].crossings(rung)];
        if crossings[0].len() + crossings[1].len() > 2 {
            continue;
        }
        for (i, rail) in rails.iter().enumerate() {
            let at = crossings[i]
                .first()
                .map_or_else(|| rail.project(rung.nearest_on(rail)), |c| c.0);
            cuts[i].push(at);
        }
    }
    cuts
}

/// The distance from the stitch `pos0`-`pos1` to the one before, at a right angle to the one
/// before and the larger of its two ends (upstream `_stitch_distance`).
fn stitch_distance(pos0: Point, pos1: Point, previous0: Point, previous1: Point) -> f64 {
    let previous = previous1 - previous0;
    if previous.hypot() < 0.01 * PX {
        return Line::new(&[pos0, pos1])
            .nearest(previous0)
            .1
            .distance(previous0);
    }
    let unit = previous / previous.hypot();
    // Upstream `rotate_left`; only the size of each projection counts.
    let normal = kurbo::Vec2::new(-unit.y, unit.x);
    let d0 = pos0 - previous0;
    let d1 = pos1 - previous1;
    d0.dot(normal).abs().max(d1.dot(normal).abs())
}

/// Pairs of needle points, one on each rail, every `spacing` along the longer section of each
/// pair, each pair moved apart by `offset` (mm each side) plus `proportional` of its width
/// (upstream `plot_points_on_rails` without randomness).
pub(crate) fn plot_points_on_rails(
    column: &SatinColumn,
    spacing: f64,
    offset: (f64, f64),
    proportional: (f64, f64),
) -> Vec<(Point, Point)> {
    let process = |a: Point, b: Point| offset_points(a, b, offset, proportional);
    let mut pairs = Vec::new();
    let (mut old0, mut old1) = (Point::ORIGIN, Point::ORIGIN);
    for (i, (path0, path1)) in column.sections.iter().enumerate() {
        let (Some(start0), Some(start1)) = (path0.first(), path1.first()) else {
            continue;
        };
        if i == 0 {
            old0 = start0;
            old1 = start1;
            pairs.push(process(old0, old1));
        }
        let num_points = path0.length().max(path1.length()).max(0.01 * PX) / spacing;
        let section_spacing = 1.0 / num_points;
        let current_spacing = spacing;
        let distance = stitch_distance(start0, start1, old0, old1);
        let mut to_travel = (1.0 - (distance / spacing).min(1.0)) * section_spacing;
        let mut cursor = 0.0;
        let mut iterations = 0;
        while cursor + to_travel <= 1.0 {
            iterations += 1;
            let pos0 = path0.interpolate_normalized(cursor + to_travel);
            let pos1 = path1.interpolate_normalized(cursor + to_travel);
            // Rails coming together or spreading apart: revise the step twice when the spacing
            // is off by more than 5 %.
            if iterations <= 2 {
                let distance = stitch_distance(pos0, pos1, old0, old1);
                if distance > 0.01 * PX
                    && ((current_spacing - distance) / current_spacing).abs() > 0.05
                {
                    to_travel *= current_spacing / distance;
                    if iterations == 1 {
                        to_travel = to_travel.min(1.0 - cursor);
                    }
                    continue;
                }
            }
            cursor += to_travel;
            to_travel = section_spacing;
            old0 = pos0;
            old1 = pos1;
            pairs.push(process(pos0, pos1));
            iterations = 0;
        }
    }
    // One last stitch at the end unless the one before is already really close to it.
    if let Some((end0, end1)) = column.sections.last()
        && let (Some(e0), Some(e1)) = (end0.last(), end1.last())
        && !pairs.is_empty()
        && stitch_distance(e0, e1, old0, old1) > 0.1
    {
        pairs.push(process(e0, e1));
    }
    pairs
}
