//! The nib sweep never writes a self-crossing ring (`specs/0158-pen-display` slice 4 criterion 7):
//! nib angles 0 to 175 degrees in steps of 5 over a wave, a loop, a zigzag and a spiral of 50,
//! 150 and 300 mm, with and without pressure; no two segments of the outline set cross, and its
//! area is within 0.5 % of the union of nib placements.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::float_cmp,
    clippy::many_single_char_names
)]

use std::collections::HashMap;

use curvyo_document_core::{Angle, Length, Point, Tolerance, Vec2};
use curvyo_geometry_core::{
    BooleanOp, FittedStroke, NIB_THICKNESS, OffsetAnchor, OffsetOutlines, Outline, StrokeSample,
    boolean, fit_stroke, flatten_outline, nib_sweep_outline, signed_area_mm2,
};

type Triple = (Point, Vec2, Vec2);

#[derive(Clone, Copy, Debug)]
enum Shape {
    Wave,
    Loop,
    Zigzag,
    Spiral,
    /// The acceptance tests' wave: 12 mm amplitude, 80 mm period.
    TesterWave,
    /// The acceptance tests' loop: radius 14.4 mm, one loop every 60 mm.
    TesterLoop,
    /// The acceptance tests' zigzag: 20 mm high, a leg every 15 mm.
    TesterZigzag,
}

/// The stroke's point at `f` in 0..=1 of a stroke about `length` mm long.
fn at(shape: Shape, f: f64, length: f64) -> Point {
    use std::f64::consts::TAU;
    match shape {
        Shape::Wave => {
            let x = f * length;
            Point::new(x, 8.0 * libm::sin(x * TAU / 40.0))
        }
        // A line with a loop every 50 mm (a prolate cycloid).
        Shape::Loop => {
            let t = f * length / 50.0 * TAU;
            Point::new(
                50.0 / TAU * t * 0.6 - 9.0 * libm::sin(t),
                9.0 * libm::cos(t),
            )
        }
        Shape::Zigzag => {
            let x = f * length * 0.7;
            let phase = (x / 10.0).rem_euclid(2.0);
            Point::new(x, 10.0 * if phase < 1.0 { phase } else { 2.0 - phase })
        }
        Shape::TesterWave => Point::new(length * f, 12.0 * libm::sin(TAU * length * f / 80.0)),
        Shape::TesterLoop => {
            let t = TAU * (length / 60.0) * f;
            Point::new(length * f - 14.4 * libm::sin(t), -14.4 * libm::cos(t))
        }
        Shape::TesterZigzag => {
            let x = length * f;
            let u = (x / 15.0).rem_euclid(2.0);
            Point::new(x, 20.0 * if u < 1.0 { u } else { 2.0 - u })
        }
        Shape::Spiral => {
            let turns = length / 100.0;
            let t = f * turns * TAU;
            let r = 4.0 + 12.0 * f;
            Point::new(r * libm::cos(t), r * libm::sin(t))
        }
    }
}

fn stroke(shape: Shape, length: f64, pressure: bool) -> FittedStroke {
    let count = (length / 0.25) as usize;
    let samples: Vec<StrokeSample> = (0..=count)
        .map(|i| {
            let f = i as f64 / count as f64;
            // The acceptance tests press three times along the stroke, these tests twice.
            let cycles = match shape {
                Shape::TesterWave | Shape::TesterLoop | Shape::TesterZigzag => 3.0,
                _ => 2.0,
            };
            let p = 0.5 + 0.4 * libm::sin(std::f64::consts::TAU * cycles * f);
            let width = if pressure { 0.2 + 1.8 * p } else { 2.0 };
            StrokeSample {
                point: at(shape, f, length),
                width: Length::from_mm(width),
            }
        })
        .collect();
    let tolerance = pressure.then(|| Length::from_mm(0.045));
    fit_stroke(&samples, Length::from_mm(0.4), tolerance).unwrap()
}

fn sweep(fitted: &FittedStroke, theta: f64) -> OffsetOutlines {
    nib_sweep_outline(
        Outline::new(&fitted.anchors, false),
        fitted.width,
        fitted.profile.as_ref(),
        Angle::from_radians(theta * (core::f64::consts::PI / 180.0)),
        Tolerance::from_mm(0.01),
    )
    .unwrap()
}

/// The rings flattened within 0.002 mm, and sampled 40 points per segment.
fn polylines(result: &OffsetOutlines) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = result
        .outlines()
        .iter()
        .map(|ring| {
            let triples: Vec<Triple> = ring
                .iter()
                .map(|a| (a.point, a.handle_in, a.handle_out))
                .collect();
            flatten_outline(&triples, true, Tolerance::from_mm(0.002))
        })
        .collect();
    out.extend(result.outlines().iter().map(|ring| uniform(ring, 40)));
    out
}

/// The ring sampled `steps` points per segment by parameter.
fn uniform(ring: &[OffsetAnchor], steps: usize) -> Vec<Point> {
    let mut points = Vec::new();
    for (i, a) in ring.iter().enumerate() {
        let b = &ring[(i + 1) % ring.len()];
        let (p0, p3) = (a.point, b.point);
        let (p1, p2) = (p0.translated(a.handle_out), p3.translated(b.handle_in));
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            points.push(Point::new(
                w[0] * p0.x + w[1] * p1.x + w[2] * p2.x + w[3] * p3.x,
                w[0] * p0.y + w[1] * p1.y + w[2] * p2.y + w[3] * p3.y,
            ));
        }
    }
    points
}

/// The proper crossings of non-adjacent segments of the closed polylines, and one of them.
fn crossings(rings: &[Vec<Point>]) -> (usize, Option<Point>) {
    let segments: Vec<(usize, usize, Point, Point)> = rings
        .iter()
        .enumerate()
        .flat_map(|(r, p)| (0..p.len()).map(move |i| (r, i, p[i], p[(i + 1) % p.len()])))
        .collect();
    let cell = 0.5;
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, s) in segments.iter().enumerate() {
        let (x0, x1) = (
            (s.2.x.min(s.3.x) / cell).floor() as i64,
            (s.2.x.max(s.3.x) / cell).floor() as i64,
        );
        let (y0, y1) = (
            (s.2.y.min(s.3.y) / cell).floor() as i64,
            (s.2.y.max(s.3.y) / cell).floor() as i64,
        );
        for x in x0..=x1 {
            for y in y0..=y1 {
                grid.entry((x, y)).or_default().push(k);
            }
        }
    }
    let side = |o: Point, p: Point, q: Point| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let mut pairs = std::collections::HashSet::new();
    let mut example = None;
    for members in grid.values() {
        for (k, &i) in members.iter().enumerate() {
            for &j in &members[k + 1..] {
                let ((ra, ia, a0, a1), (rb, ib, b0, b1)) = (segments[i], segments[j]);
                let n = rings[ra].len();
                if ra == rb && (ia == ib || (ia + 1) % n == ib || (ib + 1) % n == ia) {
                    continue;
                }
                if side(a0, a1, b0) * side(a0, a1, b1) < 0.0
                    && side(b0, b1, a0) * side(b0, b1, a1) < 0.0
                {
                    pairs.insert((i.min(j), i.max(j)));
                    example = Some(a0);
                }
            }
        }
    }
    (pairs.len(), example)
}

/// The sweep's area as the union of the hulls of nib placements `step` mm apart along the
/// fitted centre line.
fn reference(fitted: &FittedStroke, theta: f64, step: f64) -> f64 {
    let anchors = &fitted.anchors;
    let mut dense: Vec<(Point, f64)> = vec![(anchors[0].0, 0.0)];
    for pair in anchors.windows(2) {
        let (p0, p3) = (pair[0].0, pair[1].0);
        let p1 = Point::new(p0.x + pair[0].2.x, p0.y + pair[0].2.y);
        let p2 = Point::new(p3.x + pair[1].1.x, p3.y + pair[1].1.y);
        for s in 1..=200 {
            let t = f64::from(s) / 200.0;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            let p = Point::new(
                w[0] * p0.x + w[1] * p1.x + w[2] * p2.x + w[3] * p3.x,
                w[0] * p0.y + w[1] * p1.y + w[2] * p2.y + w[3] * p3.y,
            );
            let last = dense[dense.len() - 1];
            dense.push((p, last.1 + libm::hypot(p.x - last.0.x, p.y - last.0.y)));
        }
    }
    let total = dense[dense.len() - 1].1;
    let theta = theta * (core::f64::consts::PI / 180.0);
    let axis = Vec2::new(libm::cos(theta), -libm::sin(theta));
    let across = Vec2::new(-axis.y, axis.x);
    let width = fitted.width.as_mm();
    let mut placements: Vec<[Point; 4]> = Vec::new();
    let mut last_s = f64::MIN;
    for (i, &(p, s)) in dense.iter().enumerate() {
        if s - last_s < step && i + 1 != dense.len() {
            continue;
        }
        last_s = s;
        let m = fitted
            .profile
            .as_ref()
            .and_then(|profile| profile.sample((s / total).clamp(0.0, 1.0)))
            .unwrap_or(1.0);
        let (a, c) = (width * m / 2.0, width * m * NIB_THICKNESS / 2.0);
        let at = |sa: f64, sc: f64| {
            Point::new(
                p.x + axis.x * sa * a + across.x * sc * c,
                p.y + axis.y * sa * a + across.y * sc * c,
            )
        };
        placements.push([at(1.0, 1.0), at(-1.0, 1.0), at(-1.0, -1.0), at(1.0, -1.0)]);
    }
    let hulls: Vec<Vec<Triple>> = placements
        .windows(2)
        .map(|pair| {
            hull(pair.iter().flatten().copied().collect())
                .into_iter()
                .map(|p| (p, Vec2::ZERO, Vec2::ZERO))
                .collect()
        })
        .collect();
    let outlines: Vec<[Outline<'_>; 1]> = hulls.iter().map(|h| [Outline::new(h, true)]).collect();
    let operands: Vec<&[Outline<'_>]> = outlines.iter().map(<[Outline<'_>; 1]>::as_slice).collect();
    boolean(BooleanOp::Union, &operands, Tolerance::from_mm(0.004))
        .unwrap()
        .outlines()
        .iter()
        .map(|p| signed_area_mm2(p))
        .sum()
}

/// The convex hull of `points` (monotone chain).
fn hull(mut points: Vec<Point>) -> Vec<Point> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let cross =
        |o: Point, a: Point, b: Point| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut lower: Vec<Point> = Vec::new();
    for &p in &points {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<Point> = Vec::new();
    for &p in points.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn check(shape: Shape, length: f64, pressure: bool) -> (Vec<String>, usize, usize) {
    let fitted = stroke(shape, length, pressure);
    let mut failures = Vec::new();
    let (mut rings, mut fallback) = (0, 0);
    for step in 0..36 {
        let theta = f64::from(step) * 5.0;
        let result = sweep(&fitted, theta);
        let polylines = polylines(&result);
        // The first half is the flattened set, the second the same rings sampled by parameter;
        // a crossing between the two halves is not one of the outline, so each half is checked.
        let half = polylines.len() / 2;
        rings += half;
        fallback += result.fallback_outlines();
        let (fine, example) = crossings(&polylines[..half]);
        let (sampled, other) = crossings(&polylines[half..]);
        let (count, example) = (fine + sampled, example.or(other));
        let area: f64 = polylines[..half].iter().map(|p| signed_area_mm2(p)).sum();
        let exact = reference(&fitted, theta, 0.25);
        let error = (area - exact).abs() / exact;
        if count > 0 || error > 0.005 {
            failures.push(format!(
                "{shape:?} {length} pressure {pressure} theta {theta}: {count} crossings near {example:?}, area {area:.2} against {exact:.2} ({:.3} %)",
                100.0 * error
            ));
        }
    }
    println!("SWEEP {shape:?} {length} {pressure}: {fallback} of {rings} rings polylines");
    (failures, rings, fallback)
}

fn run(shape: Shape) {
    let mut failures = Vec::new();
    for length in [50.0, 150.0, 300.0] {
        for pressure in [false, true] {
            failures.extend(check(shape, length, pressure).0);
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn c7_a_wave_never_crosses_itself_at_any_nib_angle() {
    run(Shape::Wave);
}

#[test]
fn c7_a_loop_never_crosses_itself_at_any_nib_angle() {
    run(Shape::Loop);
}

#[test]
fn c7_a_zigzag_never_crosses_itself_at_any_nib_angle() {
    run(Shape::Zigzag);
}

#[test]
fn c7_a_spiral_never_crosses_itself_at_any_nib_angle() {
    run(Shape::Spiral);
}

#[test]
fn c7_the_acceptance_tests_wave_never_crosses_itself_at_any_nib_angle() {
    run(Shape::TesterWave);
}

#[test]
fn c7_the_acceptance_tests_loop_never_crosses_itself_at_any_nib_angle() {
    run(Shape::TesterLoop);
}

#[test]
fn c7_the_acceptance_tests_zigzag_never_crosses_itself_at_any_nib_angle() {
    run(Shape::TesterZigzag);
}
