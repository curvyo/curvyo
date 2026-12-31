//! The outline refit (`specs/0158-pen-display` slice 4 criteria 3 and 17): Marker and Calligraphy
//! outlines with pressure and a union of shapes come out of the kernel as polylines or dense
//! pieces; refitted they are curves of about one node per 2 mm that stay within the tolerance of
//! the unfitted outline, keep its area within 0.5 %, its orientation and its corners, and cross
//! nowhere.

// Counts of a few thousand, exact zero tests of crossings, and the textbook names of a Bézier's
// terms.
#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::float_cmp,
    clippy::many_single_char_names
)]

use curvyo_document_core::{
    Angle, DashPattern, Length, LineCap, LineJoin, Markers, Point, Tolerance, Vec2,
};
use curvyo_geometry_core::{
    BooleanOp, FittedStroke, OffsetAnchor, Outline, REFIT_TOLERANCE, StrokeSample, StrokeShape,
    boolean, fit_stroke, flatten_outline, nib_sweep_outline, refit_outlines, signed_area_mm2,
    variable_stroke_outline,
};

const KERNEL_TOLERANCE: Tolerance = Tolerance::from_mm(0.01);

/// A wave `length` mm long whose width runs `0.5 + 0.4 sin` twice over it, at most 2 mm (the
/// tester's pressure stroke).
fn pressure_wave(length: f64) -> FittedStroke {
    let count = (length / 0.25) as usize;
    let samples: Vec<StrokeSample> = (0..=count)
        .map(|i| {
            let f = i as f64 / count as f64;
            let x = f * length;
            let pressure = 0.5 + 0.4 * libm::sin(std::f64::consts::TAU * 2.0 * f);
            StrokeSample {
                point: Point::new(x, 8.0 * libm::sin(x * std::f64::consts::TAU / 40.0)),
                width: Length::from_mm(0.2 + 1.8 * pressure),
            }
        })
        .collect();
    fit_stroke(&samples, Length::from_mm(0.4), Some(Length::from_mm(0.045))).unwrap()
}

fn marker(fitted: &FittedStroke) -> Vec<Vec<OffsetAnchor>> {
    let shape = StrokeShape {
        width: fitted.width,
        join: LineJoin::Round,
        cap: LineCap::Round,
        dash: DashPattern::default(),
        markers: Markers::default(),
        dash_fit: false,
    };
    variable_stroke_outline(
        Outline::new(&fitted.anchors, false),
        &shape,
        fitted.profile.as_ref().unwrap(),
        KERNEL_TOLERANCE,
    )
    .unwrap()
    .into_outlines()
}

fn calligraphy(fitted: &FittedStroke, theta: f64) -> Vec<Vec<OffsetAnchor>> {
    nib_sweep_outline(
        Outline::new(&fitted.anchors, false),
        fitted.width,
        fitted.profile.as_ref(),
        Angle::from_radians(theta * (core::f64::consts::PI / 180.0)),
        KERNEL_TOLERANCE,
    )
    .unwrap()
    .into_outlines()
}

/// Every ring flattened, `steps` points per segment (a line gives its end only).
fn flattened(rings: &[Vec<OffsetAnchor>], steps: usize) -> Vec<Vec<Point>> {
    rings
        .iter()
        .map(|ring| {
            let mut points = Vec::new();
            for (i, a) in ring.iter().enumerate() {
                let b = &ring[(i + 1) % ring.len()];
                let (p0, p3) = (a.point, b.point);
                let p1 = Point::new(p0.x + a.handle_out.x, p0.y + a.handle_out.y);
                let p2 = Point::new(p3.x + b.handle_in.x, p3.y + b.handle_in.y);
                let line = a.handle_out == Vec2::ZERO && b.handle_in == Vec2::ZERO;
                let n = if line { 1 } else { steps };
                for s in 0..n {
                    let t = s as f64 / n as f64;
                    let u = 1.0 - t;
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    points.push(Point::new(
                        w[0] * p0.x + w[1] * p1.x + w[2] * p2.x + w[3] * p3.x,
                        w[0] * p0.y + w[1] * p1.y + w[2] * p2.y + w[3] * p3.y,
                    ));
                }
            }
            points
        })
        .collect()
}

fn area(polygons: &[Vec<Point>]) -> f64 {
    polygons.iter().map(|p| signed_area_mm2(p)).sum()
}

fn perimeter(polygons: &[Vec<Point>]) -> f64 {
    polygons
        .iter()
        .map(|p| {
            (0..p.len())
                .map(|i| {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    libm::hypot(b.x - a.x, b.y - a.y)
                })
                .sum::<f64>()
        })
        .sum()
}

fn nodes(rings: &[Vec<OffsetAnchor>]) -> usize {
    rings.iter().map(Vec::len).sum()
}

fn segment_distance(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0)
    };
    libm::hypot(p.x - a.x - t * dx, p.y - a.y - t * dy)
}

/// The largest distance from a point of `from` to the closed polylines `to`.
fn farthest(from: &[Vec<Point>], to: &[Vec<Point>]) -> f64 {
    from.iter()
        .flatten()
        .map(|&p| {
            to.iter()
                .flat_map(|ring| {
                    (0..ring.len()).map(move |i| (ring[i], ring[(i + 1) % ring.len()]))
                })
                .map(|(a, b)| segment_distance(p, a, b))
                .fold(f64::MAX, f64::min)
        })
        .fold(0.0, f64::max)
}

/// The rings flattened as the refit sees them.
fn fine(rings: &[Vec<OffsetAnchor>]) -> Vec<Vec<Point>> {
    rings
        .iter()
        .map(|ring| {
            let triples: Vec<(Point, Vec2, Vec2)> = ring
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect();
            flatten_outline(&triples, true, Tolerance::from_mm(0.003))
        })
        .collect()
}

/// The number of proper crossings between any two non-adjacent segments of the polylines.
fn crossings(polygons: &[Vec<Point>]) -> usize {
    let segments: Vec<(usize, usize, usize, Point, Point)> = polygons
        .iter()
        .enumerate()
        .flat_map(|(r, p)| (0..p.len()).map(move |i| (r, i, p.len(), p[i], p[(i + 1) % p.len()])))
        .collect();
    let side = |o: Point, p: Point, q: Point| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let mut count = 0;
    for (k, &(ra, ia, na, a0, a1)) in segments.iter().enumerate() {
        let (lo_x, hi_x) = (a0.x.min(a1.x), a0.x.max(a1.x));
        for &(rb, ib, _, b0, b1) in &segments[k + 1..] {
            if b0.x.max(b1.x) < lo_x || b0.x.min(b1.x) > hi_x {
                continue;
            }
            if ra == rb && (ib == (ia + 1) % na || ia == (ib + 1) % na) {
                continue;
            }
            if side(a0, a1, b0) * side(a0, a1, b1) < 0.0
                && side(b0, b1, a0) * side(b0, b1, a1) < 0.0
            {
                count += 1;
            }
        }
    }
    count
}

/// What the refit did to `rings`: (nodes before, nodes after, mm of outline per node after,
/// relative area error, farthest distance either way).
fn check(label: &str, rings: &[Vec<OffsetAnchor>]) -> (usize, usize, f64) {
    let fitted = refit_outlines(rings, REFIT_TOLERANCE);
    let (before, after) = (flattened(rings, 16), flattened(&fitted, 32));
    let outline = perimeter(&before);
    let error = (area(&after) - area(&before)).abs() / area(&before).abs();
    let distance = farthest(&after, &before).max(farthest(&before, &after));
    let per_node = outline / nodes(&fitted) as f64;
    println!(
        "REFIT {label}: {} -> {} nodes, {outline:.0} mm, {per_node:.2} mm/node, area {:.4} %, {distance:.4} mm",
        nodes(rings),
        nodes(&fitted),
        100.0 * error
    );
    assert_eq!(fitted.len(), rings.len(), "{label}: every ring kept");
    for (a, b) in rings.iter().zip(&fitted) {
        let (sa, sb) = (
            signed_area_mm2(&flattened(std::slice::from_ref(a), 16)[0]),
            signed_area_mm2(&flattened(std::slice::from_ref(b), 32)[0]),
        );
        assert_eq!(sa.signum(), sb.signum(), "{label}: orientation kept");
    }
    assert!(error < 0.005, "{label}: area error {error}");
    assert!(
        distance <= REFIT_TOLERANCE.as_mm() + 0.01,
        "{label}: {distance} mm from the unfitted outline"
    );
    let (was, is) = (crossings(&fine(rings)), crossings(&fine(&fitted)));
    println!("REFIT {label}: crossings {was} -> {is}");
    assert!(is <= was, "{label}: no new crossing ({was} -> {is})");
    (nodes(rings), nodes(&fitted), per_node)
}

#[test]
fn c3_marker_with_pressure_is_refitted_to_curves_of_one_node_per_two_mm() {
    for length in [50.0, 150.0, 300.0] {
        let rings = marker(&pressure_wave(length));
        let (_, _, per_node) = check(&format!("Marker {length} mm"), &rings);
        assert!(
            per_node >= 2.0,
            "Marker {length} mm: {per_node:.2} mm per node"
        );
    }
}

#[test]
fn c3_calligraphy_with_pressure_is_refitted_to_curves_of_one_node_per_two_mm() {
    for length in [50.0, 150.0, 300.0] {
        let fitted = pressure_wave(length);
        for theta in [0.0, 30.0, 45.0, 90.0, 135.0, 170.0] {
            let rings = calligraphy(&fitted, theta);
            let (_, _, per_node) = check(&format!("Calligraphy {length} mm theta {theta}"), &rings);
            assert!(
                per_node >= 2.0,
                "Calligraphy {length} mm theta {theta}: {per_node:.2} mm per node"
            );
        }
    }
}

fn polygon_ring(points: &[Point]) -> Vec<OffsetAnchor> {
    points
        .iter()
        .map(|&point| OffsetAnchor {
            point,
            handle_in: Vec2::ZERO,
            handle_out: Vec2::ZERO,
            smooth: false,
        })
        .collect()
}

fn disc(cx: f64, cy: f64, r: f64, count: usize) -> Vec<(Point, Vec2, Vec2)> {
    (0..count)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / count as f64;
            (
                Point::new(cx + r * libm::cos(t), cy + r * libm::sin(t)),
                Vec2::ZERO,
                Vec2::ZERO,
            )
        })
        .collect()
}

#[test]
fn c17_a_union_of_squares_and_discs_keeps_its_corners_and_becomes_curves() {
    let square: Vec<(Point, Vec2, Vec2)> = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)]
        .iter()
        .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
        .collect();
    let a = disc(20.0, 10.0, 6.0, 500);
    let b = disc(28.0, 10.0, 4.0, 500);
    let operands = [&square, &a, &b];
    let outlines: Vec<Vec<Outline<'_>>> = operands
        .iter()
        .map(|o| vec![Outline::new(o, true)])
        .collect();
    let slices: Vec<&[Outline<'_>]> = outlines.iter().map(Vec::as_slice).collect();
    let union = boolean(BooleanOp::Union, &slices, KERNEL_TOLERANCE).unwrap();
    let rings: Vec<Vec<OffsetAnchor>> = union.outlines().iter().map(|p| polygon_ring(p)).collect();
    let (before, after, _) = check("union", &rings);
    assert!(after * 10 < before, "{before} -> {after} nodes");
    let fitted = refit_outlines(&rings, REFIT_TOLERANCE);
    for corner in [(0.0, 0.0), (0.0, 20.0)] {
        assert!(
            fitted[0]
                .iter()
                .any(|a| (a.point.x - corner.0).abs() < 1e-9 && (a.point.y - corner.1).abs() < 1e-9),
            "corner {corner:?} kept as a node"
        );
    }
}

#[test]
fn a_hole_close_to_its_outer_ring_never_crosses_it() {
    // An annulus of polygon circles 0.02 mm apart: refitted or kept, never crossing.
    let outer: Vec<Point> = disc(0.0, 0.0, 5.0, 900).into_iter().map(|t| t.0).collect();
    let mut inner: Vec<Point> = disc(0.0, 0.0, 4.98, 37).into_iter().map(|t| t.0).collect();
    inner.reverse();
    let rings = vec![polygon_ring(&outer), polygon_ring(&inner)];
    let fitted = refit_outlines(&rings, REFIT_TOLERANCE);
    assert_eq!(crossings(&fine(&fitted)), 0);
}

#[test]
fn the_refit_is_deterministic() {
    let rings = marker(&pressure_wave(150.0));
    let a = refit_outlines(&rings, REFIT_TOLERANCE);
    let b = refit_outlines(&rings, REFIT_TOLERANCE);
    assert_eq!(a, b);
}
