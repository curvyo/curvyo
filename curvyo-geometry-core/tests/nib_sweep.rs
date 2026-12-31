//! The nib sweep (`specs/0158-pen-display` slice 4 criteria 2, 3 and 7, ADR 0095 amendment B3):
//! the thickness of a straight stroke across its direction, the outline against a dense union of
//! nib placements on curves with and without pressure, the node budget, repeatability, and a
//! figure eight with its holes.

// Counts and parameters of a few hundred, exact zero tests of crossings and the textbook names of
// a Bézier's terms.
#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::many_single_char_names
)]

use curvyo_document_core::{Angle, Length, Point, Tolerance, Vec2};
use curvyo_geometry_core::{
    BooleanOp, FittedStroke, NIB_THICKNESS, NibSweepError, OffsetAnchor, OffsetOutlines, Outline,
    REFIT_TOLERANCE, StrokeSample, boolean, fit_stroke, nib_sweep_outline, refit_outlines,
    signed_area_mm2,
};

type Triple = (Point, Vec2, Vec2);

const TOLERANCE_MM: f64 = 0.01;
/// Nib angles the curve tests run at.
const ANGLES: [f64; 6] = [0.0, 30.0, 45.0, 90.0, 135.0, 170.0];

fn add(p: Point, v: Vec2, f: f64) -> Point {
    Point::new(p.x + v.x * f, p.y + v.y * f)
}

fn degrees(value: f64) -> Angle {
    Angle::from_radians(value * (core::f64::consts::PI / 180.0))
}

/// A unit vector `phi` degrees counter-clockwise on screen (the document's y grows down).
fn direction(phi: f64) -> Vec2 {
    let r = phi * (core::f64::consts::PI / 180.0);
    Vec2::new(libm::cos(r), -libm::sin(r))
}

fn sweep(
    anchors: &[Triple],
    width: f64,
    fitted: Option<&FittedStroke>,
    theta: f64,
) -> OffsetOutlines {
    nib_sweep_outline(
        Outline::new(anchors, false),
        Length::from_mm(width),
        fitted.and_then(|f| f.profile.as_ref()),
        degrees(theta),
        Tolerance::from_mm(TOLERANCE_MM),
    )
    .unwrap()
}

/// Every outline flattened into points `steps` per cubic.
fn flattened(result: &OffsetOutlines, steps: usize) -> Vec<Vec<Point>> {
    result
        .outlines()
        .iter()
        .map(|outline| {
            let mut points = Vec::new();
            for (i, a) in outline.iter().enumerate() {
                let b: &OffsetAnchor = &outline[(i + 1) % outline.len()];
                let (p0, p3) = (a.point, b.point);
                let (p1, p2) = (add(p0, a.handle_out, 1.0), add(p3, b.handle_in, 1.0));
                for s in 0..steps {
                    let t = s as f64 / steps as f64;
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
    polygons
        .iter()
        .map(|p| signed_area_mm2(p))
        .sum::<f64>()
        .abs()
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

fn nodes(result: &OffsetOutlines) -> usize {
    result.outlines().iter().map(Vec::len).sum()
}

/// The thickness across direction `phi` at the middle of a straight stroke of `length`.
fn thickness_across(result: &OffsetOutlines, phi: f64, length: f64) -> f64 {
    let along = direction(phi);
    let across = Vec2::new(-along.y, along.x);
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for polygon in flattened(result, 64) {
        for i in 0..polygon.len() {
            let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
            let (sa, sb) = (
                a.x * along.x + a.y * along.y - length / 2.0,
                b.x * along.x + b.y * along.y - length / 2.0,
            );
            if sa * sb <= 0.0 && sa != sb {
                let f = sa / (sa - sb);
                let p = Point::new(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f);
                let c = p.x * across.x + p.y * across.y;
                low = low.min(c);
                high = high.max(c);
            }
        }
    }
    high - low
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

/// The centre line flattened densely with its arc length.
fn centre_points(anchors: &[Triple]) -> Vec<(Point, f64)> {
    let mut out = vec![(anchors[0].0, 0.0)];
    for pair in anchors.windows(2) {
        let (p0, p3) = (pair[0].0, pair[1].0);
        let (p1, p2) = (add(p0, pair[0].2, 1.0), add(p3, pair[1].1, 1.0));
        for s in 1..=400 {
            let t = f64::from(s) / 400.0;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            let p = Point::new(
                w[0] * p0.x + w[1] * p1.x + w[2] * p2.x + w[3] * p3.x,
                w[0] * p0.y + w[1] * p1.y + w[2] * p2.y + w[3] * p3.y,
            );
            let last = out[out.len() - 1];
            out.push((p, last.1 + libm::hypot(p.x - last.0.x, p.y - last.0.y)));
        }
    }
    out
}

/// The exact sweep, as the union of the hulls of nib placements about 0.05 mm apart.
fn reference(anchors: &[Triple], width: f64, fitted: Option<&FittedStroke>, theta: f64) -> f64 {
    let dense = centre_points(anchors);
    let total = dense[dense.len() - 1].1;
    let axis = direction(theta);
    let across = Vec2::new(-axis.y, axis.x);
    let mut placements: Vec<[Point; 4]> = Vec::new();
    let mut last_s = f64::MIN;
    for (i, &(p, s)) in dense.iter().enumerate() {
        if s - last_s < 0.05 && i + 1 != dense.len() {
            continue;
        }
        last_s = s;
        let multiplier = fitted
            .and_then(|f| f.profile.as_ref())
            .and_then(|profile| profile.sample((s / total).clamp(0.0, 1.0)))
            .unwrap_or(1.0);
        let w = width * multiplier;
        let (a, c) = (w / 2.0, w * NIB_THICKNESS / 2.0);
        let at = |sa: f64, sc: f64| add(add(p, axis, sa * a), across, sc * c);
        placements.push([at(1.0, 1.0), at(-1.0, 1.0), at(-1.0, -1.0), at(1.0, -1.0)]);
    }
    let hulls: Vec<Vec<Triple>> = placements
        .windows(2)
        .map(|pair| {
            let points: Vec<Point> = pair.iter().flatten().copied().collect();
            hull(points)
                .into_iter()
                .map(|p| (p, Vec2::ZERO, Vec2::ZERO))
                .collect()
        })
        .collect();
    let outlines: Vec<[Outline<'_>; 1]> = hulls.iter().map(|h| [Outline::new(h, true)]).collect();
    let operands: Vec<&[Outline<'_>]> = outlines.iter().map(<[Outline<'_>; 1]>::as_slice).collect();
    let union = boolean(BooleanOp::Union, &operands, Tolerance::from_mm(0.004)).unwrap();
    union
        .outlines()
        .iter()
        .map(|p| signed_area_mm2(p))
        .sum::<f64>()
        .abs()
}

fn straight(phi: f64, length: f64) -> Vec<Triple> {
    let d = direction(phi);
    vec![
        (Point::new(0.0, 0.0), Vec2::ZERO, Vec2::ZERO),
        (
            Point::new(d.x * length, d.y * length),
            Vec2::ZERO,
            Vec2::ZERO,
        ),
    ]
}

/// A wave 100 mm long, sampled every 0.5 mm, its width rising from `min` to `max` (or constant
/// at `max` when they are equal), fitted as the Pencil fits.
fn wave(min: f64, max: f64) -> FittedStroke {
    let samples: Vec<StrokeSample> = (0..=200)
        .map(|i| {
            let x = f64::from(i) * 0.5;
            let p = 0.1 + 0.8 * x / 100.0;
            StrokeSample {
                point: Point::new(x, 10.0 * libm::sin(x * std::f64::consts::TAU / 50.0)),
                width: Length::from_mm(min + (max - min) * p),
            }
        })
        .collect();
    let tolerance = (min != max).then(|| Length::from_mm(0.025 * (max - min)));
    fit_stroke(&samples, Length::from_mm(0.4), tolerance).unwrap()
}

#[test]
fn c2_a_straight_stroke_is_as_thick_as_the_nib_across_its_direction() {
    // (theta, phi, expected thickness) for W = 2 mm.
    for (theta, phi, expected) in [
        (0.0, 0.0, 0.3),
        (90.0, 0.0, 2.0),
        (45.0, 45.0, 0.3),
        (45.0, 135.0, 2.0),
        (45.0, 0.0, 1.626),
    ] {
        let result = sweep(&straight(phi, 100.0), 2.0, None, theta);
        let thickness = thickness_across(&result, phi, 100.0);
        assert!(
            (thickness - expected).abs() <= 0.01,
            "theta {theta} phi {phi}: {thickness}, expected {expected}"
        );
    }
}

#[test]
fn c2_the_ends_are_the_flat_nib() {
    // Along +x with a vertical nib: the ends are the nib's straight edge, x = 0 and x = 100.
    let result = sweep(&straight(0.0, 100.0), 2.0, None, 90.0);
    let xs: Vec<f64> = result.outlines()[0].iter().map(|a| a.point.x).collect();
    let (low, high) = xs
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
    assert!((low + 0.15).abs() < 1e-6, "{low}");
    assert!((high - 100.15).abs() < 1e-6, "{high}");
    assert_eq!(
        nodes(&result),
        4,
        "a straight stroke with a nib across it is a rectangle"
    );
}

#[test]
fn c3_a_curve_without_pressure_lies_on_the_exact_sweep_within_its_node_budget() {
    let fitted = wave(2.0, 2.0);
    let result = sweep(&fitted.anchors, 2.0, None, 45.0);
    let polygons = flattened(&result, 64);
    let (got, exact, outline) = (
        area(&polygons),
        reference(&fitted.anchors, 2.0, None, 45.0),
        perimeter(&polygons),
    );
    assert!(
        (got - exact).abs() <= TOLERANCE_MM * outline,
        "area {got} against {exact}, outline {outline}"
    );
    assert!(
        nodes(&result) as f64 <= outline / 2.0,
        "{} nodes on {outline} mm",
        nodes(&result)
    );
}

#[test]
fn c3_a_curve_with_pressure_lies_on_the_exact_sweep() {
    let fitted = wave(0.2, 2.0);
    let width = fitted.width.as_mm();
    for theta in ANGLES {
        let result = sweep(&fitted.anchors, width, Some(&fitted), theta);
        let polygons = flattened(&result, 64);
        let exact = reference(&fitted.anchors, width, Some(&fitted), theta);
        let (got, outline) = (area(&polygons), perimeter(&polygons));
        assert!(
            (got - exact).abs() <= TOLERANCE_MM * outline,
            "theta {theta}: area {got} against {exact}, outline {outline}"
        );
    }
}

#[test]
fn c3_with_pressure_the_refitted_outline_keeps_one_node_per_two_mm() {
    // The kernel writes some rings with pressure as polylines or dense pieces (measured
    // 2026-11-29 on this wave: theta 45 443 nodes, 90 280, 135 435); the outline brushes refit
    // them (`refit_outlines`, `tests/outline_refit.rs` for accuracy and crossings).
    let fitted = wave(0.2, 2.0);
    let mut over = Vec::new();
    for theta in ANGLES {
        let result = sweep(&fitted.anchors, fitted.width.as_mm(), Some(&fitted), theta);
        let outline = perimeter(&flattened(&result, 64));
        let count: usize = refit_outlines(result.outlines(), REFIT_TOLERANCE)
            .iter()
            .map(Vec::len)
            .sum();
        if count as f64 > outline / 2.0 {
            over.push(format!(
                "theta {theta}: {count} nodes on {outline:.0} mm ({:.2} mm per node)",
                outline / count as f64
            ));
        }
    }
    assert!(over.is_empty(), "{over:#?}");
}

#[test]
fn c3_two_runs_are_identical() {
    let fitted = wave(0.2, 2.0);
    let a = sweep(&fitted.anchors, fitted.width.as_mm(), Some(&fitted), 30.0);
    let b = sweep(&fitted.anchors, fitted.width.as_mm(), Some(&fitted), 30.0);
    assert_eq!(a.outlines(), b.outlines());
}

/// A figure eight of two 60 mm lobes, fitted from samples about 0.5 mm apart, its ends running
/// past the crossing.
fn figure_eight() -> FittedStroke {
    let samples: Vec<StrokeSample> = (0..=1200)
        .map(|i| {
            let t = -0.1 + (std::f64::consts::TAU + 0.2) * f64::from(i) / 1200.0;
            StrokeSample {
                point: Point::new(60.0 * libm::sin(t), 25.0 * libm::sin(2.0 * t)),
                width: Length::from_mm(2.0),
            }
        })
        .collect();
    fit_stroke(&samples, Length::from_mm(0.2), None).unwrap()
}

#[test]
fn c7_a_figure_eight_is_one_outline_set_with_the_area_of_the_sweep_and_two_holes() {
    let fitted = figure_eight();
    let result = sweep(&fitted.anchors, 2.0, None, 45.0);
    let polygons = flattened(&result, 64);
    let holes = polygons.iter().filter(|p| signed_area_mm2(p) < 0.0).count();
    let outer = polygons.len() - holes;
    assert_eq!(
        (outer, holes),
        (1, 2),
        "one outline around both lobes, a hole in each"
    );
    let (got, exact, outline) = (
        area(&polygons),
        reference(&fitted.anchors, 2.0, None, 45.0),
        perimeter(&polygons),
    );
    assert!(
        (got - exact).abs() <= TOLERANCE_MM * outline,
        "area {got} against {exact}, outline {outline}"
    );
}

#[test]
fn a_retraced_stroke_is_one_outline() {
    let anchors = vec![
        (Point::new(0.0, 0.0), Vec2::ZERO, Vec2::ZERO),
        (Point::new(50.0, 0.0), Vec2::ZERO, Vec2::ZERO),
        (Point::new(20.0, 0.0), Vec2::ZERO, Vec2::ZERO),
    ];
    let result = sweep(&anchors, 2.0, None, 60.0);
    assert_eq!(result.outlines().len(), 1);
}

#[test]
fn refusals() {
    let closed = straight(0.0, 10.0);
    let err = nib_sweep_outline(
        Outline::new(&closed, true),
        Length::from_mm(2.0),
        None,
        degrees(0.0),
        Tolerance::from_mm(TOLERANCE_MM),
    );
    assert_eq!(err.unwrap_err(), NibSweepError::Closed);
    let point = vec![(Point::new(1.0, 1.0), Vec2::ZERO, Vec2::ZERO); 2];
    let err = nib_sweep_outline(
        Outline::new(&point, false),
        Length::from_mm(2.0),
        None,
        degrees(0.0),
        Tolerance::from_mm(TOLERANCE_MM),
    );
    assert_eq!(err.unwrap_err(), NibSweepError::ZeroLength);
}
