//! The recogniser's kind guards (`specs/0158-pen-display` slice 5 criteria 4 to 7, fix round
//! after the tester's labelled set): no wrong kind from a sparse ellipse, a parallelogram, a
//! stadium or an egg; regular polygons of 3 to 6 corners only; no hole near the axis snap or the
//! square snap; ellipses from the circle snap up to 4:1.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    missing_docs
)]

#[path = "stroke_shapes_kinds/wrong_strokes.rs"]
mod wrong_strokes;

use curvyo_document_core::Point;
use curvyo_geometry_core::{DrawnShape, recognise_stroke};

fn points(pts: &[(f64, f64)]) -> Vec<Point> {
    pts.iter().map(|&(x, y)| Point::new(x, y)).collect()
}

fn kind(pts: &[Point]) -> String {
    match recognise_stroke(pts) {
        None => "path".into(),
        Some(DrawnShape::Polygon { points, .. }) => format!("polygon{points}"),
        Some(shape) => shape.kind_name().into(),
    }
}

/// `corners` (closed) walked every `step` mm, the start repeated at the end.
fn walked(corners: &[(f64, f64)], step: f64) -> Vec<Point> {
    let mut out = Vec::new();
    for i in 0..corners.len() {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        let length = libm::hypot(b.0 - a.0, b.1 - a.1);
        let n = (length / step).ceil().max(1.0) as usize;
        for k in 0..n {
            let t = k as f64 / n as f64;
            out.push(Point::new(a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)));
        }
    }
    out.push(out[0]);
    out
}

fn turned(p: (f64, f64), degrees: f64) -> (f64, f64) {
    let (sin, cos) = libm::sincos(degrees * (core::f64::consts::PI / 180.0));
    (100.0 + p.0 * cos - p.1 * sin, 100.0 + p.0 * sin + p.1 * cos)
}

fn rect(w: f64, h: f64, degrees: f64) -> Vec<Point> {
    let corners: Vec<(f64, f64)> = [(-w, -h), (w, -h), (w, h), (-w, h)]
        .iter()
        .map(|&(x, y)| turned((x / 2.0, y / 2.0), degrees))
        .collect();
    walked(&corners, 1.0)
}

fn regular(n: usize, r: f64) -> Vec<Point> {
    let corners: Vec<(f64, f64)> = (0..n)
        .map(|k| {
            let a = (-90.0 + 360.0 * k as f64 / n as f64) * (core::f64::consts::PI / 180.0);
            (100.0 + r * libm::cos(a), 100.0 + r * libm::sin(a))
        })
        .collect();
    walked(&corners, 1.0)
}

fn ellipse(ratio: f64, degrees: f64) -> Vec<Point> {
    (0..=180)
        .map(|k| {
            let a = (2.0 * f64::from(k)) * (core::f64::consts::PI / 180.0);
            let (x, y) = turned((40.0 * libm::cos(a), 40.0 / ratio * libm::sin(a)), degrees);
            Point::new(x, y)
        })
        .collect()
}

#[test]
fn the_tester_strokes_never_become_a_wrong_kind() {
    use wrong_strokes::*;
    let sparse = kind(&points(WRONG_ELLIPSE_2_LOW_32));
    assert!(
        sparse == "path" || sparse == "ellipse",
        "an ellipse of 8 samples: {sparse}"
    );
    for (name, stroke) in [
        ("parallelogram", WRONG_PARALLELOGRAM_HAND_5),
        ("stadium", WRONG_STADIUM_HAND_21),
        ("egg A", WRONG_EGG_MILD_9),
        ("egg B", WRONG_EGG_HAND_22),
        ("egg C", WRONG_EGG_HAND_15),
    ] {
        assert_eq!(kind(&points(stroke)), "path", "{name}");
    }
}

#[test]
fn a_parallelogram_skewed_by_ten_degrees_or_more_is_no_rectangle() {
    for skew in [10.0_f64, 14.0, 20.0, 30.0] {
        let shift = 60.0 * libm::tan(skew * (core::f64::consts::PI / 180.0));
        let stroke = walked(
            &[
                (20.0, 80.0),
                (90.0, 80.0),
                (90.0 + shift, 20.0),
                (20.0 + shift, 20.0),
            ],
            1.0,
        );
        assert_eq!(kind(&stroke), "path", "skew {skew}");
    }
}

#[test]
fn regular_polygons_have_three_to_six_corners_and_seven_or_eight_stay_paths() {
    for r in [10.0, 30.0, 60.0] {
        assert_eq!(kind(&regular(3, r)), "polygon3", "triangle r {r}");
        assert_eq!(kind(&regular(5, r)), "polygon5", "pentagon r {r}");
        assert_eq!(kind(&regular(6, r)), "polygon6", "hexagon r {r}");
        assert_eq!(kind(&regular(7, r)), "path", "heptagon r {r}");
        assert_eq!(kind(&regular(8, r)), "path", "octagon r {r}");
    }
}

#[test]
fn a_rectangle_near_the_axis_snap_is_axis_aligned_or_turned_never_neither() {
    for degrees in [
        -6.0, -5.0, -4.0, -3.0, 0.0, 3.0, 4.0, 4.9, 5.0, 5.1, 6.0, 85.0, 86.0,
    ] {
        let shape = recognise_stroke(&rect(100.0, 60.0, degrees));
        let Some(DrawnShape::Rect { rotation, .. }) = shape else {
            panic!("100 x 60 at {degrees}: {shape:?}");
        };
        let off = (degrees - 90.0 * (degrees / 90.0_f64).round()).abs();
        let turn = rotation.as_radians() * (180.0 / core::f64::consts::PI);
        let folded = (turn - 90.0 * (turn / 90.0).round()).abs();
        if (off - 5.0).abs() < 1e-6 {
            continue;
        }
        if off < 5.0 {
            assert!(folded < 1e-9, "{degrees} snaps to the axis: {turn}");
        } else {
            assert!((folded - off).abs() < 0.5, "{degrees} stays turned: {turn}");
        }
    }
}

#[test]
fn a_near_square_within_eight_percent_is_a_square_and_beyond_a_rectangle() {
    for h in [84.0, 88.0, 90.0, 91.0, 93.0, 94.0, 96.0, 98.0, 100.0] {
        let Some(DrawnShape::Rect { width, height, .. }) = recognise_stroke(&rect(100.0, h, 0.0))
        else {
            panic!("100 x {h} stays a path");
        };
        let square = (width.as_mm() - height.as_mm()).abs() < 1e-9;
        assert_eq!(square, (100.0 - h) / 100.0 <= 0.08, "100 x {h}");
    }
}

#[test]
fn an_exact_ellipse_is_a_circle_within_eight_percent_and_an_ellipse_up_to_four_to_one() {
    for ratio in [1.0, 1.05, 1.08] {
        for degrees in [0.0, 20.0, 45.0, 70.0] {
            assert_eq!(
                kind(&ellipse(ratio, degrees)),
                "circle",
                "{ratio}:1 at {degrees}"
            );
        }
    }
    for ratio in [1.1, 1.2, 1.3, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0] {
        for degrees in [0.0, 20.0, 45.0, 70.0] {
            assert_eq!(
                kind(&ellipse(ratio, degrees)),
                "ellipse",
                "{ratio}:1 at {degrees}"
            );
        }
    }
}
