//! CPU budget of the shape recogniser (`specs/0158-pen-display` slice 5 criterion 11, ADR 0095
//! amendment H1), thread CPU time: a stroke of 2000 tips costs at most 20 ms in a release build,
//! for every kind and for a stroke that stays a path, with the pen samples' times (4 ms apart, an
//! octagon slowing into its corners)
//! (`cargo nextest run --release --profile nightly -p curvyo-editor-wasm --test budget -E 'test(/^shape_recognise_cpu_time::/)'`).
//! Debug builds get twelve times the budget, as the other budget tests do.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    missing_docs
)]

mod cpu_time;

use std::f64::consts::{PI, TAU};
use std::time::Duration;

use cpu_time::cpu_time_of;
use curvyo_document_core::Point;
use curvyo_geometry_core::recognise_timed_stroke;

const fn budget(native_ms: u64) -> Duration {
    Duration::from_millis(if cfg!(debug_assertions) {
        12 * native_ms
    } else {
        native_ms
    })
}

const TIPS: usize = 2000;

/// `TIPS` tips along `f` over t in [0, 1], with a small wobble.
fn tips(f: impl Fn(f64) -> Point) -> Vec<Point> {
    (0..TIPS)
        .map(|i| {
            let t = i as f64 / (TIPS - 1) as f64;
            let p = f(t);
            let w = 0.4 * libm::sin(TAU * 7.3 * t);
            Point::new(p.x + w, p.y - w)
        })
        .collect()
}

/// Times 4 ms apart, slowed to a fifth within 3 % of the run of each of `corners` corners.
fn times(corners: usize) -> Vec<f64> {
    let mut t = 0.0;
    (0..TIPS)
        .map(|i| {
            let along = i as f64 / (TIPS - 1) as f64 * corners.max(1) as f64;
            let near = (along - along.round()).abs();
            let at = t;
            t += if corners > 0 && near < 0.03 {
                20.0
            } else {
                4.0
            };
            at
        })
        .collect()
}

fn polygon_at(vertices: &[(f64, f64)], t: f64) -> Point {
    let n = vertices.len();
    let s = t * n as f64;
    let i = (s.floor() as usize).min(n - 1);
    let f = s - i as f64;
    let (a, b) = (vertices[i], vertices[(i + 1) % n]);
    Point::new(a.0 + f * (b.0 - a.0), a.1 + f * (b.1 - a.1))
}

#[test]
fn criterion_11_a_stroke_of_2000_tips_costs_at_most_20_ms() {
    let star: Vec<(f64, f64)> = (0..10)
        .map(|k| {
            let a = -PI / 2.0 + PI * f64::from(k) / 5.0;
            let r = if k % 2 == 0 { 60.0 } else { 25.0 };
            (100.0 + r * libm::cos(a), 100.0 + r * libm::sin(a))
        })
        .collect();
    let octagon: Vec<(f64, f64)> = (0..8)
        .map(|k| {
            let a = -PI / 2.0 + TAU * f64::from(k) / 8.0;
            (100.0 + 60.0 * libm::cos(a), 100.0 + 60.0 * libm::sin(a))
        })
        .collect();
    let cases: Vec<(&str, Vec<Point>)> = vec![
        (
            "circle",
            tips(|t| {
                Point::new(
                    100.0 + 60.0 * libm::cos(TAU * t),
                    100.0 + 60.0 * libm::sin(TAU * t),
                )
            }),
        ),
        (
            "ellipse",
            tips(|t| {
                Point::new(
                    100.0 + 80.0 * libm::cos(TAU * t),
                    100.0 + 40.0 * libm::sin(TAU * t),
                )
            }),
        ),
        (
            "rectangle",
            tips(|t| {
                polygon_at(
                    &[(20.0, 40.0), (180.0, 40.0), (180.0, 140.0), (20.0, 140.0)],
                    t,
                )
            }),
        ),
        ("star", tips(|t| polygon_at(&star, t))),
        ("octagon", tips(|t| polygon_at(&octagon, t))),
        ("line", tips(|t| Point::new(20.0 + 160.0 * t, 50.0))),
        (
            "spiral",
            tips(|t| {
                let a = TAU * 3.0 * t;
                Point::new(
                    100.0 + (5.0 + 60.0 * t) * libm::cos(a),
                    100.0 + (5.0 + 60.0 * t) * libm::sin(a),
                )
            }),
        ),
    ];
    let mut worst = Duration::ZERO;
    for (name, stroke) in &cases {
        let times = times(if *name == "octagon" { 8 } else { 0 });
        let (shape, cost) = cpu_time_of(|| recognise_timed_stroke(stroke, &times));
        eprintln!("{name}: {cost:?} -> {:?}", shape.map(|s| s.kind_name()));
        worst = worst.max(cost);
    }
    assert!(worst <= budget(20), "worst {worst:?}");
}
