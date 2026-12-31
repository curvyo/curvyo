// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/meander_fill.py` (`meander_fill`, `ensure_connected`,
// `find_starting_and_ending_nodes`, `find_initial_path`, `generate_meander_path`, `replace_edge`,
// `replace_edge_pair`, `post_process`, `path_to_points`) and `lib/utils/list.py` (`poprandom`)
// (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors (see git history); changed
// for Curvyo (see `NOTICE.md`).

//! The meander fill (`specs/0160-embroidery` criterion 83): a tile pattern laid over each area as
//! a graph, walked from one side to the other and grown by random detours into one path, sewn as
//! one running stitch.

use kurbo::Point;

use crate::graph::Graph;
use crate::line::Line;
use crate::polygon::polygons;
use crate::prng::UniformFloats;
use crate::tiles::Tile;
use crate::{Angle, Mm, RUNNING_TOLERANCE, running_stitch};

/// Pixels per mm: upstream walks the pattern in document pixels.
const PX_PER_MM: f64 = 96.0 / 25.4;

/// The numbers of a meander fill (criterion 83).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meander {
    /// The tile's scale, 1 for 100 %.
    pub scale: f64,
    /// The pattern's angle.
    pub angle: Angle,
    /// The running stitch along the path.
    pub stitch_length: Mm,
    /// The seed of the walk's random choices.
    pub seed: u32,
}

/// Takes an item at a random index of `items`, the last one moved into its place (upstream
/// `poprandom`).
fn pop_random<T: Copy>(items: &mut Vec<T>, rng: &mut UniformFloats) -> Option<T> {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let index = (rng.next()? * (items.len().saturating_sub(1)) as f64).round_ties_even() as usize;
    let item = *items.get(index)?;
    let last = items.pop()?;
    if index < items.len() {
        items[index] = last;
    }
    Some(item)
}

/// Joins the graph's components by their nearest node pairs, the shortest joins first, until it
/// is one (upstream `ensure_connected` with `k_edge_augmentation(graph, 1)`: a minimum spanning
/// set of the candidate joins).
fn ensure_connected(graph: &mut Graph) {
    let components = graph.components();
    if components.len() < 2 {
        return;
    }
    let mut joins = Vec::new();
    for i in 0..components.len() {
        for j in i + 1..components.len() {
            let mut best = (f64::MAX, 0, 0);
            for &a in &components[i] {
                for &b in &components[j] {
                    let (pa, pb) = (graph.point(a), graph.point(b));
                    #[allow(clippy::cast_precision_loss)] // pixel coordinates
                    let d = libm::hypot((pa.0 - pb.0) as f64, (pa.1 - pb.1) as f64);
                    if d < best.0 {
                        best = (d, a, b);
                    }
                }
            }
            joins.push((best.0, i, j, best.1, best.2));
        }
    }
    joins.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut set: Vec<usize> = (0..components.len()).collect();
    let find = |set: &mut Vec<usize>, mut k: usize| {
        while set[k] != k {
            set[k] = set[set[k]];
            k = set[k];
        }
        k
    };
    for (_, i, j, a, b) in joins {
        let (ri, rj) = (find(&mut set, i), find(&mut set, j));
        if ri != rj {
            set[ri] = rj;
            graph.add_edge(graph.point(a), graph.point(b));
        }
    }
}

/// The live node nearest to `p` (pixels), the first of equals, not `except`.
fn nearest_node(graph: &Graph, p: Point, except: Option<usize>) -> Option<usize> {
    #[allow(clippy::cast_precision_loss)] // pixel coordinates
    let distance = |i: usize| {
        let n = graph.point(i);
        Point::new(n.0 as f64, n.1 as f64).distance(p)
    };
    graph
        .live()
        .into_iter()
        .filter(|&i| Some(i) != except)
        .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
}

/// The path's edge `edge` replaced by a detour of at most 7 edges through nodes not yet on the
/// path (upstream `replace_edge`); the detour's edges, none when there is none.
fn replace_edge(
    path: &mut Vec<(usize, usize)>,
    edge: (usize, usize),
    graph: &mut Graph,
    free: &mut [bool],
) -> Vec<(usize, usize)> {
    let allowed = |n: usize| free[n] || n == edge.0 || n == edge.1;
    let Some(nodes) = graph.first_simple_path(edge.0, edge.1, 7, 1, &allowed) else {
        return Vec::new();
    };
    splice(path, &[edge], &nodes, graph, free)
}

/// The path's edges `first`, `second` replaced by a detour of more than 2 and at most 10 edges
/// (upstream `replace_edge_pair`).
fn replace_edge_pair(
    path: &mut Vec<(usize, usize)>,
    (first, second): ((usize, usize), (usize, usize)),
    graph: &mut Graph,
    free: &mut [bool],
) -> Vec<(usize, usize)> {
    let allowed = |n: usize| free[n] || n == first.0 || n == second.1;
    let Some(nodes) = graph.first_simple_path(first.0, second.1, 10, 2, &allowed) else {
        return Vec::new();
    };
    splice(path, &[first, second], &nodes, graph, free)
}

/// `old` (consecutive edges of `path`) replaced by the edges through `nodes`, which leave the
/// graph and the free nodes.
fn splice(
    path: &mut Vec<(usize, usize)>,
    old: &[(usize, usize)],
    nodes: &[usize],
    graph: &mut Graph,
    free: &mut [bool],
) -> Vec<(usize, usize)> {
    let Some(at) = path.iter().position(|e| *e == old[0]) else {
        return Vec::new();
    };
    let new: Vec<(usize, usize)> = nodes.windows(2).map(|w| (w[0], w[1])).collect();
    path.splice(at..at + old.len(), new.iter().copied());
    for &(a, b) in &new {
        graph.remove_edge(a, b);
        free[a] = false;
    }
    new
}

/// The meander path through `graph` from `start` to `end` (upstream `generate_meander_path`).
fn meander_path(
    graph: &mut Graph,
    start: usize,
    end: usize,
    rng: &mut UniformFloats,
) -> Vec<usize> {
    let Some(initial) = graph.shortest_path(start, end) else {
        return Vec::new();
    };
    let mut path: Vec<(usize, usize)> = initial.windows(2).map(|w| (w[0], w[1])).collect();
    for &(a, b) in &path {
        graph.remove_edge(a, b);
    }
    let mut free = vec![false; graph.live().last().map_or(0, |&i| i + 1)];
    for i in graph.live() {
        free[i] = true;
    }
    for &n in &initial {
        free[n] = false;
    }
    let mut consider = path.clone();
    while !consider.is_empty() {
        while let Some(edge) = pop_random(&mut consider, rng) {
            let new = replace_edge(&mut path, edge, graph, &mut free);
            consider.extend(new);
        }
        let mut pairs: Vec<((usize, usize), (usize, usize))> =
            path.windows(2).map(|w| (w[0], w[1])).collect();
        while let Some(pair) = pop_random(&mut pairs, rng) {
            let new = replace_edge_pair(&mut path, pair, graph, &mut free);
            if !new.is_empty() {
                consider.extend(new);
                break;
            }
        }
    }
    let mut nodes: Vec<usize> = path.iter().map(|&(a, _)| a).collect();
    nodes.extend(path.last().map(|&(_, b)| b));
    nodes
}

/// The meander fill of the even-odd area of `rings` (mm) in `tile`: one run of needle points per
/// polygon of the area, nothing where the pattern does not fit (upstream reports an error).
#[must_use]
pub fn meander_fill(rings: &[Vec<Point>], tile: &Tile, m: &Meander) -> Vec<Vec<Point>> {
    let px = |p: &Point| Point::new(p.x * PX_PER_MM, p.y * PX_PER_MM);
    polygons(rings)
        .iter()
        .enumerate()
        .filter_map(|(index, polygon)| {
            let mut area: Vec<Vec<Point>> = vec![polygon.exterior.iter().map(px).collect()];
            area.extend(polygon.holes.iter().map(|h| h.iter().map(px).collect()));
            let mut graph = tile.to_graph(&area, m.scale.max(0.01), m.angle.radians());
            if graph.is_empty() {
                return None;
            }
            ensure_connected(&mut graph);
            // Upstream starts at the outline's first point and ends across from it.
            let mut outline = area[0].clone();
            outline.push(area[0][0]);
            let outline = Line::new(&outline);
            let from = outline.first()?;
            let across = (outline.project(from) / outline.length() + 0.5) % 1.0;
            let to = outline.interpolate_normalized(across);
            let start = nearest_node(&graph, from, None)?;
            let mut end = nearest_node(&graph, to, None)?;
            if end == start {
                end = nearest_node(&graph, to, Some(start))?;
            }
            let mut rng = UniformFloats::new(m.seed, "meander-fill", index as u64);
            let nodes = meander_path(&mut graph, start, end, &mut rng);
            #[allow(clippy::cast_precision_loss)] // pixel coordinates
            let points: Vec<Point> = nodes
                .iter()
                .map(|&i| {
                    let n = graph.point(i);
                    Point::new(n.0 as f64 / PX_PER_MM, n.1 as f64 / PX_PER_MM)
                })
                .collect();
            Some(running_stitch(&points, m.stitch_length, RUNNING_TOLERANCE))
        })
        .filter(|run| run.len() >= 2)
        .collect()
}

#[cfg(test)]
#[path = "meander_fill_tests.rs"]
mod tests;
