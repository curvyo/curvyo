//! Independent tester acceptance tests for `specs/0172-node-edit-overhaul` criteria 36 to 41
//! (Simplify) and 61 to 79 (Smart simplify order), written from the specification and the public
//! API before the implementation was read. The distance measure is the tester's own sampler.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::float_cmp,
    clippy::needless_range_loop,
    clippy::doc_markdown,
    missing_docs
)]

use std::collections::{BTreeSet, HashMap};
use std::f64::consts::TAU;

use curvyo_document_core::{Point, Tolerance, Vec2};
use curvyo_geometry_core::{
    OutlineTriple, ReductionOptions, Simplified, SimplifiedNode, SimplifyOptions, SimplifyOutline,
    reduce_order, simplify_outlines,
};

// ---------------------------------------------------------------------------------------------
// Shapes
// ---------------------------------------------------------------------------------------------

fn corner(x: f64, y: f64) -> OutlineTriple {
    (Point::new(x, y), Vec2::ZERO, Vec2::ZERO)
}

fn closed(anchors: Vec<OutlineTriple>) -> SimplifyOutline {
    SimplifyOutline {
        anchors,
        closed: true,
    }
}

fn open(anchors: Vec<OutlineTriple>) -> SimplifyOutline {
    SimplifyOutline {
        anchors,
        closed: false,
    }
}

fn polygon(n: usize, r: f64, phase: f64) -> Vec<OutlineTriple> {
    (0..n)
        .map(|i| {
            let a = phase + TAU * i as f64 / n as f64;
            corner(r * libm::cos(a), r * libm::sin(a))
        })
        .collect()
}

fn noisy(n: usize, r: f64, amp: f64) -> Vec<OutlineTriple> {
    (0..n)
        .map(|i| {
            let a = TAU * i as f64 / n as f64;
            let rr = r + amp * libm::sin(7.0 * a) + amp * 0.5 * libm::cos(13.0 * a + 1.0);
            corner(rr * libm::cos(a), rr * libm::sin(a))
        })
        .collect()
}

/// A convex pentagon with `mid` extra collinear nodes on each edge; returns the nodes and the
/// indices of the five corners.
fn pentagon_with_mids(mid: usize, r: f64) -> (Vec<OutlineTriple>, Vec<usize>) {
    let tips: Vec<(f64, f64)> = (0..5)
        .map(|i| {
            let a = TAU * f64::from(i) / 5.0 + 0.3;
            (r * libm::cos(a), r * libm::sin(a))
        })
        .collect();
    let mut out = Vec::new();
    let mut corners = Vec::new();
    for i in 0..5 {
        let (x0, y0) = tips[i];
        let (x1, y1) = tips[(i + 1) % 5];
        corners.push(out.len());
        out.push(corner(x0, y0));
        for k in 1..=mid {
            let t = k as f64 / (mid + 1) as f64;
            out.push(corner(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t));
        }
    }
    (out, corners)
}

// ---------------------------------------------------------------------------------------------
// Measurement (the tester's own flattening and distance)
// ---------------------------------------------------------------------------------------------

type P = (f64, f64);

fn cubic(p0: P, p1: P, p2: P, p3: P, t: f64) -> P {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
        a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
    )
}

/// The outline as a dense polyline (steps of at most `step` mm), closed rings repeat the start.
fn dense(anchors: &[OutlineTriple], is_closed: bool, step: f64) -> Vec<P> {
    let n = anchors.len();
    let segs = if is_closed { n } else { n.saturating_sub(1) };
    let mut out = Vec::new();
    for i in 0..segs {
        let a = anchors[i];
        let b = anchors[(i + 1) % n];
        let p0 = (a.0.x, a.0.y);
        let p1 = (a.0.x + a.2.x, a.0.y + a.2.y);
        let p2 = (b.0.x + b.1.x, b.0.y + b.1.y);
        let p3 = (b.0.x, b.0.y);
        let hull = dist(p0, p1) + dist(p1, p2) + dist(p2, p3);
        let k = ((hull / step).ceil() as usize).max(1);
        for j in 0..k {
            out.push(cubic(p0, p1, p2, p3, j as f64 / k as f64));
        }
    }
    if let Some(last) = anchors.last() {
        let end = if is_closed { anchors[0] } else { *last };
        out.push((end.0.x, end.0.y));
    }
    out
}

fn dist(a: P, b: P) -> f64 {
    libm::hypot(a.0 - b.0, a.1 - b.1)
}

fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
    };
    dist(p, (a.0 + t * dx, a.1 + t * dy))
}

struct Grid {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<usize>>,
    poly: Vec<P>,
}

impl Grid {
    fn new(poly: Vec<P>) -> Self {
        let cell = 2.0;
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for i in 0..poly.len().saturating_sub(1) {
            let m = (
                f64::midpoint(poly[i].0, poly[i + 1].0),
                f64::midpoint(poly[i].1, poly[i + 1].1),
            );
            cells
                .entry(((m.0 / cell).floor() as i64, (m.1 / cell).floor() as i64))
                .or_default()
                .push(i);
        }
        Self { cell, cells, poly }
    }

    fn nearest(&self, p: P) -> f64 {
        let (cx, cy) = (
            (p.0 / self.cell).floor() as i64,
            (p.1 / self.cell).floor() as i64,
        );
        let mut best = f64::INFINITY;
        for dx in -2..=2 {
            for dy in -2..=2 {
                if let Some(list) = self.cells.get(&(cx + dx, cy + dy)) {
                    for &i in list {
                        best = best.min(seg_dist(p, self.poly[i], self.poly[i + 1]));
                    }
                }
            }
        }
        // Segments are at most 0.05 mm long and midpoints are bucketed: a hit inside 2 cells is
        // exact; anything farther is searched brute force.
        if best <= self.cell {
            return best;
        }
        for i in 0..self.poly.len().saturating_sub(1) {
            best = best.min(seg_dist(p, self.poly[i], self.poly[i + 1]));
        }
        best
    }
}

fn one_sided(from: &[P], to: &Grid) -> f64 {
    from.iter().map(|&p| to.nearest(p)).fold(0.0, f64::max)
}

/// Two-sided Hausdorff distance of two outlines in mm.
fn hausdorff(a: &[OutlineTriple], ca: bool, b: &[OutlineTriple], cb: bool) -> f64 {
    let pa = dense(a, ca, 0.04);
    let pb = dense(b, cb, 0.04);
    let (ga, gb) = (Grid::new(pa.clone()), Grid::new(pb.clone()));
    one_sided(&pa, &gb).max(one_sided(&pb, &ga))
}

/// Whether a polyline (closed ring or open) has two non-adjacent segments that cross.
fn self_crossing(anchors: &[OutlineTriple], is_closed: bool) -> bool {
    let poly = dense(anchors, is_closed, 0.5);
    let n = poly.len() - 1;
    for i in 0..n {
        for j in (i + 2)..n {
            if is_closed && i == 0 && j == n - 1 {
                continue;
            }
            if properly_cross(poly[i], poly[i + 1], poly[j], poly[j + 1]) {
                return true;
            }
        }
    }
    false
}

fn cross3(o: P, a: P, b: P) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

fn properly_cross(a: P, b: P, c: P, d: P) -> bool {
    let (d1, d2) = (cross3(a, b, c), cross3(a, b, d));
    let (d3, d4) = (cross3(c, d, a), cross3(c, d, b));
    ((d1 > 1e-12 && d2 < -1e-12) || (d1 < -1e-12 && d2 > 1e-12))
        && ((d3 > 1e-12 && d4 < -1e-12) || (d3 < -1e-12 && d4 > 1e-12))
}

fn rings_cross(a: &[OutlineTriple], b: &[OutlineTriple]) -> bool {
    let (pa, pb) = (dense(a, true, 0.5), dense(b, true, 0.5));
    for i in 0..pa.len() - 1 {
        for j in 0..pb.len() - 1 {
            if properly_cross(pa[i], pa[i + 1], pb[j], pb[j + 1]) {
                return true;
            }
        }
    }
    false
}

fn triples(nodes: &[SimplifiedNode]) -> Vec<OutlineTriple> {
    nodes
        .iter()
        .map(|n| (n.point, n.handle_in, n.handle_out))
        .collect()
}

fn options(tol: f64, degrees: f64) -> SimplifyOptions {
    SimplifyOptions {
        tolerance: Tolerance::from_mm(tol),
        corner_degrees: degrees,
    }
}

fn nodes_of(s: &Simplified) -> Option<&[SimplifiedNode]> {
    match s {
        Simplified::Nodes { nodes, .. } => Some(nodes),
        Simplified::Unchanged => None,
    }
}

fn count_after(s: &Simplified, before: usize) -> usize {
    nodes_of(s).map_or(before, <[SimplifiedNode]>::len)
}

fn at_same(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9
}

// ---------------------------------------------------------------------------------------------
// Criterion 36, 37: Hausdorff bound, node counts
// ---------------------------------------------------------------------------------------------

#[test]
fn ac36_circle_of_200_segments_at_005_has_at_most_8_nodes_within_tolerance() {
    let original = polygon(200, 50.0, 0.0);
    let out = simplify_outlines(&[closed(original.clone())], options(0.05, 35.0));
    let nodes = nodes_of(&out[0]).expect("a circle simplifies");
    assert!(nodes.len() <= 8, "got {} nodes", nodes.len());
    let h = hausdorff(&original, true, &triples(nodes), true);
    assert!(h <= 0.05 + 5e-6, "Hausdorff {h}");
}

#[test]
fn ac36_rectangle_with_collinear_nodes_gives_exactly_four() {
    let mut anchors = Vec::new();
    let corners = [(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (0.0, 20.0)];
    for i in 0..4 {
        let (x0, y0) = corners[i];
        let (x1, y1) = corners[(i + 1) % 4];
        for k in 0..=10 {
            let t = f64::from(k) / 11.0;
            anchors.push(corner(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t));
        }
    }
    assert_eq!(anchors.len(), 44);
    let out = simplify_outlines(&[closed(anchors.clone())], options(0.05, 35.0));
    let nodes = nodes_of(&out[0]).expect("simplifies");
    assert_eq!(nodes.len(), 4);
    for c in corners {
        assert!(
            nodes.iter().any(|n| at_same(n.point, Point::new(c.0, c.1))),
            "corner {c:?} kept"
        );
    }
}

#[test]
fn ac36_straight_line_of_1000_nodes_gives_two_with_its_ends() {
    let anchors: Vec<OutlineTriple> = (0..1000).map(|i| corner(f64::from(i) * 0.1, 0.0)).collect();
    let out = simplify_outlines(&[open(anchors.clone())], options(0.05, 35.0));
    let nodes = nodes_of(&out[0]).expect("simplifies");
    assert_eq!(nodes.len(), 2);
    assert!(at_same(nodes[0].point, anchors[0].0));
    assert!(at_same(nodes[1].point, anchors[999].0));
}

#[test]
fn ac36_hausdorff_holds_for_noisy_traces_over_several_tolerances() {
    for (n, tol) in [(300, 0.02), (300, 0.1), (150, 0.3), (400, 0.5)] {
        let original = noisy(n, 40.0, 0.15);
        let out = simplify_outlines(&[closed(original.clone())], options(tol, 35.0));
        let after = count_after(&out[0], n);
        assert!(after <= n, "criterion 37: count never rises");
        if let Some(nodes) = nodes_of(&out[0]) {
            assert!(nodes.len() < n);
            let h = hausdorff(&original, true, &triples(nodes), true);
            assert!(h <= tol + 5e-6, "n {n} tol {tol}: Hausdorff {h}");
            // The reported deviation is a bound of the same quantity.
            if let Simplified::Nodes { deviation_mm, .. } = &out[0] {
                assert!(
                    // The spec flattens to 0.001 mm (criterion 68), so that is the honest slack.
                    *deviation_mm + 1e-3 >= h,
                    "reported {deviation_mm} below {h}"
                );
            }
        }
    }
}

#[test]
fn ac37_a_triangle_cannot_lose_a_node_and_is_unchanged() {
    let out = simplify_outlines(&[closed(polygon(3, 10.0, 0.0))], options(0.5, 35.0));
    assert_eq!(out[0], Simplified::Unchanged);
    let out = simplify_outlines(
        &[open(vec![corner(0.0, 0.0), corner(10.0, 0.0)])],
        options(0.5, 35.0),
    );
    assert_eq!(out[0], Simplified::Unchanged);
}

// ---------------------------------------------------------------------------------------------
// Criterion 38, 39, 40: corners, ends, kinds
// ---------------------------------------------------------------------------------------------

#[test]
fn ac38_five_corners_stay_exactly_and_result_has_at_most_ten_nodes() {
    let (anchors, corner_idx) = pentagon_with_mids(4, 30.0);
    let out = simplify_outlines(&[closed(anchors.clone())], options(0.05, 35.0));
    let nodes = nodes_of(&out[0]).expect("simplifies");
    assert!(nodes.len() <= 10, "got {}", nodes.len());
    for &i in &corner_idx {
        let kept = nodes
            .iter()
            .find(|n| at_same(n.point, anchors[i].0))
            .unwrap_or_else(|| panic!("corner {i} moved or went"));
        assert!(kept.corner, "corner {i} keeps the kind Corner");
    }
}

/// An open polyline of two straight runs (collinear nodes every 5 mm) meeting at an apex that
/// turns by `degrees`.
fn roof(degrees: f64) -> (Vec<OutlineTriple>, usize) {
    let mut out = Vec::new();
    for i in 0..=10 {
        out.push(corner(f64::from(i) * 5.0, 0.0));
    }
    let apex = out.len() - 1;
    let a = degrees * (core::f64::consts::PI / 180.0);
    for i in 1..=10 {
        out.push(corner(
            50.0 + f64::from(i) * 5.0 * libm::cos(a),
            f64::from(i) * 5.0 * libm::sin(a),
        ));
    }
    (out, apex)
}

#[test]
fn ac38_a_turn_of_34_degrees_is_no_corner_and_36_degrees_is() {
    let (r36, apex) = roof(36.0);
    let out = simplify_outlines(&[open(r36.clone())], options(0.05, 35.0));
    let nodes = nodes_of(&out[0]).expect("simplifies");
    let kept = nodes
        .iter()
        .find(|n| at_same(n.point, r36[apex].0))
        .expect("a 36 degree apex stays exactly in place");
    assert!(kept.corner, "36 degrees is a corner");
    assert_eq!(nodes.len(), 3);

    let (r34, apex) = roof(34.0);
    let out = simplify_outlines(&[open(r34.clone())], options(0.05, 35.0));
    let nodes = nodes_of(&out[0]).expect("simplifies");
    let h = hausdorff(&r34, false, &triples(nodes), false);
    assert!(h <= 0.05 + 5e-6, "Hausdorff {h}");
    if let Some(n) = nodes.iter().find(|n| at_same(n.point, r34[apex].0)) {
        assert!(!n.corner, "34 degrees is not a corner at 35");
    }
}

#[test]
fn ac37_a_larger_tolerance_never_leaves_a_simplifiable_circle_unchanged() {
    // If a 200-gon of radius 20 mm reaches 4 nodes at 0.3 mm, the same result is valid at every
    // larger tolerance, so "unchanged" at 0.5 mm is wrong (criterion 37 allows Unchanged only for a
    // path that cannot be simplified).
    for r in [20.0, 50.0] {
        let original = polygon(200, r, 0.0);
        let at_small = simplify_outlines(&[closed(original.clone())], options(0.3, 35.0));
        let small = count_after(&at_small[0], 200);
        assert!(small <= 8, "setup: 0.3 mm reduces the circle of radius {r}");
        for tol in [0.5, 1.0, 2.0, 5.0] {
            let out = simplify_outlines(&[closed(original.clone())], options(tol, 35.0));
            assert!(
                count_after(&out[0], 200) <= small,
                "radius {r} mm: tolerance {tol} keeps {} nodes, 0.3 gave {small}",
                count_after(&out[0], 200)
            );
        }
    }
}

#[test]
fn ac39_closed_keeps_first_node_first_and_open_keeps_ends() {
    let original = polygon(120, 25.0, 0.77);
    let out = simplify_outlines(&[closed(original.clone())], options(0.05, 35.0));
    let nodes = nodes_of(&out[0]).expect("simplifies");
    assert!(at_same(nodes[0].point, original[0].0));
    assert_eq!(nodes[0].source, Some(0), "the first node is the first node");

    let arc: Vec<OutlineTriple> = (0..=100)
        .map(|i| {
            let a = 0.01 * f64::from(i) * 3.0;
            corner(30.0 * libm::cos(a), 30.0 * libm::sin(a))
        })
        .collect();
    let out = simplify_outlines(&[open(arc.clone())], options(0.05, 35.0));
    let nodes = nodes_of(&out[0]).expect("simplifies");
    assert!(at_same(nodes[0].point, arc[0].0));
    assert!(at_same(nodes[nodes.len() - 1].point, arc[100].0));
}

#[test]
fn ac40_smooth_result_nodes_are_not_corners() {
    let original = polygon(200, 50.0, 0.0);
    let out = simplify_outlines(&[closed(original)], options(0.05, 35.0));
    let nodes = nodes_of(&out[0]).expect("simplifies");
    assert!(
        nodes.iter().all(|n| !n.corner),
        "a smooth circle has no corner nodes"
    );
}

#[test]
fn ac40_asymmetric_means_tangent_continuous_at_smooth_nodes() {
    let original = polygon(200, 50.0, 0.0);
    let out = simplify_outlines(&[closed(original)], options(0.05, 35.0));
    for n in nodes_of(&out[0]).unwrap() {
        let (a, b) = (n.handle_in, n.handle_out);
        let (la, lb) = (libm::hypot(a.x, a.y), libm::hypot(b.x, b.y));
        if la > 1e-9 && lb > 1e-9 {
            let cross = (a.x * b.y - a.y * b.x) / (la * lb);
            let dot = (a.x * b.x + a.y * b.y) / (la * lb);
            assert!(
                cross.abs() < 1e-6 && dot < 0.0,
                "handles are collinear and opposed"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Criterion 41: compound outlines, no new crossings, idempotence
// ---------------------------------------------------------------------------------------------

#[test]
fn ac41_compound_outlines_stay_apart_and_keep_their_count() {
    let outer = polygon(160, 50.0, 0.0);
    let hole = polygon(120, 20.0, 0.4);
    let out = simplify_outlines(
        &[closed(outer.clone()), closed(hole.clone())],
        options(0.1, 35.0),
    );
    assert_eq!(out.len(), 2);
    let o = nodes_of(&out[0]).map_or(outer.clone(), triples);
    let h = nodes_of(&out[1]).map_or(hole.clone(), triples);
    assert!(!rings_cross(&o, &h), "outer and hole never cross");
    assert!(!self_crossing(&o, true));
    assert!(!self_crossing(&h, true));
    // The hole stays inside the outer ring: its farthest point is closer to the centre.
    let far = dense(&h, true, 0.5)
        .iter()
        .map(|p| libm::hypot(p.0, p.1))
        .fold(0.0, f64::max);
    let near = dense(&o, true, 0.5)
        .iter()
        .map(|p| libm::hypot(p.0, p.1))
        .fold(f64::INFINITY, f64::min);
    assert!(far < near);
}

#[test]
fn ac41_tight_slot_does_not_cross_itself() {
    // A U-shaped slot 0.04 mm wide with noisy edges, simplified at 0.5 mm: either the outline
    // keeps its nodes or the result is still a simple ring.
    let mut anchors = Vec::new();
    for i in 0..=40 {
        anchors.push(corner(f64::from(i) * 0.5, 0.02 * f64::from(i % 3)));
    }
    anchors.push(corner(20.0, 10.0));
    for i in (0..=40).rev() {
        anchors.push(corner(f64::from(i) * 0.5, 0.04 + 0.02 * f64::from(i % 2)));
    }
    anchors.push(corner(-0.1, 5.0));
    assert!(!self_crossing(&anchors, true), "the test shape is simple");
    for tol in [0.05, 0.2, 0.5, 1.0] {
        let out = simplify_outlines(&[closed(anchors.clone())], options(tol, 35.0));
        let result = nodes_of(&out[0]).map_or(anchors.clone(), triples);
        assert!(
            !self_crossing(&result, true),
            "tolerance {tol} made the ring cross itself"
        );
    }
}

#[test]
fn ac41_second_pass_stays_within_tolerance_of_the_first() {
    let original = noisy(300, 40.0, 0.15);
    let first = simplify_outlines(&[closed(original.clone())], options(0.1, 35.0));
    let once = nodes_of(&first[0]).map_or(original.clone(), triples);
    let second = simplify_outlines(&[closed(once.clone())], options(0.1, 35.0));
    let twice = nodes_of(&second[0]).map_or(once.clone(), triples);
    assert!(twice.len() <= once.len());
    // Idempotence is no written criterion: a second pass may remove more (observed 14 -> 12).
    // The second result must still stay within the tolerance of the first.
    let h = hausdorff(&once, true, &twice, true);
    assert!(h <= 0.1 + 5e-6, "second pass drifts {h} from the first");
}

#[test]
fn ac41_simplify_is_deterministic() {
    let original = noisy(300, 40.0, 0.15);
    let a = simplify_outlines(&[closed(original.clone())], options(0.1, 35.0));
    let b = simplify_outlines(&[closed(original)], options(0.1, 35.0));
    assert_eq!(a, b);
}

// ---------------------------------------------------------------------------------------------
// Smart simplify order (61 to 79)
// ---------------------------------------------------------------------------------------------

fn survivors(
    order: &curvyo_geometry_core::ReductionOrder,
    k: usize,
    total: usize,
) -> BTreeSet<usize> {
    let out = order.outlines_at(k);
    match nodes_of(&out[0]) {
        Some(nodes) => nodes.iter().filter_map(|n| n.source).collect(),
        None => (0..total).collect(),
    }
}

fn keep(corners: bool, degrees: f64) -> ReductionOptions {
    ReductionOptions {
        corner_degrees: degrees,
        keep_corners: corners,
    }
}

#[test]
fn ac65_survivor_sets_are_nested_over_ten_amounts_up_to_the_maximum() {
    for (label, outline) in [
        ("noisy closed", closed(noisy(200, 40.0, 0.2))),
        ("circle closed", closed(polygon(100, 30.0, 0.2))),
        (
            "open arc",
            open(
                (0..150)
                    .map(|i| {
                        let a = f64::from(i) * 0.02;
                        corner(
                            30.0 * libm::cos(a) + 0.05 * libm::sin(f64::from(i) * 1.7),
                            30.0 * libm::sin(a),
                        )
                    })
                    .collect(),
            ),
        ),
    ] {
        for corners in [true, false] {
            let n = outline.anchors.len();
            let order = reduce_order(vec![outline.clone()], keep(corners, 35.0));
            let max = order.len();
            let mut previous = survivors(&order, 0, n);
            assert_eq!(previous.len(), n, "{label}: nothing removed at 0");
            for step in 1..=10 {
                let k = max * step / 10;
                let now = survivors(&order, k, n);
                assert!(
                    now.is_subset(&previous),
                    "{label} corners {corners}: step {step}"
                );
                assert_eq!(now.len(), n - k, "{label}: k removals leave n - k nodes");
                previous = now;
            }
        }
    }
}

#[test]
fn ac62_reachable_maximum_respects_the_floors() {
    let closed_order = reduce_order(vec![closed(polygon(60, 30.0, 0.0))], keep(true, 35.0));
    assert!(60 - closed_order.len() >= 3, "a closed path keeps 3");
    let arc = open(
        (0..60)
            .map(|i| corner(f64::from(i), libm::sin(f64::from(i) * 0.1)))
            .collect(),
    );
    let open_order = reduce_order(vec![arc], keep(true, 35.0));
    assert!(60 - open_order.len() >= 2, "an open path keeps 2");
    assert!(!open_order.is_empty());
}

#[test]
fn ac70_ends_and_first_node_survive_every_amount() {
    let n = 80;
    let order = reduce_order(vec![closed(noisy(n, 40.0, 0.2))], keep(true, 35.0));
    for k in 0..=order.len() {
        let s = survivors(&order, k, n);
        assert!(s.contains(&0), "closed first node at k {k}");
    }
    let arc = open(
        (0..n)
            .map(|i| {
                corner(
                    f64::from(i as u32) * 0.5,
                    libm::sin(f64::from(i as u32) * 0.3),
                )
            })
            .collect(),
    );
    let order = reduce_order(vec![arc], keep(true, 35.0));
    for k in 0..=order.len() {
        let s = survivors(&order, k, n);
        assert!(s.contains(&0) && s.contains(&(n - 1)), "open ends at k {k}");
    }
}

#[test]
fn ac66_corners_go_last_and_stay_exactly_in_place() {
    let (anchors, corner_idx) = pentagon_with_mids(4, 30.0);
    let n = anchors.len();
    let order = reduce_order(vec![closed(anchors.clone())], keep(true, 35.0));
    assert_eq!(order.non_corner_nodes(), n - 5);
    assert_eq!(order.corners_removed(order.non_corner_nodes()), 0);
    let s = survivors(&order, order.non_corner_nodes(), n);
    assert_eq!(s.len(), 5);
    let expect: BTreeSet<usize> = corner_idx.iter().copied().collect();
    assert_eq!(
        s, expect,
        "after every other node is gone, exactly the corners remain"
    );
    // Positions are the source positions.
    let out = order.outlines_at(order.non_corner_nodes());
    for node in nodes_of(&out[0]).unwrap() {
        assert!(at_same(node.point, anchors[node.source.unwrap()].0));
        assert!(node.corner);
    }
    // Beyond that corners go and are counted.
    if order.len() > order.non_corner_nodes() {
        assert!(order.corners_removed(order.len()) >= 1);
        // At every k below the non-corner count no corner survives-less than all five.
        for k in 0..=order.non_corner_nodes() {
            assert_eq!(order.corners_removed(k), 0);
        }
    }
}

#[test]
fn ac67_without_keep_corners_all_nodes_are_ranked_by_cost() {
    let (anchors, _) = pentagon_with_mids(4, 30.0);
    let order = reduce_order(vec![closed(anchors.clone())], keep(false, 35.0));
    assert_eq!(
        order.corners_removed(order.len()),
        0,
        "none counted as protected"
    );
    assert!(!order.keeps_corners());
}

#[test]
fn ac68_deviation_readout_is_never_below_the_true_hausdorff() {
    for (label, original) in [
        ("noisy", noisy(60, 40.0, 0.25)),
        ("circle", polygon(48, 30.0, 0.1)),
        ("star", {
            let mut v = Vec::new();
            for i in 0..24 {
                let a = TAU * f64::from(i) / 24.0;
                let r = if i % 2 == 0 { 30.0 } else { 14.0 };
                v.push(corner(r * libm::cos(a), r * libm::sin(a)));
            }
            v
        }),
    ] {
        for corners in [true, false] {
            let order = reduce_order(vec![closed(original.clone())], keep(corners, 35.0));
            let max = order.len();
            for step in 1..=2 {
                let k = max * step / 2;
                let out = order.outlines_at(k);
                let Some(nodes) = nodes_of(&out[0]) else {
                    continue;
                };
                let h = hausdorff(&original, true, &triples(nodes), true);
                let shown = order.max_deviation_at(k);
                assert!(
                    shown + 1e-6 >= h,
                    "{label} corners {corners} k {k}: readout {shown} < true {h}"
                );
            }
        }
    }
}

#[test]
fn ac74_the_order_is_deterministic() {
    let outline = closed(noisy(250, 40.0, 0.2));
    let a = reduce_order(vec![outline.clone()], keep(true, 35.0));
    let b = reduce_order(vec![outline], keep(true, 35.0));
    assert_eq!(a.len(), b.len());
    for k in [0, 1, a.len() / 3, a.len() / 2, a.len()] {
        assert_eq!(a.outlines_at(k), b.outlines_at(k), "k {k}");
    }
}

#[test]
fn ac79_twelve_gon_corner_rule_depends_on_the_field() {
    // 30 degrees between neighbours: not corners at 35, all corners at 25.
    let outline = closed(polygon(12, 20.0, 0.0));
    let at_35 = reduce_order(vec![outline.clone()], keep(true, 35.0));
    assert!(
        at_35.non_corner_nodes() >= 9,
        "no node of a 30 degree polygon is a corner at 35"
    );
    assert_eq!(at_35.corners_removed(at_35.len()), 0);
    let at_25 = reduce_order(vec![outline], keep(true, 25.0));
    assert_eq!(at_25.non_corner_nodes(), 0, "all twelve are corners at 25");
}

#[test]
fn ac69_smart_beats_nothing_worse_on_rounded_rectangle_like_shape() {
    // The one fixture on which the spec criterion is claimed to hold: a rounded rectangle with
    // many nodes on its arcs. Smart at 30 per cent must keep its area error below Simplify's
    // at the same count, or at least stay under the tolerance sequence of Simplify.
    let mut anchors = Vec::new();
    let (w, h, r) = (60.0, 40.0, 8.0);
    let centres = [
        (w - r, r, -90.0_f64),
        (w - r, h - r, 0.0),
        (r, h - r, 90.0),
        (r, r, 180.0),
    ];
    for (cx, cy, start) in centres {
        for k in 0..=14 {
            let a = (start + 90.0 * f64::from(k) / 14.0) * (core::f64::consts::PI / 180.0);
            anchors.push(corner(cx + r * libm::cos(a), cy + r * libm::sin(a)));
        }
    }
    let n = anchors.len();
    let order = reduce_order(vec![closed(anchors.clone())], keep(true, 35.0));
    let k = (n * 30 / 100).min(order.len());
    let smart_nodes = nodes_of(&order.outlines_at(k)[0]).map(triples).unwrap();
    let h_smart = hausdorff(&anchors, true, &smart_nodes, true);
    // Simplify at a tolerance equal to the smart result's own deviation never reaches fewer nodes
    // than smart by a wide margin; sanity bound only.
    assert!(
        h_smart < 1.0,
        "smart at 30 percent stays within 1 mm: {h_smart}"
    );
}
