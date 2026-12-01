// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/tatami_fill.py` (`build_travel_graph`,
// `add_boundary_travel_nodes`, `weight_edges_by_length`, `get_segments`,
// `process_travel_edges`; https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history); changed for Curvyo (see `NOTICE.md`).

//! The travel graph of a travel fill: the outlines and, with underpath, a grid of edges inside
//! the area, weighted so travel keeps away from the outlines.

use kurbo::Point;

use super::fill_graph::{FillGraph, Shape, add_edges_between_outline_nodes, pair_key, tag_nodes};
use super::travel_edges::build_travel_edges;
use crate::contour_fill::simplify;
use crate::multigraph::{EdgeData, Key, MultiGraph};
use crate::segment_index::SegmentIndex;
use crate::units::PX_MM;

/// An outline edge weighs this many times its length (upstream `boundary_weight`).
const BOUNDARY_WEIGHT: f64 = 3.0;
/// The outline's simplification for the distance weights (upstream 0.5 mm).
const SIMPLIFY_MM: f64 = 0.5;
/// The cell of the segment index: the travel grating's spacing (`adrs.md` EM41).
const CELL_MM: f64 = 2.0;

/// The travel graph of `fill` in `shape` (upstream `build_travel_graph`): the fill graph's nodes,
/// the outlines joined node to node and, with `underpath`, the travel grating inside the area;
/// without it or without a grating, outline nodes every pixel. Weights are in px as upstream's
/// (`adrs.md` EM41).
pub(crate) fn build_travel_graph(
    fill: &mut FillGraph,
    shape: &Shape,
    angle: f64,
    underpath: bool,
) -> MultiGraph {
    let mut graph = MultiGraph::default();
    for node in fill.graph.nodes() {
        let id = graph.add_node(node.point);
        if let Some(outline) = node.outline {
            graph.add_tagged(node.point, outline, node.projection);
        }
        debug_assert_eq!(id, graph.len() - 1);
    }
    let travel = if underpath {
        build_travel_edges(shape, angle)
    } else {
        None
    };
    if let Some((boundary_points, _)) = &travel {
        tag_nodes(&mut graph, shape, boundary_points);
    } else {
        add_boundary_travel_nodes(&mut graph, shape);
    }
    add_edges_between_outline_nodes(&mut graph, false);
    if let Some((_, edges)) = travel {
        process_travel_edges(&mut graph, fill, shape, &edges);
    }
    graph
}

/// A node every pixel along each outline, and at each of its vertices (upstream
/// `add_boundary_travel_nodes`).
fn add_boundary_travel_nodes(graph: &mut MultiGraph, shape: &Shape) {
    for (index, outline) in shape.outlines.iter().enumerate() {
        let mut prev: Option<Point> = None;
        for &point in outline.points() {
            if let Some(prev) = prev {
                let length = point.distance(prev) / PX_MM;
                if length > 1.0 {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let whole = length as usize; // Python's int(): toward zero
                    for i in 1..whole {
                        #[allow(clippy::cast_precision_loss)] // a pixel count
                        let at = i as f64 * PX_MM;
                        let sub = prev + (point - prev) * (at / (length * PX_MM));
                        graph.add_tagged(sub, index, outline.project(sub));
                    }
                }
            }
            graph.add_tagged(point, index, outline.project(point));
            prev = Some(point);
        }
    }
}

/// Every edge weighed by `multiplier` times its length in px (upstream
/// `weight_edges_by_length`).
fn weight_edges_by_length(graph: &mut MultiGraph, multiplier: f64) {
    for (u, v, key, data) in graph.edges() {
        let length = graph.node(u).point.distance(graph.node(v).point) / PX_MM;
        let weighted = EdgeData {
            weight: Some(multiplier * length),
            ..data
        };
        graph.add_edge(u, v, key, weighted);
    }
}

/// The needle lines of the fill graph's row edges, in edge order (upstream `get_segments`).
fn get_segments(fill: &FillGraph) -> Vec<Vec<Point>> {
    let g = &fill.graph;
    g.edges()
        .into_iter()
        .filter(|(_, _, k, _)| k.is_segment())
        .filter_map(|(u, v, _, _)| {
            fill.segments
                .get(&pair_key(g.node(u).point, g.node(v).point))
                .map(|s| s.geometry.clone())
        })
        .collect()
}

/// The outlines weighted, then each travel edge added with a weight that falls with its distance
/// from the outlines, and noted under every row it crosses (upstream `process_travel_edges`).
fn process_travel_edges(
    graph: &mut MultiGraph,
    fill: &mut FillGraph,
    shape: &Shape,
    travel_edges: &[(Point, Point)],
) {
    weight_edges_by_length(graph, BOUNDARY_WEIGHT);
    let segments = get_segments(fill);
    let lines: Vec<&[Point]> = segments.iter().map(Vec::as_slice).collect();
    let mut rows = SegmentIndex::new(&lines, CELL_MM);
    let simplified: Vec<Vec<Point>> = shape
        .outlines
        .iter()
        .map(|o| simplify(o.points(), SIMPLIFY_MM))
        .collect();
    let outline_lines: Vec<&[Point]> = simplified.iter().map(Vec::as_slice).collect();
    let outline = SegmentIndex::new(&outline_lines, CELL_MM);
    for &(p1, p2) in travel_edges {
        let (u, v) = (graph.add_node(p1), graph.add_node(p2));
        for row in rows.crossed_lines(p1, p2) {
            let line = &segments[row];
            let (Some(&a), Some(&b)) = (line.first(), line.last()) else {
                continue;
            };
            if let Some(data) = fill.segments.get_mut(&pair_key(a, b)) {
                data.underpath.push((u, v));
            }
        }
        let distance = outline.distance(p1, p2) / PX_MM;
        let weight = p1.distance(p2) / PX_MM / (distance + 0.1);
        graph.add_edge(
            u,
            v,
            Key::Travel,
            EdgeData {
                outline: None,
                weight: Some(weight),
            },
        );
    }
}
