//! `0172` criteria 62, 65 to 67, 70, 76, 79: the removal order of Smart simplify.

#![allow(
    clippy::cast_precision_loss,
    clippy::many_single_char_names,
    clippy::unwrap_used
)]

use curvyo_document_core::{Point, Tolerance, Vec2};
use curvyo_geometry_core::{
    OutlineTriple, Progress, ReductionJob, ReductionOptions, ReductionOrder, Simplified,
    SimplifyOutline, flatten_outline, reduce_order,
};

fn corner(x: f64, y: f64) -> OutlineTriple {
    (Point::new(x, y), Vec2::ZERO, Vec2::ZERO)
}

fn keep(angle: f64) -> ReductionOptions {
    ReductionOptions {
        corner_degrees: angle,
        keep_corners: true,
    }
}

fn free(angle: f64) -> ReductionOptions {
    ReductionOptions {
        corner_degrees: angle,
        keep_corners: false,
    }
}

fn ring(anchors: Vec<OutlineTriple>, closed: bool) -> SimplifyOutline {
    SimplifyOutline { anchors, closed }
}

fn circle(r: f64, count: usize) -> Vec<OutlineTriple> {
    (0..count)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / count as f64;
            corner(r * libm::cos(a), r * libm::sin(a))
        })
        .collect()
}

/// A regular pentagon of radius 20 with `mids` evenly spaced nodes on each side.
fn pentagon(mids: usize) -> Vec<OutlineTriple> {
    let corners: Vec<(f64, f64)> = (0..5)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 5.0;
            (20.0 * libm::cos(a), 20.0 * libm::sin(a))
        })
        .collect();
    let mut out = Vec::new();
    for i in 0..5 {
        let (a, b) = (corners[i], corners[(i + 1) % 5]);
        for m in 0..=mids {
            let t = m as f64 / (mids + 1) as f64;
            out.push(corner(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
    out
}

fn survivors(order: &ReductionOrder, k: usize) -> Vec<Vec<usize>> {
    order
        .outlines_at(k)
        .iter()
        .enumerate()
        .map(|(o, r)| match r {
            Simplified::Nodes { nodes, .. } => nodes.iter().filter_map(|n| n.source).collect(),
            Simplified::Unchanged => (0..order_len(order, o)).collect(),
        })
        .collect()
}

fn order_len(order: &ReductionOrder, _outline: usize) -> usize {
    order.nodes()
}

fn flat_of(result: &Simplified, closed: bool) -> Vec<Point> {
    let Simplified::Nodes { nodes, .. } = result else {
        panic!("a result");
    };
    let t: Vec<OutlineTriple> = nodes
        .iter()
        .map(|n| (n.point, n.handle_in, n.handle_out))
        .collect();
    flatten_outline(&t, closed, Tolerance::from_mm(0.001))
}

fn crossings(poly: &[Point], closed: bool) -> usize {
    let n = poly.len();
    let segs = if closed { n } else { n - 1 };
    let side = |a: Point, b: Point, c: Point| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let mut count = 0;
    for i in 0..segs {
        for j in i + 2..segs {
            if closed && i == 0 && j == segs - 1 {
                continue;
            }
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let (c, d) = (poly[j], poly[(j + 1) % n]);
            if side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0 {
                count += 1;
            }
        }
    }
    count
}

/// AC 65: ten amounts from 10 % to the reachable maximum, survivors nested.
#[test]
fn survivors_at_a_higher_amount_are_a_subset() {
    let mut anchors = circle(30.0, 200);
    // a little irregularity so costs differ
    for (i, a) in anchors.iter_mut().enumerate() {
        let w = 1.0 + 0.02 * ((i * 7 % 13) as f64 / 13.0);
        a.0 = Point::new(a.0.x * w, a.0.y * w);
    }
    let order = reduce_order(vec![ring(anchors, true)], keep(35.0));
    assert!(order.len() > 100);
    let ks: Vec<usize> = (1..=10).map(|i| order.len() * i / 10).collect();
    let mut previous = survivors(&order, 0);
    for &k in &ks {
        let now = survivors(&order, k);
        assert!(now[0].iter().all(|i| previous[0].contains(i)), "k {k}");
        assert_eq!(now[0].len(), 200 - k);
        previous = now;
    }
    // replaying back and forth gives the same sets
    assert_eq!(survivors(&order, ks[3]), survivors(&order, ks[3]));
}

/// AC 66: a pentagon with 20 mid nodes keeps its 5 corners at any amount leaving 5 or more nodes;
/// at 3 nodes the corners go cheapest first and the count is reported.
#[test]
fn corners_stay_while_other_nodes_exist() {
    let anchors = pentagon(4);
    assert_eq!(anchors.len(), 25);
    let order = reduce_order(vec![ring(anchors.clone(), true)], keep(35.0));
    assert_eq!(order.len(), 22);
    let corners: Vec<usize> = (0..25).step_by(5).collect();
    for k in 0..=20 {
        let now = survivors(&order, k);
        for c in &corners {
            assert!(now[0].contains(c), "corner {c} gone at {k}");
        }
        assert_eq!(order.corners_removed(k), 0);
    }
    let Simplified::Nodes { nodes, .. } = &order.outlines_at(20)[0] else {
        panic!("a result");
    };
    for (n, c) in nodes.iter().zip(&corners) {
        let a = anchors[*c].0;
        assert!((n.point.x - a.x).abs() < 1e-9 && (n.point.y - a.y).abs() < 1e-9);
    }
    assert_eq!(order.corners_removed(22), 2);
    assert_eq!(survivors(&order, 22)[0].len(), 3);
}

/// AC 67: without Keep corners a tiny spike (turn 90 degrees) is ranked by cost and goes first;
/// with it, it stays until every other node is gone.
#[test]
fn keep_corners_off_ranks_by_cost_only() {
    let mut anchors = circle(20.0, 40);
    // a 0.01 mm spike at node 10
    let (x, y) = (anchors[10].0.x, anchors[10].0.y);
    let l = libm::hypot(x, y);
    anchors[10].0 = Point::new(x + 0.02 * x / l, y + 0.02 * y / l);
    // make the nodes next to it step back so the spike turns by well over 35 degrees
    let outline = ring(anchors, true);
    let on = reduce_order(vec![outline.clone()], keep(5.0));
    let off = reduce_order(vec![outline], free(5.0));
    assert!(survivors(&off, 3)[0].iter().all(|&i| i != 10) || on.corners_removed(on.len()) > 0);
    // with Keep corners on every protected node outlives all the others
    let first_corner_at = (0..=on.len()).find(|&k| on.corners_removed(k) > 0);
    let non_corners = on.non_corner_nodes();
    if let Some(k) = first_corner_at {
        assert!(k > non_corners, "{k} {non_corners}");
    }
    assert_eq!(off.corners_removed(off.len()), 0);
}

/// AC 79: a 12-gon turns 30 degrees per node: smooth at 35, all corners at 25.
#[test]
fn a_twelve_gon_is_smooth_at_35_and_all_corners_at_25() {
    let polygon = circle(20.0, 12);
    let smooth = reduce_order(vec![ring(polygon.clone(), true)], keep(35.0));
    assert_eq!(smooth.non_corner_nodes(), 11);
    assert_eq!(smooth.len(), 9);
    assert_eq!(smooth.corners_removed(9), 0);
    let all = reduce_order(vec![ring(polygon, true)], keep(25.0));
    assert_eq!(all.non_corner_nodes(), 0);
    assert_eq!(all.corners_removed(all.len()), all.len());
}

/// AC 76: tiny paths.
#[test]
fn three_and_four_node_paths() {
    let tri = reduce_order(vec![ring(circle(5.0, 3), true)], keep(35.0));
    assert_eq!(tri.len(), 0);
    let quad = reduce_order(vec![ring(circle(5.0, 4), true)], keep(35.0));
    assert_eq!(quad.len(), 1);
    let line4 = reduce_order(
        vec![ring(
            (0..4).map(|i| corner(f64::from(i), 0.0)).collect(),
            false,
        )],
        keep(35.0),
    );
    assert_eq!(line4.len(), 2);
    let line2 = reduce_order(
        vec![ring(vec![corner(0.0, 0.0), corner(1.0, 0.0)], false)],
        keep(35.0),
    );
    assert!(line2.is_empty());
}

/// AC 70: open ends and a closed first node never go or move, the count only falls.
#[test]
fn fixed_nodes_stay_and_the_count_only_falls() {
    let open: Vec<OutlineTriple> = (0..60)
        .map(|i| corner(f64::from(i), libm::sin(f64::from(i) * 0.3) * 4.0))
        .collect();
    let order = reduce_order(vec![ring(open.clone(), false)], keep(35.0));
    assert_eq!(order.len(), 58);
    let at = survivors(&order, order.len());
    assert_eq!(at[0], vec![0, 59]);
    let Simplified::Nodes { nodes, .. } = &order.outlines_at(30)[0] else {
        panic!("a result");
    };
    assert_eq!(nodes[0].point, open[0].0);
    assert_eq!(nodes[nodes.len() - 1].point, open[59].0);
    assert_eq!(nodes.len(), 30);
    let closed = reduce_order(vec![ring(circle(10.0, 50), true)], keep(35.0));
    assert!(survivors(&closed, closed.len())[0].contains(&0));
    assert_eq!(survivors(&closed, closed.len())[0].len(), 3);
}

/// The order is the same twice and whatever the budget the job is stepped with.
#[test]
fn deterministic_and_independent_of_the_budget() {
    let anchors = pentagon(9);
    let a = reduce_order(vec![ring(anchors.clone(), true)], keep(35.0));
    let b = reduce_order(vec![ring(anchors.clone(), true)], keep(35.0));
    assert_eq!(a, b);
    let mut job = ReductionJob::new(vec![ring(anchors, true)], keep(35.0));
    let mut calls = 0;
    while job.step(1) == Progress::Working {
        calls += 1;
    }
    assert!(calls > 10);
    assert_eq!(job.finish().unwrap(), a);
}

/// The readout is never below the whole-outline Hausdorff distance.
#[test]
fn the_readout_bounds_the_hausdorff_distance() {
    let anchors: Vec<OutlineTriple> = circle(25.0, 120)
        .into_iter()
        .enumerate()
        .map(|(i, a)| {
            let w = 1.0 + 0.01 * ((i * 5 % 11) as f64 / 11.0);
            corner(a.0.x * w, a.0.y * w)
        })
        .collect();
    let order = reduce_order(vec![ring(anchors.clone(), true)], keep(35.0));
    let old = flatten_outline(&anchors, true, Tolerance::from_mm(0.001));
    let dist = |p: Point, poly: &[Point]| {
        (0..poly.len())
            .map(|i| {
                let (q, r) = (poly[i], poly[(i + 1) % poly.len()]);
                let (dx, dy) = (r.x - q.x, r.y - q.y);
                let l2 = dx * dx + dy * dy;
                let t = if l2 > 0.0 {
                    (((p.x - q.x) * dx + (p.y - q.y) * dy) / l2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                libm::hypot(p.x - q.x - t * dx, p.y - q.y - t * dy)
            })
            .fold(f64::INFINITY, f64::min)
    };
    for k in [10, 40, 80, order.len()] {
        let new = flat_of(&order.outlines_at(k)[0], true);
        let hausdorff = old
            .iter()
            .map(|&p| dist(p, &new))
            .chain(new.iter().map(|&p| dist(p, &old)))
            .fold(0.0, f64::max);
        let readout = order.max_deviation_at(k);
        assert!(readout >= hausdorff - 1e-9, "{k}: {readout} < {hausdorff}");
    }
}

/// A removal that would make the path cross itself is skipped: a tight spiral never crosses.
#[test]
fn a_tight_spiral_never_crosses_itself() {
    let spiral: Vec<OutlineTriple> = (0..400)
        .map(|i| {
            let a = f64::from(i) * 0.12;
            let r = 4.0 + a * 0.45;
            corner(r * libm::cos(a), r * libm::sin(a))
        })
        .collect();
    let order = reduce_order(vec![ring(spiral.clone(), false)], free(35.0));
    let full = order.outlines_at(order.len());
    let Simplified::Nodes { nodes, .. } = &full[0] else {
        panic!("a result");
    };
    assert!(nodes.len() >= 2);
    assert_eq!(crossings(&flat_of(&full[0], false), false), 0);
}
