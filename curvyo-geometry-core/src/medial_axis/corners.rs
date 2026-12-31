//! The ends of the axis a V-bit carves along (`specs/0161-cnc-output` criterion 52, `adrs.md`
//! CN18): every run to a corner of the outline is kept up to the first sample whose disc reaches
//! within the tolerance of the corner, so a spur whose junction's disc already reaches it goes.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use super::Region;
use super::graph::{Graph, NodeKind};
use crate::boolean_grid::{Path64, Point64};

/// How far from a corner the split points lie, in grid units: 0.05 mm, the shortest piece the
/// mesh densifies to.
const SPLIT_UNITS: i64 = 50;

/// A corner turns by at least this sine's angle (20 degrees) to get its own end triangle.
const CORNER_TURN_SIN: f64 = 0.342;

/// `region` with two points [`SPLIT_UNITS`] from each convex corner on its two edges, so the
/// triangulation has an end triangle there and the axis a run into it: a fan of triangles at a
/// corner has none (the corners the raw axis would miss, CN18).
pub(super) fn split_corners(region: &Region) -> Region {
    Region {
        outer: split_ring(&region.outer),
        holes: region.holes.iter().map(split_ring).collect(),
    }
}

/// The point `SPLIT_UNITS` from `from` towards `to`, `None` on an edge shorter than three times
/// that.
fn split_point(from: Point64, to: Point64) -> Option<Point64> {
    #[allow(clippy::cast_precision_loss)] // grid units are below 10^10, exact in an f64
    let (dx, dy, piece) = (
        (to.x - from.x) as f64,
        (to.y - from.y) as f64,
        SPLIT_UNITS as f64,
    );
    let length = libm::hypot(dx, dy);
    if length < 3.0 * piece {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    // invariant: the split point lies on the edge, inside the grid's range
    let step = |d: f64| (d * piece / length).round() as i64;
    Some(Point64::new(from.x + step(dx), from.y + step(dy)))
}

/// Whether the ring turns left at `corner` by at least [`CORNER_TURN_SIN`]'s angle.
fn convex(before: Point64, corner: Point64, after: Point64) -> bool {
    #[allow(clippy::cast_precision_loss)] // grid units are below 10^10, exact in an f64
    let (ax, ay, bx, by) = (
        (corner.x - before.x) as f64,
        (corner.y - before.y) as f64,
        (after.x - corner.x) as f64,
        (after.y - corner.y) as f64,
    );
    ax * by - ay * bx > CORNER_TURN_SIN * libm::hypot(ax, ay) * libm::hypot(bx, by)
}

fn split_ring(ring: &Path64) -> Path64 {
    let n = ring.len();
    if n < 3 {
        return ring.clone();
    }
    let mut out = Vec::with_capacity(n * 3);
    for i in 0..n {
        let (before, corner, after) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        let splits = if convex(before, corner, after) {
            split_point(corner, before).zip(split_point(corner, after))
        } else {
            None
        };
        if let Some((back, _)) = splits {
            out.push(back);
        }
        out.push(corner);
        if let Some((_, on)) = splits {
            out.push(on);
        }
    }
    out
}

/// The nodes of the run from `leaf` through nodes of degree two, and the node it ends on (a
/// junction or the other end), if any.
fn run(graph: &Graph, leaf: usize) -> (Vec<usize>, Option<usize>) {
    let mut nodes = vec![leaf];
    let (mut previous, mut current) = (usize::MAX, leaf);
    // A run through degree-two nodes cannot come back on itself; the bound keeps a malformed
    // graph from spinning.
    for _ in 0..graph.samples.len() {
        let Some(next) = graph.neighbours(current).find(|&n| n != previous) else {
            return (nodes, None);
        };
        if graph.degree(next) != 2 {
            return (nodes, Some(next));
        }
        nodes.push(next);
        (previous, current) = (current, next);
    }
    (nodes, None)
}

/// Trims every run to an outline corner (a `Tip` leaf) of `graph` to the first sample, seen
/// from the run's far end, whose disc reaches within `tolerance` mm of the corner; a run whose
/// junction's disc reaches it goes whole while the junction keeps three edges.
pub(super) fn keep_corners(graph: &mut Graph, tolerance: f64) {
    let mut done = vec![false; graph.samples.len()];
    loop {
        let mut changed = false;
        for (leaf, finished) in done.iter_mut().enumerate() {
            if *finished
                || !graph.alive[leaf]
                || graph.kinds[leaf] != NodeKind::Tip
                || graph.degree(leaf) != 1
            {
                continue;
            }
            let tip = graph.samples[leaf].point;
            let reaches = |node: usize| {
                let s = graph.samples[node];
                (s.point - tip).hypot() - s.radius <= tolerance
            };
            let (nodes, end) = run(graph, leaf);
            if let Some(end) = end
                && graph.degree(end) >= 3
                && reaches(end)
            {
                for node in nodes {
                    graph.alive[node] = false;
                }
                changed = true;
                continue;
            }
            // The first sample from the far end that reaches the corner; the tip itself does.
            let keep_from = nodes.iter().rposition(|&n| reaches(n)).unwrap_or(0);
            if keep_from > 0 {
                for &node in &nodes[..keep_from] {
                    graph.alive[node] = false;
                }
                changed = true;
            } else {
                *finished = true;
            }
        }
        if !changed {
            return;
        }
    }
}
