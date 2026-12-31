// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/tatami_fill.py` (`PathEdge`, `which_outline`, `project`,
// `build_fill_stitch_graph`, `insert_node`, `tag_nodes_with_outline_and_projection`,
// `add_edges_between_outline_nodes`, `graph_make_valid`;
// https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The fill stitch graph of a travel fill: the rows' ends as nodes on the area's outlines, the
//! rows and the outline pieces between their ends as edges, every node of even degree.

use std::collections::BTreeMap;

use kurbo::Point;

use crate::eulerize::eulerize;
use crate::line::Line;
use crate::multigraph::{EdgeData, Key, MultiGraph, NodeId, point_key};
use crate::polygon::{Polygon, ring_contains};
use crate::units::PX_MM;

/// One step of a stitch path: from one node to another along an edge of `key` (upstream
/// `PathEdge`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PathEdge {
    pub(crate) from: Point,
    pub(crate) to: Point,
    pub(crate) key: Key,
}

impl PathEdge {
    pub(crate) const fn new(from: Point, to: Point, key: Key) -> Self {
        Self { from, to, key }
    }

    pub(crate) const fn is_segment(&self) -> bool {
        self.key.is_segment()
    }
}

/// The area of one polygon: its outlines as closed lines, the outer one first (shapely's
/// `shape.boundary`), each with its bounds.
pub(crate) struct Shape {
    pub(crate) outlines: Vec<Line>,
    pub(crate) rings: Vec<Vec<Point>>,
    bounds: Vec<(Point, Point)>,
    area: f64,
}

impl Shape {
    pub(crate) fn new(polygon: &Polygon) -> Self {
        let rings: Vec<Vec<Point>> = std::iter::once(&polygon.exterior)
            .chain(&polygon.holes)
            .cloned()
            .collect();
        let outlines: Vec<Line> = rings
            .iter()
            .map(|r| {
                let mut points = r.clone();
                points.push(r[0]);
                Line::new(&points)
            })
            .collect();
        let bounds = rings
            .iter()
            .map(|r| {
                r.iter().fold((r[0], r[0]), |(lo, hi), p| {
                    (
                        Point::new(lo.x.min(p.x), lo.y.min(p.y)),
                        Point::new(hi.x.max(p.x), hi.y.max(p.y)),
                    )
                })
            })
            .collect();
        Self {
            outlines,
            rings,
            bounds,
            area: polygon.area(),
        }
    }

    pub(crate) const fn area(&self) -> f64 {
        self.area
    }

    /// Whether `p` lies inside the area (even-odd).
    pub(crate) fn contains(&self, p: Point) -> bool {
        self.rings.iter().filter(|r| ring_contains(r, p)).count() % 2 == 1
    }

    /// The outline `p` lies nearest to, the first on a tie (upstream `which_outline`); outlines
    /// whose bounds are farther than the best so far are skipped.
    pub(crate) fn which_outline(&self, p: Point) -> usize {
        let mut best = (f64::INFINITY, 0);
        for (i, (line, b)) in self.outlines.iter().zip(&self.bounds).enumerate() {
            let dx = (b.0.x - p.x).max(p.x - b.1.x).max(0.0);
            let dy = (b.0.y - p.y).max(p.y - b.1.y).max(0.0);
            if libm::hypot(dx, dy) >= best.0 {
                continue;
            }
            let d = line.nearest(p).1.distance(p);
            if d < best.0 {
                best = (d, i);
            }
        }
        best.1
    }

    /// How far along outline `outline` the point nearest `p` lies (upstream `project`).
    pub(crate) fn project(&self, p: Point, outline: usize) -> f64 {
        self.outlines[outline].project(p)
    }
}

/// A row's data on the fill stitch graph: its needle line and the travel edges under it (as
/// node pairs of its travel graph).
#[derive(Debug, Clone, Default)]
pub(crate) struct SegmentData {
    pub(crate) geometry: Vec<Point>,
    pub(crate) underpath: Vec<(NodeId, NodeId)>,
}

/// The key of a node pair, the same both ways.
pub(crate) type PairKey = ((u64, u64), (u64, u64));

pub(crate) fn pair_key(a: Point, b: Point) -> PairKey {
    let (ka, kb) = (point_key(a), point_key(b));
    if ka <= kb { (ka, kb) } else { (kb, ka) }
}

/// The fill stitch graph and the data of its `segment` edges.
#[derive(Debug, Clone, Default)]
pub(crate) struct FillGraph {
    pub(crate) graph: MultiGraph,
    pub(crate) segments: BTreeMap<PairKey, SegmentData>,
}

impl FillGraph {
    /// The subgraph of one component, copied as networkx's `subgraph(c).copy()`.
    pub(crate) fn component(&self, mask: &[bool]) -> Self {
        Self {
            graph: self.graph.subgraph(mask).copy(),
            segments: self.segments.clone(),
        }
    }

    /// The `segment` edge's data between `a` and `b`, if that edge exists.
    pub(crate) fn segment(&self, a: Point, b: Point) -> Option<&SegmentData> {
        let (u, v) = (self.graph.find(a)?, self.graph.find(b)?);
        if !self.graph.has_key(u, v, Key::Segment) {
            return None;
        }
        self.segments.get(&pair_key(a, b))
    }

    fn add_segment(&mut self, line: &[Point]) {
        let (Some(&a), Some(&b)) = (line.first(), line.last()) else {
            return;
        };
        let (u, v) = (self.graph.add_node(a), self.graph.add_node(b));
        self.graph.add_edge(u, v, Key::Segment, EdgeData::default());
        self.segments.insert(
            pair_key(a, b),
            SegmentData {
                geometry: line.to_vec(),
                underpath: Vec::new(),
            },
        );
    }
}

/// Each node of `nodes` tagged with its outline and its projection on it.
pub(crate) fn tag_nodes(graph: &mut MultiGraph, shape: &Shape, nodes: &[Point]) {
    for &p in nodes {
        let outline = shape.which_outline(p);
        graph.add_tagged(p, outline, shape.project(p, outline));
    }
}

/// The nodes joined around each outline in order of their projection, every other piece twice
/// when `duplicate_every_other` (upstream `add_edges_between_outline_nodes`).
pub(crate) fn add_edges_between_outline_nodes(graph: &mut MultiGraph, duplicate_every_other: bool) {
    let mut nodes: Vec<NodeId> = (0..graph.len()).collect();
    nodes.sort_by(|&a, &b| {
        let (na, nb) = (graph.node(a), graph.node(b));
        na.outline.cmp(&nb.outline).then(
            na.projection
                .partial_cmp(&nb.projection)
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });
    let mut start = 0;
    while start < nodes.len() {
        let outline = graph.node(nodes[start]).outline;
        let end = start
            + nodes[start..]
                .iter()
                .take_while(|&&n| graph.node(n).outline == outline)
                .count();
        let group = &nodes[start..end];
        for (i, &a) in group.iter().enumerate() {
            let b = group[(i + 1) % group.len()];
            let data = EdgeData {
                outline,
                weight: None,
            };
            graph.add_edge(a, b, Key::Outline, data);
            if duplicate_every_other && i % 2 == 0 {
                graph.add_edge(a, b, Key::Extra, data);
            }
        }
        start = end;
    }
}

/// The fill stitch graph of the rows `segments` (needle lines whose ends lie on the outlines),
/// with `start` and `end` put on the outlines as nodes (upstream `build_fill_stitch_graph`).
pub(crate) fn build_fill_stitch_graph(
    shape: &Shape,
    segments: &[Vec<Point>],
    start: Option<Point>,
    end: Option<Point>,
) -> FillGraph {
    let mut fill = FillGraph::default();
    for segment in segments {
        fill.add_segment(segment);
    }
    let nodes: Vec<Point> = fill.graph.nodes().iter().map(|n| n.point).collect();
    tag_nodes(&mut fill.graph, shape, &nodes);
    add_edges_between_outline_nodes(&mut fill.graph, true);
    for point in [start, end].into_iter().flatten() {
        insert_node(&mut fill, shape, point);
    }
    fill
}

/// The distance from `p` to the segment `a`-`b`.
fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    Line::new(&[a, b]).nearest(p).1.distance(p)
}

/// `point` projected onto its outline and added as a node there, splitting the outline edge
/// nearest it, or joined to the nearest outline edge when its outline has none (upstream
/// `insert_node`).
fn insert_node(fill: &mut FillGraph, shape: &Shape, point: Point) {
    let outline = shape.which_outline(point);
    let projection = shape.project(point, outline);
    let node_point = shape.outlines[outline].interpolate(projection);
    let g = &fill.graph;
    let edge_distance =
        |u: NodeId, v: NodeId| segment_distance(node_point, g.node(u).point, g.node(v).point);
    let nearest = |edges: Vec<(NodeId, NodeId, EdgeData)>| {
        let mut best: Option<(f64, (NodeId, NodeId, EdgeData))> = None;
        for e in edges {
            let d = edge_distance(e.0, e.1);
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, e));
            }
        }
        best.map(|(_, e)| e)
    };
    let outline_edges = |only: Option<usize>| -> Vec<(NodeId, NodeId, EdgeData)> {
        g.edges()
            .into_iter()
            .filter(|(_, _, k, d)| *k == Key::Outline && only.is_none_or(|o| d.outline == Some(o)))
            .map(|(u, v, _, d)| (u, v, d))
            .collect()
    };
    if let Some((u, v, data)) = nearest(outline_edges(Some(outline))) {
        let (pu, pv) = (fill.graph.node(u).point, fill.graph.node(v).point);
        fill.graph.remove_edge(u, v, Key::Outline);
        let node = fill.graph.add_node(node_point);
        let (u, v) = (
            fill.graph.find(pu).unwrap_or(u),
            fill.graph.find(pv).unwrap_or(v),
        );
        fill.graph.add_edge(u, node, Key::Outline, data);
        fill.graph.add_edge(node, v, Key::Outline, data);
    } else if let Some((u, v, _)) = nearest(outline_edges(None)) {
        // The outline meets no row: join the node to the nearest outline edge by two rows.
        let (pu, pv) = (fill.graph.node(u).point, fill.graph.node(v).point);
        let mut line = vec![pu, node_point];
        let length = pu.distance(node_point);
        if length > 10.0 * PX_MM {
            line = segmentize(pu, node_point, 10.0 * PX_MM);
        }
        let reversed: Vec<Point> = line.iter().rev().copied().collect();
        let node = fill.graph.add_node(node_point);
        fill.graph
            .add_edge(u, node, Key::Segment, EdgeData::default());
        fill.segments.insert(
            pair_key(pu, node_point),
            SegmentData {
                geometry: line,
                underpath: Vec::new(),
            },
        );
        fill.graph
            .add_edge(node, v, Key::Segment, EdgeData::default());
        fill.segments.insert(
            pair_key(node_point, pv),
            SegmentData {
                geometry: reversed,
                underpath: Vec::new(),
            },
        );
    } else {
        fill.graph.add_node(node_point);
    }
    tag_nodes(&mut fill.graph, shape, &[node_point]);
}

/// The line `a`-`b` with points inserted so no piece is longer than `max` (shapely
/// `segmentize`).
fn segmentize(a: Point, b: Point, max: f64) -> Vec<Point> {
    let length = a.distance(b);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a short line
    let pieces = (length / max).ceil().max(1.0) as usize;
    #[allow(clippy::cast_precision_loss)] // a few pieces
    let out = (0..=pieces)
        .map(|k| a.lerp(b, k as f64 / pieces as f64))
        .collect();
    out
}

/// The graph made Eulerian, each added edge a numbered copy of the row, outline, extra or initial
/// edge it doubles (upstream `graph_make_valid`).
pub(crate) fn graph_make_valid(graph: &mut MultiGraph) {
    if graph.is_eulerian() {
        return;
    }
    for (u, v, key) in eulerize(graph) {
        let keys = graph.keys(u, v);
        let pick = |want: Key| keys.iter().find(|(k, _)| *k == want).map(|(_, d)| *d);
        let copy = if let Some(d) = pick(Key::Segment) {
            Some((Key::SegmentCopy(key), d))
        } else if let Some(d) = pick(Key::Outline) {
            Some((Key::OutlineCopy(key), d))
        } else if let Some(d) = pick(Key::Extra) {
            Some((Key::ExtraCopy(key), d))
        } else {
            pick(Key::Initial).map(|d| (Key::InitialCopy(key), d))
        };
        if let Some((k, d)) = copy {
            graph.add_edge(u, v, k, d);
        }
    }
}
