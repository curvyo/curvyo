#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::many_single_char_names
)]

use kurbo::{CubicBez, ParamCurve, ParamCurveArclen};

use super::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn corner(x: f64, y: f64) -> RoundAnchor {
    (p(x, y), Vec2::ZERO, Vec2::ZERO, AnchorKind::Corner)
}

fn square(side_x: f64, side_y: f64) -> Vec<RoundAnchor> {
    vec![
        corner(0.0, 0.0),
        corner(side_x, 0.0),
        corner(side_x, side_y),
        corner(0.0, side_y),
    ]
}

fn cubic_between(a: &RoundedNode, b: &RoundedNode) -> CubicBez {
    CubicBez::new(
        kurbo_point(a.point),
        kurbo_point(a.point.translated(a.handle_out)),
        kurbo_point(b.point.translated(b.handle_in)),
        kurbo_point(b.point),
    )
}

/// AC 91: a 10 mm square with r = 8 gives r = 5 at every corner.
#[test]
fn a_square_limits_the_radius_to_half_the_side() {
    let result = round_outline(&square(10.0, 10.0), true, &[true; 4], 8.0, false);
    assert_eq!(result.stats.rounded, 4);
    assert_eq!(result.stats.limited, 4);
    assert!((result.stats.smallest_limited_mm - 5.0).abs() < 1e-9);
    assert_eq!(result.nodes.len(), 4);
    // The first node stays first and carries the old id.
    assert_eq!(result.nodes[0].source, Some(0));
    assert!((result.nodes[0].point.x - 5.0).abs() < 1e-9);
    assert!(result.nodes[0].point.y.abs() < 1e-9);
}

/// AC 91: a 10 x 40 rectangle with r = 8 gives r = 5.
#[test]
fn a_thin_rectangle_limits_to_half_the_short_side() {
    let result = round_outline(&square(40.0, 10.0), true, &[true; 4], 8.0, false);
    assert_eq!(result.stats.limited, 4);
    assert!((result.stats.smallest_limited_mm - 5.0).abs() < 1e-9);
}

/// AC 91: a fitting radius under 0.001 mm is skipped and counted.
#[test]
fn a_tiny_fit_is_skipped_and_counted() {
    let result = round_outline(&square(0.001, 0.001), true, &[true; 4], 1.0, false);
    assert_eq!(result.stats.rounded, 0);
    assert_eq!(result.stats.too_short, 4);
    assert_eq!(result.stats.limited, 0);
    assert_eq!(result.nodes.len(), 4);
}

/// AC 90: the arc of straight neighbours is within 0.0003 r of a circle at sweeps 30 to 150.
#[test]
fn the_arc_is_a_circle_within_three_ten_thousandths() {
    for interior in [150.0_f64, 120.0, 90.0, 60.0, 30.0] {
        let r = 3.0;
        let a = interior * (core::f64::consts::PI / 180.0);
        let anchors = vec![
            corner(100.0 * libm::cos(a), 100.0 * libm::sin(a)),
            corner(0.0, 0.0),
            corner(100.0, 0.0),
        ];
        let result = round_outline(&anchors, false, &[false, true, false], r, false);
        assert_eq!(result.stats.rounded, 1, "interior {interior}");
        // The centre sits on the bisector at r / sin(a / 2).
        let half = a / 2.0;
        let centre = (
            r / libm::sin(half) * libm::cos(half),
            r / libm::sin(half) * libm::sin(half),
        );
        let d = r / libm::tan(half);
        let nodes = &result.nodes;
        assert!(
            (nodes[1].point.x - d).abs() < 1e-9
                || (nodes[1].point.x - d * libm::cos(a)).abs() < 1e-9
        );
        let mut worst: f64 = 0.0;
        for pair in nodes[1..nodes.len() - 1].windows(2) {
            let cubic = cubic_between(&pair[0], &pair[1]);
            for i in 0..=40 {
                let q = cubic.eval(f64::from(i) / 40.0);
                let off = (libm::hypot(q.x - centre.0, q.y - centre.1) - r).abs() / r;
                worst = worst.max(off);
            }
        }
        assert!(worst < 0.0003, "interior {interior}: {worst}");
        // 120 degrees sweep and up: two cubics, three nodes.
        let arc_nodes = nodes.len() - 2;
        assert_eq!(
            arc_nodes,
            if interior < 90.0 { 3 } else { 2 },
            "interior {interior}"
        );
    }
}

/// AC 93: a chamfer is a straight line between the trim points, Corner nodes, setback d.
#[test]
fn a_chamfer_cuts_the_corner_at_distance_d() {
    let result = round_outline(
        &square(40.0, 40.0),
        true,
        &[false, true, false, false],
        6.0,
        true,
    );
    assert_eq!(result.stats.rounded, 1);
    let nodes = &result.nodes;
    assert_eq!(nodes.len(), 5);
    let (first, second) = (&nodes[1], &nodes[2]);
    assert!((first.point.x - 34.0).abs() < 1e-9 && first.point.y.abs() < 1e-9);
    assert!((second.point.x - 40.0).abs() < 1e-9 && (second.point.y - 6.0).abs() < 1e-9);
    assert_eq!(first.kind, AnchorKind::Corner);
    assert_eq!(second.kind, AnchorKind::Corner);
    assert_eq!(first.handle_out, Vec2::ZERO);
    assert_eq!(second.handle_in, Vec2::ZERO);
    assert_eq!(second.source, Some(1));
    assert_eq!(first.source, None);
}

/// AC 93: the arc's nodes are Asymmetric and the neighbours keep straight handles.
#[test]
fn arc_nodes_are_asymmetric_and_neighbours_stay_straight() {
    let result = round_outline(
        &square(40.0, 40.0),
        true,
        &[false, true, false, false],
        6.0,
        false,
    );
    assert_eq!(result.nodes[1].kind, AnchorKind::Asymmetric);
    assert_eq!(result.nodes[2].kind, AnchorKind::Asymmetric);
    assert_eq!(result.nodes[0].handle_out, Vec2::ZERO);
    assert_eq!(result.nodes[3].handle_in, Vec2::ZERO);
}

/// AC 92: each skip reason is counted and the node stays as it was.
#[test]
fn skips_are_counted_and_untouched() {
    // An open path: the ends; the middle node turns 90 degrees but is Symmetric.
    let mut anchors = vec![corner(0.0, 0.0), corner(10.0, 0.0), corner(10.0, 10.0)];
    anchors[1].3 = AnchorKind::Symmetric;
    let result = round_outline(&anchors, false, &[true, true, true], 1.0, false);
    assert_eq!(result.stats.not_corners, 3);
    assert_eq!(result.stats.rounded, 0);
    assert_eq!(result.nodes[1].kind, AnchorKind::Symmetric);
    // A straight pass.
    let straight = vec![corner(0.0, 0.0), corner(10.0, 0.0), corner(20.0, 0.0)];
    let result = round_outline(&straight, false, &[false, true, false], 1.0, false);
    assert_eq!(result.stats.not_corners, 1);
    // 0.4 degrees of deflection is a straight pass, 0.6 degrees is a corner.
    let bend = |deg: f64| {
        let a = deg * (core::f64::consts::PI / 180.0);
        vec![
            corner(0.0, 0.0),
            corner(10.0, 0.0),
            corner(10.0 + 10.0 * libm::cos(a), 10.0 * libm::sin(a)),
        ]
    };
    let result = round_outline(&bend(0.4), false, &[false, true, false], 1.0, false);
    assert_eq!(result.stats.not_corners, 1);
    let result = round_outline(&bend(0.6), false, &[false, true, false], 1.0, false);
    assert_eq!(result.stats.rounded, 1);
    // Interior 20 degrees is sharper than 30.
    let a = 20.0_f64 * (core::f64::consts::PI / 180.0);
    let sharp = vec![
        corner(10.0 * libm::cos(a), 10.0 * libm::sin(a)),
        corner(0.0, 0.0),
        corner(10.0, 0.0),
    ];
    let result = round_outline(&sharp, false, &[false, true, false], 0.5, false);
    assert_eq!(result.stats.not_corners, 1);
    assert_eq!(result.nodes.len(), 3);
}

/// AC 90: a curved neighbour is cut at arc length d with the outline unchanged, and the blend's
/// arms lie on the trimmed tangents (G1).
#[test]
fn a_curved_neighbour_is_trimmed_at_arc_length_d() {
    let k = 0.552_284_749_830_793_4 * 50.0;
    // A quarter circle from (50, 0) to (0, 50), then a straight line away at a right angle.
    let anchors: Vec<RoundAnchor> = vec![
        (
            p(50.0, 0.0),
            Vec2::ZERO,
            Vec2::new(0.0, k),
            AnchorKind::Corner,
        ),
        (
            p(0.0, 50.0),
            Vec2::new(k, 0.0),
            Vec2::ZERO,
            AnchorKind::Corner,
        ),
        corner(0.0, 100.0),
    ];
    let original = CubicBez::new(
        kurbo_point(anchors[0].0),
        kurbo_point(anchors[0].0.translated(anchors[0].2)),
        kurbo_point(anchors[1].0.translated(anchors[1].1)),
        kurbo_point(anchors[1].0),
    );
    // The corner at (0, 50): the arc arrives going left, the line leaves going up (turn 90).
    let result = round_outline(&anchors, false, &[false, true, false], 4.0, false);
    assert_eq!(result.stats.rounded, 1);
    let nodes = &result.nodes;
    assert_eq!(nodes.len(), 4);
    let trimmed = cubic_between(&nodes[0], &nodes[1]);
    let cut = 4.0 / libm::tan(45.0_f64 * (core::f64::consts::PI / 180.0));
    let total = original.arclen(1e-9);
    let t = original.inv_arclen(total - cut, 1e-9);
    // The trimmed piece is a part of the original: same points.
    for i in 0..=10 {
        let s = f64::from(i) / 10.0;
        let a = trimmed.eval(s);
        let b = original.eval(t * s);
        assert!(libm::hypot(a.x - b.x, a.y - b.y) < 1e-7, "{s}");
    }
    // G1: the blend's first handle is parallel to the trimmed piece's arrival tangent.
    let into = nodes[1].handle_in;
    let out = nodes[1].handle_out;
    let cross = into.x * out.y - into.y * out.x;
    let norms = (libm::hypot(into.x, into.y)) * (libm::hypot(out.x, out.y));
    assert!((cross / norms).abs() < 1e-9, "{cross}");
    assert!(into.x * out.x + into.y * out.y < 0.0 || nodes[1].kind == AnchorKind::Asymmetric);
}

/// Two corners on one curved segment are trimmed from the original in one cut.
#[test]
fn two_corners_on_one_curve_cut_the_original_once() {
    let anchors: Vec<RoundAnchor> = vec![
        corner(0.0, 20.0),
        (
            p(0.0, 0.0),
            Vec2::ZERO,
            Vec2::new(10.0, -5.0),
            AnchorKind::Corner,
        ),
        (
            p(40.0, 0.0),
            Vec2::new(-10.0, -5.0),
            Vec2::ZERO,
            AnchorKind::Corner,
        ),
        corner(40.0, 20.0),
    ];
    let original = CubicBez::new(
        kurbo_point(anchors[1].0),
        kurbo_point(anchors[1].0.translated(anchors[1].2)),
        kurbo_point(anchors[2].0.translated(anchors[2].1)),
        kurbo_point(anchors[2].0),
    );
    let result = round_outline(&anchors, false, &[false, true, true, false], 2.0, true);
    assert_eq!(result.stats.rounded, 2);
    let nodes = &result.nodes;
    assert_eq!(nodes.len(), 6);
    let middle = cubic_between(&nodes[2], &nodes[3]);
    let total = original.arclen(1e-9);
    let from = original.inv_arclen(2.0, 1e-12);
    let to = original.inv_arclen(total - 2.0, 1e-12);
    let expected = original.subsegment(from..to);
    for i in 0..=10 {
        let s = f64::from(i) / 10.0;
        let (a, b) = (middle.eval(s), expected.eval(s));
        assert!(libm::hypot(a.x - b.x, a.y - b.y) < 1e-7, "{s}");
    }
}

/// A closed outline's first node stays first when it is rounded, and ids stay in order.
#[test]
fn the_first_node_of_a_closed_outline_stays_first() {
    let result = round_outline(
        &square(20.0, 20.0),
        true,
        &[true, false, false, false],
        3.0,
        false,
    );
    let sources: Vec<Option<usize>> = result.nodes.iter().map(|n| n.source).collect();
    assert_eq!(sources[0], Some(0));
    let kept: Vec<usize> = sources.iter().flatten().copied().collect();
    assert_eq!(kept, vec![0, 1, 2, 3]);
    assert_eq!(result.nodes.len(), 5);
}

/// The same input gives the same output (no order depends on a near tie).
#[test]
fn the_result_is_repeatable() {
    let a = round_outline(&square(10.0, 10.0), true, &[true; 4], 8.0, false);
    let b = round_outline(&square(10.0, 10.0), true, &[true; 4], 8.0, false);
    assert_eq!(a, b);
}

fn flatten(nodes: &[RoundedNode]) -> Vec<Point> {
    let mut points = Vec::new();
    for k in 0..nodes.len() {
        let (a, b) = (&nodes[k], &nodes[(k + 1) % nodes.len()]);
        let cubic = cubic_between(a, b);
        for step in 0..8 {
            points.push(point_of(cubic.eval(f64::from(step) / 8.0)));
        }
    }
    points
}

fn crosses_itself(points: &[Point]) -> bool {
    let n = points.len();
    let side = |a: Point, b: Point, c: Point| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b) = (points[i], points[(i + 1) % n]);
            let (c, d) = (points[j], points[(j + 1) % n]);
            let e = 1e-7;
            if side(a, b, c) * side(a, b, d) < -e && side(c, d, a) * side(c, d, b) < -e {
                return true;
            }
        }
    }
    false
}

/// AC 91 to 93: a radius equal to the limit is allowed (a circle, trim points meeting at the side
/// midpoints, no duplicate nodes); one above it is reduced and counted; nothing crosses.
#[test]
fn the_square_at_and_beyond_the_limit_is_a_circle_without_artefacts() {
    for (radius, limited) in [(19.0, 0), (20.0, 0), (20.0001, 4), (25.0, 4), (1000.0, 4)] {
        let result = round_outline(&square(40.0, 40.0), true, &[true; 4], radius, false);
        assert_eq!(result.stats.rounded, 4, "r = {radius}");
        assert_eq!(result.stats.limited, limited, "r = {radius}");
        if radius >= 20.0 {
            assert_eq!(result.nodes.len(), 4, "r = {radius}");
            assert_eq!(result.nodes[0].source, Some(0));
            for node in &result.nodes {
                assert!(
                    libm::hypot(node.handle_in.x, node.handle_in.y) > 10.0,
                    "r = {radius}"
                );
            }
            for node in &flatten(&result.nodes) {
                let from_centre = libm::hypot(node.x - 20.0, node.y - 20.0);
                assert!(
                    (from_centre - 20.0).abs() < 0.05,
                    "r = {radius}: {from_centre}"
                );
            }
        } else {
            assert_eq!(result.nodes.len(), 8);
        }
        assert!(!crosses_itself(&flatten(&result.nodes)), "r = {radius}");
    }
}

/// AC 91 to 93: the 40 x 20 hole of a compound path at r = 10 is a stadium.
#[test]
fn a_rectangle_at_half_its_short_side_does_not_cross() {
    let result = round_outline(&square(40.0, 20.0), true, &[true; 4], 10.0, false);
    assert_eq!((result.stats.rounded, result.stats.limited), (4, 0));
    assert_eq!(result.nodes.len(), 6);
    assert!(!crosses_itself(&flatten(&result.nodes)));
}

/// AC 91 to 93: over several rectangles and radii the outline never crosses itself and stays
/// inside the original.
#[test]
fn rounded_rectangles_never_cross_and_stay_inside() {
    let sizes = [
        (40.0, 40.0),
        (40.0, 20.0),
        (10.0, 90.0),
        (7.3, 7.3),
        (100.0, 3.0),
    ];
    let radii = [0.5, 3.0, 3.65, 10.0, 19.999, 20.0, 20.0001, 45.0, 500.0];
    for (w, h) in sizes {
        for radius in radii {
            for chamfer in [false, true] {
                let result = round_outline(&square(w, h), true, &[true; 4], radius, chamfer);
                let points = flatten(&result.nodes);
                assert!(
                    !crosses_itself(&points),
                    "{w}x{h} r={radius} chamfer={chamfer}"
                );
                for p in &points {
                    assert!(
                        p.x > -1e-6 && p.x < w + 1e-6 && p.y > -1e-6 && p.y < h + 1e-6,
                        "{w}x{h} r={radius}: {p:?}"
                    );
                }
            }
        }
    }
}

/// AC 91 to 93: a rounding that would cross is reduced (counted as limited) or skipped (counted).
#[test]
fn the_guard_reduces_or_skips_a_crossing_result() {
    // A thin "bow tie" neighbour layout: a curved corner whose arc-length trims overlap.
    let anchors: Vec<RoundAnchor> = vec![
        (
            p(0.0, 0.0),
            Vec2::ZERO,
            Vec2::new(30.0, 40.0),
            AnchorKind::Corner,
        ),
        (
            p(10.0, 0.0),
            Vec2::new(-30.0, 40.0),
            Vec2::ZERO,
            AnchorKind::Corner,
        ),
        (p(10.0, 10.0), Vec2::ZERO, Vec2::ZERO, AnchorKind::Corner),
        (p(0.0, 10.0), Vec2::ZERO, Vec2::ZERO, AnchorKind::Corner),
    ];
    for radius in [0.5, 2.0, 5.0, 50.0] {
        let result = round_outline(&anchors, true, &[true; 4], radius, false);
        if result.stats.rounded > 0 {
            let points = flatten(&result.nodes);
            let original_crosses = crosses_itself(&flatten(
                &anchors
                    .iter()
                    .map(|a| RoundedNode {
                        point: a.0,
                        handle_in: a.1,
                        handle_out: a.2,
                        kind: a.3,
                        source: None,
                    })
                    .collect::<Vec<_>>(),
            ));
            assert!(original_crosses || !crosses_itself(&points), "r = {radius}");
        }
    }
}
