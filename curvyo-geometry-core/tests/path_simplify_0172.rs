//! `0172` criteria 36 to 41: the tolerance simplify of existing paths.

use curvyo_document_core::{Point, Tolerance, Vec2};
use curvyo_geometry_core::{
    OutlineTriple, Progress, Simplified, SimplifiedNode, SimplifyJob, SimplifyOptions,
    SimplifyOutline, UnchangedReason, flatten_outline, simplify_outlines,
};

fn corner(x: f64, y: f64) -> OutlineTriple {
    (Point::new(x, y), Vec2::ZERO, Vec2::ZERO)
}

fn options(tol: f64) -> SimplifyOptions {
    SimplifyOptions {
        tolerance: Tolerance::from_mm(tol),
        corner_degrees: 35.0,
    }
}

fn closed(anchors: Vec<OutlineTriple>) -> SimplifyOutline {
    SimplifyOutline {
        anchors,
        closed: true,
    }
}

fn nodes(result: &Simplified) -> &[SimplifiedNode] {
    match result {
        Simplified::Nodes { nodes, .. } => nodes,
        Simplified::Unchanged => panic!("expected a result"),
    }
}

#[allow(clippy::cast_precision_loss)]
fn circle(r: f64, count: usize) -> Vec<OutlineTriple> {
    (0..count)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / count as f64;
            corner(r * libm::cos(a), r * libm::sin(a))
        })
        .collect()
}

fn triples(nodes: &[SimplifiedNode]) -> Vec<OutlineTriple> {
    nodes
        .iter()
        .map(|n| (n.point, n.handle_in, n.handle_out))
        .collect()
}

/// The largest distance of any point of `a` to the polyline `b`, brute force.
fn one_way(a: &[Point], b: &[Point]) -> f64 {
    let dist = |p: Point, q: Point, r: Point| {
        let (dx, dy) = (r.x - q.x, r.y - q.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 {
            (((p.x - q.x) * dx + (p.y - q.y) * dy) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        libm::hypot(p.x - q.x - t * dx, p.y - q.y - t * dy)
    };
    a.iter()
        .map(|&p| {
            (0..b.len() - 1)
                .map(|i| dist(p, b[i], b[i + 1]))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max)
}

fn hausdorff(old: &[OutlineTriple], new: &[OutlineTriple], closed: bool) -> f64 {
    let flat = |t: &[OutlineTriple]| {
        let mut f = flatten_outline(t, closed, Tolerance::from_mm(0.001));
        if closed {
            f.push(f[0]);
        }
        f
    };
    let (a, b) = (flat(old), flat(new));
    one_way(&a, &b).max(one_way(&b, &a))
}

#[test]
fn a_circle_of_200_segments_needs_8_nodes_or_fewer_within_the_tolerance() {
    let old = circle(50.0, 200);
    let out = simplify_outlines(&[closed(old.clone())], options(0.05));
    let new = nodes(&out[0]);
    assert!(new.len() <= 8, "{} nodes", new.len());
    assert!(hausdorff(&old, &triples(new), true) <= 0.05 + 1e-6);
    assert_eq!(
        new[0].point, old[0].0,
        "the first node stays first and in place"
    );
    assert!(new.iter().all(|n| !n.corner));
}

#[test]
fn a_rectangle_with_collinear_nodes_is_four_corners() {
    let mut anchors = Vec::new();
    for (a, b) in [
        ((0.0, 0.0), (100.0, 0.0)),
        ((100.0, 0.0), (100.0, 60.0)),
        ((100.0, 60.0), (0.0, 60.0)),
        ((0.0, 60.0), (0.0, 0.0)),
    ] {
        for k in 0..10 {
            let t = f64::from(k) / 10.0;
            anchors.push(corner(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
    let out = simplify_outlines(&[closed(anchors)], options(0.05));
    let new = nodes(&out[0]);
    assert_eq!(new.len(), 4);
    assert!(new.iter().all(|n| n.corner));
}

#[test]
fn a_thousand_collinear_nodes_are_two() {
    let anchors: Vec<OutlineTriple> = (0..1000).map(|i| corner(f64::from(i) * 0.1, 0.0)).collect();
    let out = simplify_outlines(
        &[SimplifyOutline {
            anchors: anchors.clone(),
            closed: false,
        }],
        options(0.05),
    );
    let new = nodes(&out[0]);
    assert_eq!(new.len(), 2);
    assert_eq!(new[0].point, anchors[0].0);
    assert_eq!(new[1].point, anchors[999].0, "open ends never move");
}

#[test]
fn a_star_keeps_its_five_corners_in_place() {
    let mut anchors = Vec::new();
    let tips: Vec<Point> = (0..5)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 5.0;
            Point::new(40.0 * libm::cos(a), 40.0 * libm::sin(a))
        })
        .collect();
    for i in 0..5 {
        let a = tips[i];
        let next = tips[(i + 1) % 5];
        let inner = |t: f64| Point::new(a.x + (next.x - a.x) * t, a.y + (next.y - a.y) * t);
        anchors.push(corner(a.x, a.y));
        for k in 1..5 {
            let p = inner(f64::from(k) / 5.0);
            anchors.push(corner(p.x, p.y));
        }
    }
    let out = simplify_outlines(&[closed(anchors.clone())], options(0.05));
    let new = nodes(&out[0]);
    assert!(new.len() <= 10, "{} nodes", new.len());
    for tip in &tips {
        assert!(new.iter().any(|n| (n.point.x - tip.x).abs() < 1e-9
            && (n.point.y - tip.y).abs() < 1e-9
            && n.corner));
    }
}

#[test]
fn the_node_count_never_rises_and_a_minimal_path_is_unchanged() {
    let square = vec![
        corner(0.0, 0.0),
        corner(10.0, 0.0),
        corner(10.0, 10.0),
        corner(0.0, 10.0),
    ];
    let out = simplify_outlines(&[closed(square)], options(0.05));
    assert_eq!(out[0], Simplified::Unchanged);
    let bad = simplify_outlines(&[closed(circle(5.0, 20))], options(0.0));
    assert_eq!(bad[0], Simplified::Unchanged);
}

#[test]
fn the_budget_does_not_change_the_result() {
    let outlines = vec![
        closed(circle(50.0, 200)),
        SimplifyOutline {
            anchors: (0..300)
                .map(|i| corner(f64::from(i), libm::sin(f64::from(i) * 0.2)))
                .collect(),
            closed: false,
        },
    ];
    let all = simplify_outlines(&outlines, options(0.05));
    let mut job = SimplifyJob::new(outlines, options(0.05));
    while job.step(1) == Progress::Working {}
    assert_eq!(job.finish(), Some(all));
}

#[test]
fn a_wavy_open_path_stays_within_the_tolerance_and_keeps_its_ends() {
    let old: Vec<OutlineTriple> = (0..400)
        .map(|i| corner(f64::from(i) * 0.25, 8.0 * libm::sin(f64::from(i) * 0.05)))
        .collect();
    let out = simplify_outlines(
        &[SimplifyOutline {
            anchors: old.clone(),
            closed: false,
        }],
        options(0.05),
    );
    let new = nodes(&out[0]);
    assert!(new.len() < 60, "{} nodes", new.len());
    assert!(hausdorff(&old, &triples(new), false) <= 0.05 + 1e-6);
    assert_eq!(new[0].point, old[0].0);
    assert_eq!(new[new.len() - 1].point, old[399].0);
}

/// Criterion 95: an outline that stays says why (the area guard, or nothing to remove).
#[test]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::unwrap_used
)]
fn an_unchanged_outline_names_its_reason() {
    let run = |outline: SimplifyOutline, tol: f64| {
        let mut job = SimplifyJob::new(vec![outline], options(tol));
        while job.step(1000) == Progress::Working {}
        job.finish_with_reasons().unwrap()
    };
    let square = vec![
        corner(0.0, 0.0),
        corner(10.0, 0.0),
        corner(10.0, 10.0),
        corner(0.0, 10.0),
    ];
    let (result, reasons) = run(closed(square), 0.05);
    assert_eq!(result[0], Simplified::Unchanged);
    assert_eq!(reasons[0], UnchangedReason::NothingToRemove);
    // A wobbly closed outline that Simplify would turn into a self-crossing one: the crossing
    // guard (criterion 41) keeps it, and says so. The shapes are a fixed pseudo-random family.
    let mut seed: u64 = 172;
    let mut rnd = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        f64::from(u32::try_from(seed >> 33).unwrap()) / 2_147_483_648.0
    };
    let mut crossing = 0;
    for _ in 0..10 {
        let count = 20 + (rnd() * 200.0).floor() as usize;
        let amp = rnd() * 0.5;
        let lobes = 1.0 + (rnd() * 9.0).floor();
        let anchors: Vec<OutlineTriple> = (0..count)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / count as f64;
                let r = 30.0 * (1.0 + amp * libm::sin(lobes * t)) + rnd() * 0.3;
                corner(r * libm::cos(t), r * libm::sin(t))
            })
            .collect();
        let (result, reasons) = run(closed(anchors), 0.5);
        if result[0] == Simplified::Unchanged && reasons[0] == UnchangedReason::Crossing {
            crossing += 1;
        }
    }
    assert!(crossing >= 1, "the family holds a crossing case");
}
