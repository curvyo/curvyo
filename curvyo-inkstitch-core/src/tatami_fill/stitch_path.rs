// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/tatami_fill.py` (`nearest_node`, `find_stitch_path`,
// `pick_edge`, `collapse_sequential_outline_edges`, `travel`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The stitch path of a travel fill: a walk over every row of the fill graph, back and forth like
//! mowing a lawn, and the travel stitches between rows routed over the travel graph.

use kurbo::Point;

use super::fill_graph::{FillGraph, PathEdge, Shape};
use crate::RUNNING_TOLERANCE;
use crate::clamp_path::clamp_path_to_polygon;
use crate::multigraph::{Key, MultiGraph, NodeId};
use crate::running_stitch::running_stitch;
use crate::smoothing::smooth_path;
use crate::units::Mm;

/// The travel path's smoothness (upstream `smooth_path(path, 2)`, in px).
const SMOOTHNESS: f64 = 2.0;
/// The smoothing's rounds (upstream's default).
const SMOOTH_ROUNDS: usize = 5;

/// The node of `nodes` nearest `point`, the first on a tie (upstream `nearest_node`).
fn nearest_node(graph: &MultiGraph, nodes: impl Iterator<Item = NodeId>, point: Point) -> NodeId {
    let mut best = (f64::INFINITY, 0);
    for id in nodes {
        let d = graph.node(id).point.distance(point);
        if d < best.0 {
            best = (d, id);
        }
    }
    best.1
}

/// The first edge at `v`, a row first if there is one (upstream `pick_edge`).
fn pick_edge(graph: &MultiGraph, v: NodeId) -> Option<(NodeId, Key)> {
    let nbrs = graph.neighbours(v);
    for (n, keys) in nbrs {
        if keys.iter().any(|(k, _)| *k == Key::Segment) {
            return Some((*n, Key::Segment));
        }
    }
    nbrs.first()
        .and_then(|(n, keys)| keys.first().map(|(k, _)| (*n, *k)))
}

/// Hierholzer's walk over `graph` from `ending`, back to it (adapted from networkx
/// `eulerian_circuit`, as upstream): every edge once, rows taken first.
fn walk(mut graph: MultiGraph, ending: NodeId) -> Vec<PathEdge> {
    let mut path = Vec::new();
    let mut stack: Vec<(NodeId, Option<Key>)> = vec![(ending, None)];
    let mut last: Option<(NodeId, Option<Key>)> = None;
    while let Some(&(current, current_key)) = stack.last() {
        if graph.degree(current) == 0 {
            if let Some((last_vertex, last_key)) = last
                && let Some(key) = last_key
            {
                path.push(PathEdge::new(
                    graph.node(last_vertex).point,
                    graph.node(current).point,
                    key,
                ));
            }
            last = Some((current, current_key));
            stack.pop();
        } else if let Some((next, key)) = pick_edge(&graph, current) {
            stack.push((next, Some(key)));
            graph.remove_edge(current, next, key);
        } else {
            break;
        }
    }
    path
}

/// The path from `start` to `end` over every row of `fill` (upstream `find_stitch_path`): the
/// walk, a way to its first node, and the end on the outline nearest `end`. Without a set start
/// the walk begins at the fill graph's first node.
pub(crate) fn find_stitch_path(
    fill: &FillGraph,
    travel: &MultiGraph,
    start: Option<Point>,
    end: Option<Point>,
    underpath: bool,
) -> Vec<PathEdge> {
    let graph = fill.graph.copy();
    let starting_point = start.unwrap_or_else(|| graph.node(0).point);
    let starting_node = nearest_node(&graph, 0..graph.len(), starting_point);
    let (ending_point, ending_node) = match end {
        Some(end) => (end, nearest_node(&graph, 0..graph.len(), end)),
        None => (starting_point, starting_node),
    };
    let start_at = graph.node(starting_node).point;
    let end_at = graph.node(ending_node).point;
    let outline_of = |p: Point| travel.find(p).and_then(|id| travel.node(id).outline);
    let same_outline = outline_of(start_at) == outline_of(end_at);
    let composed = (!underpath && !same_outline).then(|| compose(&graph, travel));
    let mut path = walk(graph, ending_node);
    if let Some(composed) = composed {
        // Without underpath, travel only runs along an outline: reach the other outline over
        // the rows and the outlines (upstream's composed graph), as rows so it is not collapsed.
        let from = composed.find(start_at);
        let to = composed.find(end_at);
        let route = from
            .zip(to)
            .and_then(|(a, b)| composed.shortest_weighted(a, b))
            .unwrap_or_default();
        for (i, w) in route.windows(2).enumerate() {
            let index = u32::try_from(i).unwrap_or(u32::MAX);
            let key = if composed.has_key(w[0], w[1], Key::Segment) {
                Key::SegmentStart(index)
            } else {
                Key::OutlineStart(index)
            };
            let edge = PathEdge::new(composed.node(w[0]).point, composed.node(w[1]).point, key);
            path.insert(i, edge);
        }
    } else if starting_node != ending_node {
        path.insert(0, PathEdge::new(start_at, end_at, Key::Initial));
    }
    // A start away from the rows' ends is reached by travel; the end has to be on the outline.
    let real_start = nearest_node(travel, 0..travel.len(), starting_point);
    path.insert(
        0,
        PathEdge::new(travel.node(real_start).point, start_at, Key::Outline),
    );
    let on_outline = (0..travel.len()).filter(|&id| travel.node(id).outline.is_some());
    let real_end = nearest_node(travel, on_outline, ending_point);
    path.push(PathEdge::new(
        end_at,
        travel.node(real_end).point,
        Key::Outline,
    ));
    path
}

/// networkx `compose(graph, travel)`: both graphs' nodes, then their edges, the second's data
/// winning.
fn compose(graph: &MultiGraph, travel: &MultiGraph) -> MultiGraph {
    let mut out = MultiGraph::default();
    for g in [graph, travel] {
        for node in g.nodes() {
            match node.outline {
                Some(o) => out.add_tagged(node.point, o, node.projection),
                None => out.add_node(node.point),
            };
        }
    }
    for g in [graph, travel] {
        for (u, v, k, d) in g.edges() {
            let (a, b) = (out.add_node(g.node(u).point), out.add_node(g.node(v).point));
            out.add_edge(a, b, k, d);
        }
    }
    out
}

/// The path with each run of outline steps between two rows collapsed into one step from its
/// first node to its last (upstream `collapse_sequential_outline_edges`).
pub(crate) fn collapse_sequential_outline_edges(
    path: &[PathEdge],
    fill: &FillGraph,
) -> Vec<PathEdge> {
    let g = &fill.graph;
    let mut start_of_run: Option<Point> = None;
    let mut out = Vec::with_capacity(path.len());
    for edge in path {
        if edge.is_segment() {
            if let Some(from) = start_of_run.take() {
                let neighbours = g
                    .find(from)
                    .zip(g.find(edge.from))
                    .is_some_and(|(a, b)| g.has_edge(a, b));
                let key = if neighbours {
                    Key::Outline
                } else {
                    Key::Collapsed
                };
                out.push(PathEdge::new(from, edge.from, key));
            }
            out.push(*edge);
        } else if start_of_run.is_none() {
            start_of_run = Some(edge.from);
        }
    }
    if let (Some(from), Some(last)) = (start_of_run, path.last())
        && from != last.to
    {
        out.push(PathEdge::new(from, last.to, Key::Collapsed));
    }
    out
}

/// The travel stitches from one node of the outline to another (upstream `travel`): the
/// lightest way over the travel graph, smoothed with underpath, kept inside the area, as a
/// running stitch without its first needle point.
pub(crate) fn travel(
    shape: &Shape,
    graph: &MultiGraph,
    edge: &PathEdge,
    running: Mm,
    underpath: bool,
) -> Vec<Point> {
    let route = graph
        .find(edge.from)
        .zip(graph.find(edge.to))
        .and_then(|(a, b)| graph.shortest_weighted(a, b));
    let points: Vec<Point> = match route {
        Some(route) => route.iter().map(|&id| graph.node(id).point).collect(),
        None => vec![edge.from, edge.to],
    };
    // Upstream compares the route (a list) with the edge (a tuple), which always differs, so
    // every route is smoothed with underpath.
    let mut points = if underpath {
        smooth_path(&points, SMOOTHNESS, SMOOTH_ROUNDS)
    } else {
        points
    };
    if points.len() > 1 {
        points = clamp_path_to_polygon(&points, &shape.outlines);
    } else if points.is_empty() {
        return Vec::new();
    }
    running_stitch(&points, running, RUNNING_TOLERANCE)
        .into_iter()
        .skip(1)
        .collect()
}
