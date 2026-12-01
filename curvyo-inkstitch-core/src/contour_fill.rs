// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/stitches/contour_fill.py` (`offset_polygon`,
// `_offset_polygon_and_holes`, `_convert_polygon_to_nodes`, `_orient_tree`,
// `_get_nearest_points_closer_than_thresh`, `_create_nearest_points_list`,
// `_find_path_inner_to_outer`, `inner_to_outer`, `_get_spiral_rings`, `_spiral_fill`,
// `_make_spiral`, `_make_fermat_spiral`, `_interpolate_linear_rings`, `_reorder_linear_ring`) and
// `lib/utils/geometry.py` (`roll_linear_ring`) (https://github.com/inkstitch/inkstitch); Copyright
// (c) 2010 Authors (see git history); changed for Curvyo (see `NOTICE.md`).

//! The contour fill (`specs/0160-embroidery` criteria 70, 71): an area's outline and its inward
//! offsets as a tree of rings, sewn from the innermost ring outward or as a single or double
//! spiral.

use kurbo::Point;

use crate::line::Line;
use crate::offset::{Join, inset};
use crate::polygon::{Polygon, double_area, polygons, ring_centroid, ring_contains};
use crate::{Mm, RUNNING_TOLERANCE, running_stitch};

/// One Inkscape pixel in mm: upstream's bare thresholds are in pixels.
const PX: f64 = 25.4 / 96.0;

/// How the rings are sewn (upstream `contour_strategy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContourStrategy {
    /// One connected run from the innermost ring outward (the default).
    #[default]
    InnerToOuter,
    /// One spiral from the outline to the centre.
    SingleSpiral,
    /// A spiral in and back out.
    DoubleSpiral,
}

/// The numbers of a contour fill (criterion 70).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContourFill {
    /// The distance between rings.
    pub row_spacing: Mm,
    /// The running stitch along each ring.
    pub stitch_length: Mm,
    /// How the rings are sewn.
    pub strategy: ContourStrategy,
    /// How the offsets close corners.
    pub join: Join,
    /// The rings run clockwise on the page.
    pub clockwise: bool,
}

/// A ring of the tree and the rings it holds.
struct Node {
    ring: Line,
    children: Vec<usize>,
}

/// `ring` closed: its first point again at the end.
fn closed(ring: &[Point]) -> Line {
    let mut points = ring.to_vec();
    if let Some(&first) = ring.first() {
        points.push(first);
    }
    Line::new(&points)
}

/// An offset ring simplified within 0.01 px (upstream `_offset_linear_ring`'s `simplify`), open.
fn simplified(ring: &[Point]) -> Vec<Point> {
    let mut points = ring.to_vec();
    if let Some(&first) = ring.first() {
        points.push(first);
    }
    let mut out = simplify(&points, 0.01 * PX);
    out.pop();
    out
}

/// The open ring of a closed line.
fn open(line: &Line) -> Vec<Point> {
    let points = line.points();
    points[..points.len().saturating_sub(1)].to_vec()
}

/// The tree of isocontours of `polygon` (upstream `offset_polygon`): node 0 is the outline; each
/// ring holds the rings `offset` further in, and a hole the grown holes it became; a hole that
/// merged with the outline hangs off the ring it merged in.
fn offset_polygon(polygon: &Polygon, offset: f64, join: Join, clockwise: bool) -> Vec<Node> {
    let mut nodes = vec![Node {
        ring: closed(&polygon.exterior),
        children: Vec::new(),
    }];
    let push = |nodes: &mut Vec<Node>, ring: &[Point]| {
        nodes.push(Node {
            ring: closed(ring),
            children: Vec::new(),
        });
        nodes.len() - 1
    };
    let root_holes: Vec<usize> = polygon.holes.iter().map(|h| push(&mut nodes, h)).collect();
    let mut active = vec![(0_usize, root_holes)];
    let mut parent_of: Vec<Option<usize>> = Vec::new();
    while let Some((current, holes)) = active.pop() {
        let shape = Polygon {
            exterior: open(&nodes[current].ring),
            holes: holes.iter().map(|&h| open(&nodes[h].ring)).collect(),
        };
        for mut piece in inset(&shape, offset, join) {
            piece.exterior = simplified(&piece.exterior);
            for hole in &mut piece.holes {
                *hole = simplified(hole);
            }
            if piece.area() < 0.1 * PX * PX || piece.exterior.len() < 3 {
                continue;
            }
            let node = push(&mut nodes, &piece.exterior);
            nodes[current].children.push(node);
            let mut new_holes = Vec::new();
            for hole in &piece.holes {
                let hole_node = push(&mut nodes, hole);
                for &previous in &holes {
                    let first = nodes[previous].ring.first().unwrap_or(Point::ORIGIN);
                    if parent_of.get(previous).copied().flatten().is_none()
                        && ring_contains(hole, first)
                    {
                        set(&mut parent_of, previous, hole_node);
                        nodes[hole_node].children.push(previous);
                    }
                }
                new_holes.push(hole_node);
            }
            active.push((node, new_holes));
        }
        for &previous in &holes {
            if parent_of.get(previous).copied().flatten().is_none() {
                set(&mut parent_of, previous, current);
                nodes[current].children.push(previous);
            }
        }
    }
    // `_orient_tree`: positive area on the page (Y down) runs clockwise.
    for node in &mut nodes {
        if (double_area(node.ring.points()) > 0.0) != clockwise {
            node.ring = node.ring.reversed();
        }
    }
    nodes
}

/// `parent_of[at] = Some(value)`, growing the list.
fn set(parent_of: &mut Vec<Option<usize>>, at: usize, value: usize) {
    if parent_of.len() <= at {
        parent_of.resize(at + 1, None);
    }
    parent_of[at] = Some(value);
}

/// `ring` starting at its point `distance` along it (upstream `roll_linear_ring`).
fn roll(ring: &Line, distance: f64) -> Line {
    match ring.cut(distance) {
        (Some(before), Some(after)) => {
            let mut points = after.points().to_vec();
            points.extend_from_slice(&before.points()[1..]);
            Line::new(&points)
        }
        _ => ring.clone(),
    }
}

/// The distance from `p` to the segment `a`, `b`.
fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let ab = b - a;
    let len2 = ab.hypot2();
    if len2 <= 0.0 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// The first point along `travel` within `threshold` of `next`, and the point of `next` nearest
/// to it (upstream `_get_nearest_points_closer_than_thresh`, by segments instead of a buffer).
fn nearest_points_closer_than(
    travel: &Line,
    next: &Line,
    threshold: f64,
) -> Option<(Point, Point)> {
    let near = |p: Point| {
        next.points()
            .windows(2)
            .any(|w| segment_distance(p, w[0], w[1]) <= threshold)
    };
    for w in travel.points().windows(2) {
        let (a, b) = (w[0], w[1]);
        let at = |t: f64| a.lerp(b, t);
        if near(a) {
            return Some((a, next.nearest(a).1));
        }
        // The distance to `next` along the segment: find where it is smallest, then the first
        // point within the threshold before it.
        let dist = |t: f64| next.nearest(at(t)).1.distance(at(t));
        let samples = 16;
        let Some(hit) = (1..=samples)
            .map(|i| f64::from(i) / f64::from(samples))
            .find(|&t| dist(t) <= threshold)
        else {
            continue;
        };
        let (mut lo, mut hi) = (hit - 1.0 / f64::from(samples), hit);
        for _ in 0..40 {
            let mid = f64::midpoint(lo, hi);
            if dist(mid) <= threshold {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let p = at(hi);
        return Some((p, next.nearest(p).1));
    }
    None
}

/// Where to enter each of `children` from `travel`: the distance along it, the entry point on the
/// child and the child (upstream `_create_nearest_points_list`), sorted along `travel`.
fn entries(
    travel: &Line,
    nodes: &[Node],
    children: &[usize],
    offset: f64,
) -> Vec<(f64, Point, usize)> {
    let mut out: Vec<(f64, Point, usize)> = children
        .iter()
        .filter_map(|&child| {
            let ring = &nodes[child].ring;
            let (parent_point, child_point) =
                nearest_points_closer_than(travel, ring, 1.5 * offset)
                    .or_else(|| nearest_points_closer_than(travel, ring, 2.05 * offset))?;
            Some((travel.project(parent_point), child_point, child))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The path along ring `node` and its children from `start`, ending near it (upstream
/// `_find_path_inner_to_outer`, without avoiding self-crossings, upstream's default).
fn find_path_inner_to_outer(nodes: &[Node], node: usize, offset: f64, start: Point) -> Vec<Point> {
    let ring = &nodes[node].ring;
    let ring = roll(ring, ring.project(start));
    let connections = entries(&ring, nodes, &nodes[node].children, offset);
    let mut out: Vec<Point> = Vec::new();
    let mut current = Some(ring.clone());
    if connections.is_empty() {
        // The centre of a spiral: the innermost ring reversed looks nicer (upstream).
        current = Some(ring.reversed());
    } else {
        out.extend(ring.first());
        let mut so_far = 0.0;
        for (proj, child_point, child) in connections {
            let after = match current.take() {
                Some(line) => {
                    let (before, after) = line.cut(proj - so_far);
                    if let Some(before) = before {
                        out.extend_from_slice(before.points());
                    }
                    after
                }
                None => None,
            };
            so_far = proj;
            out.extend(find_path_inner_to_outer(nodes, child, offset, child_point));
            // Skip ahead a little on this ring: a spiral out from the innermost child.
            current = after.and_then(|after| {
                so_far += offset;
                after.cut(offset).1
            });
        }
    }
    if let Some(mut line) = current {
        // Skip a little at the end so it does not end where it started.
        if line.length() > offset
            && let (Some(kept), _) = line.cut(line.length() - offset)
        {
            line = kept;
        }
        out.extend_from_slice(line.points());
    }
    out
}

/// The rings from the outline inward, one child at each step, the one nearest the centre where
/// there are several (upstream `_get_spiral_rings`).
fn spiral_rings(nodes: &[Node]) -> Vec<&Line> {
    let mut rings = Vec::new();
    let mut node = 0;
    loop {
        rings.push(&nodes[node].ring);
        let children = &nodes[node].children;
        match children.as_slice() {
            [] => break,
            [only] => node = *only,
            _ => {
                let centre = ring_centroid(nodes[node].ring.points());
                let distance = |c: &usize| centre.distance(ring_centroid(nodes[*c].ring.points()));
                node = *children
                    .iter()
                    .min_by(|a, b| distance(a).total_cmp(&distance(b)))
                    .unwrap_or(&children[0]);
            }
        }
    }
    rings
}

/// `count` points evenly spaced along `line`, both ends included (trimesh `resample_path`), in
/// one pass along it.
#[allow(clippy::cast_precision_loss)] // counts of points, far below 2^52
fn resample(line: &Line, count: usize) -> Vec<Point> {
    let last = (count - 1) as f64;
    let length = line.length();
    let mut walk = line.walker();
    (0..count)
        .map(|i| walk.at(length * i as f64 / last))
        .collect()
}

/// `points` rolled to start at the one nearest `start` (upstream `_reorder_linear_ring`).
fn reorder(mut points: Vec<Point>, start: Point) -> Vec<Point> {
    let at = points
        .iter()
        .enumerate()
        .min_by(|a, b| {
            a.1.distance_squared(start)
                .total_cmp(&b.1.distance_squared(start))
        })
        .map_or(0, |(i, _)| i);
    points.rotate_left(at);
    points
}

/// The Douglas-Peucker simplification of `points` within `tolerance` (shapely `simplify` with
/// `preserve_topology=False`).
pub(crate) fn simplify(points: &[Point], tolerance: f64) -> Vec<Point> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    // Squared distances in the search: the same farthest point without a square root each.
    let limit = tolerance * tolerance;
    let mut stack = vec![(0, points.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (mut far, mut at) = (0.0, a);
        let (from, ab) = (points[a], points[b] - points[a]);
        let len2 = ab.hypot2();
        for (i, &p) in points.iter().enumerate().take(b).skip(a + 1) {
            let d = if len2 <= 0.0 {
                (p - from).hypot2()
            } else {
                let t = ((p - from).dot(ab) / len2).clamp(0.0, 1.0);
                (p - (from + ab * t)).hypot2()
            };
            if d > far {
                far = d;
                at = i;
            }
        }
        if far > limit {
            keep[at] = true;
            stack.push((a, at));
            stack.push((at, b));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(&p, k)| k.then_some(p))
        .collect()
}

/// A path from `start`'s nearest point on `ring1` round to `ring2`, moving from one to the other
/// as it goes (upstream `_interpolate_linear_rings`).
#[allow(clippy::cast_precision_loss)] // counts of points, far below 2^52
fn interpolate_linear_rings(
    ring1: &Line,
    ring2: &Line,
    stitch_length: f64,
    start: Point,
) -> Vec<Point> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // upstream's `int`
    let count = (20.0 * ring1.length() / stitch_length) as usize;
    if count <= 1 {
        return Vec::new();
    }
    let a = reorder(resample(ring1, count), start);
    let b = reorder(resample(ring2, count), start);
    let last = (count - 1) as f64;
    let points: Vec<Point> = a
        .iter()
        .zip(&b)
        .enumerate()
        .map(|(i, (p, q))| p.lerp(*q, i as f64 / last))
        .collect();
    simplify(&points, 0.1 * PX)
}

/// One spiral through `rings` in turn (upstream `_make_spiral`).
pub(crate) fn make_spiral(rings: &[&Line], stitch_length: f64, start: Point) -> Vec<Point> {
    let mut path = Vec::new();
    let mut part: Vec<Point> = Vec::new();
    for pair in rings.windows(2) {
        part = interpolate_linear_rings(pair[0], pair[1], stitch_length, start);
        path.extend_from_slice(&part[..part.len().saturating_sub(1)]);
    }
    path.extend(part.last());
    path
}

/// A spiral in through every other ring and back out through the rest (upstream
/// `_make_fermat_spiral`).
pub(crate) fn make_fermat_spiral(rings: &[&Line], stitch_length: f64, start: Point) -> Vec<Point> {
    let even: Vec<&Line> = rings.iter().step_by(2).copied().collect();
    let odd: Vec<&Line> = rings.iter().skip(1).step_by(2).copied().collect();
    let mut path = make_spiral(&even, stitch_length, start);
    let mut back = make_spiral(&odd, stitch_length, start);
    back.reverse();
    path.extend(back);
    path
}

/// The contour fill of the even-odd area of `rings` (closed polygons in mm, Y down): one run of
/// needle points per polygon of the area, each started from the page origin as upstream starts
/// without a starting point.
#[must_use]
pub fn contour_fill(rings: &[Vec<Point>], c: &ContourFill) -> Vec<Vec<Point>> {
    let offset = c.row_spacing.get().max(0.1);
    let stitch_length = c.stitch_length.get().max(0.1);
    let start = Point::ORIGIN;
    polygons(rings)
        .iter()
        .map(|polygon| {
            let tree = offset_polygon(polygon, offset, c.join, c.clockwise);
            let path = match c.strategy {
                ContourStrategy::InnerToOuter => find_path_inner_to_outer(&tree, 0, offset, start),
                ContourStrategy::SingleSpiral => {
                    make_spiral(&spiral_rings(&tree), stitch_length, start)
                }
                ContourStrategy::DoubleSpiral => {
                    make_fermat_spiral(&spiral_rings(&tree), stitch_length, start)
                }
            };
            running_stitch(&path, c.stitch_length, RUNNING_TOLERANCE)
        })
        .filter(|run| run.len() >= 2)
        .collect()
}

#[cfg(test)]
#[path = "contour_fill_tests.rs"]
mod tests;
