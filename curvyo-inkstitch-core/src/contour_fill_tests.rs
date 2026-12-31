// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Tests of the ported contour fill; see `NOTICE.md`.

//! Tests of the contour fill port (`specs/0160-embroidery` criteria 70, 71), in mm.

use std::f64::consts::TAU;

use super::*;

fn square(x: f64, y: f64, side: f64) -> Vec<Point> {
    vec![
        Point::new(x, y),
        Point::new(x + side, y),
        Point::new(x + side, y + side),
        Point::new(x, y + side),
    ]
}

fn circle(centre: Point, radius: f64, n: u32) -> Vec<Point> {
    (0..n)
        .map(|i| {
            let a = TAU * f64::from(i) / f64::from(n);
            Point::new(
                centre.x + radius * libm::cos(a),
                centre.y + radius * libm::sin(a),
            )
        })
        .collect()
}

fn numbers(spacing: f64, strategy: ContourStrategy) -> ContourFill {
    ContourFill {
        row_spacing: Mm::new(spacing).unwrap(),
        stitch_length: Mm::new(2.5).unwrap(),
        strategy,
        join: Join::Round,
        clockwise: true,
    }
}

/// The distance from `p` to the square ring of `side` centred on (20, 20).
fn to_square(p: Point, side: f64) -> f64 {
    let h = side / 2.0;
    let (dx, dy) = ((p.x - 20.0).abs(), (p.y - 20.0).abs());
    if dx <= h && dy <= h {
        (h - dx).min(h - dy)
    } else {
        Point::new(dx.max(h), dy.max(h))
            .distance(Point::new(dx.min(h).max(h.min(dx)), dy.min(h)))
            .min(Point::new(dx, dy).distance(Point::new(dx.min(h), dy.min(h))))
    }
}

#[test]
fn inner_to_outer_sews_twenty_square_rings_as_one_run() {
    let runs = contour_fill(
        &[square(0.0, 0.0, 40.0)],
        &numbers(1.0, ContourStrategy::InnerToOuter),
    );
    assert_eq!(runs.len(), 1, "one block");
    let run = &runs[0];
    let sides: Vec<f64> = (0..20).map(|k| 40.0 - 2.0 * f64::from(k)).collect();
    // Every needle point lies on a ring, except on upstream's entry line: the run starts at the
    // outline's point nearest the page origin, the corner (0, 0), and descends from corner to
    // corner to the innermost ring in one straight line (`plan.md`, deviations).
    for p in run {
        let nearest = sides
            .iter()
            .map(|&s| to_square(*p, s))
            .fold(f64::MAX, f64::min);
        let on_entry_line = (p.x - p.y).abs() < 1e-6;
        assert!(
            nearest <= 0.1 || on_entry_line,
            "{p:?} is {nearest} from a ring"
        );
    }
    for s in &sides {
        assert!(
            run.iter().any(|p| to_square(*p, *s) < 0.01),
            "ring {s} is sewn"
        );
    }
    for w in run.windows(2) {
        assert!(
            w[0].distance(w[1]) <= 2.5 + 1e-5,
            "{:?} {}",
            w,
            w[0].distance(w[1])
        );
    }
}

#[test]
fn a_single_spiral_falls_by_the_row_spacing_each_turn() {
    let centre = Point::new(30.0, 30.0);
    let runs = contour_fill(
        &[circle(centre, 20.0, 256)],
        &numbers(1.0, ContourStrategy::SingleSpiral),
    );
    assert_eq!(runs.len(), 1);
    let run = &runs[0];
    // Unwrapped angle and radius of every needle point.
    let mut turned = Vec::new();
    let mut total = 0.0;
    let mut last: Option<f64> = None;
    for p in run {
        let a = libm::atan2(p.y - centre.y, p.x - centre.x);
        if let Some(l) = last {
            let mut d = a - l;
            if d > TAU / 2.0 {
                d -= TAU;
            } else if d < -TAU / 2.0 {
                d += TAU;
            }
            total += d;
        }
        last = Some(a);
        turned.push((total.abs(), p.distance(centre)));
    }
    let mut checked = 0;
    for &(a, r) in &turned {
        if r < 3.0 {
            continue;
        }
        let Some(w) = turned
            .windows(2)
            .find(|w| w[0].0 <= a + TAU && w[1].0 > a + TAU)
        else {
            continue;
        };
        let t = (a + TAU - w[0].0) / (w[1].0 - w[0].0);
        let r_next = w[0].1 + (w[1].1 - w[0].1) * t;
        if r_next < 3.0 {
            continue;
        }
        assert!((r - r_next - 1.0).abs() < 0.05, "{r} then {r_next}");
        checked += 1;
    }
    assert!(checked > 100);
}

#[test]
fn a_hole_stays_empty_and_is_ringed_by_circles() {
    let centre = Point::new(25.0, 25.0);
    let mut hole = circle(centre, 10.0, 256);
    hole.reverse();
    let runs = contour_fill(
        &[square(0.0, 0.0, 50.0), hole],
        &numbers(1.0, ContourStrategy::InnerToOuter),
    );
    assert_ne!(runs.len(), 0);
    let mut near_hole = 0;
    // The points off the circles: upstream's entry line, one straight ray from the outermost
    // hole ring down to the hole (`plan.md`, deviations).
    let mut off_ring: Vec<f64> = Vec::new();
    for p in runs.iter().flatten() {
        let r = p.distance(centre);
        assert!(r >= 10.0 - 0.1, "{p:?} inside the hole");
        if r < 17.4 {
            if (r - r.round()).abs() < 0.1 {
                near_hole += 1;
            } else {
                off_ring.push(libm::atan2(p.y - centre.y, p.x - centre.x));
            }
        }
    }
    assert!(near_hole > 50);
    let spread = off_ring.iter().fold(f64::MIN, |a, &b| a.max(b))
        - off_ring.iter().fold(f64::MAX, |a, &b| a.min(b));
    assert!(
        off_ring.len() < 8 && (off_ring.is_empty() || spread < 0.1),
        "{off_ring:?}"
    );
}

#[test]
fn the_rings_follow_the_clockwise_switch() {
    let ring = |clockwise: bool| {
        let c = ContourFill {
            clockwise,
            ..numbers(1.0, ContourStrategy::SingleSpiral)
        };
        contour_fill(&[square(0.0, 0.0, 40.0)], &c).remove(0)
    };
    assert!(double_area(&ring(true)[..40]) > 0.0);
    assert!(double_area(&ring(false)[..40]) < 0.0);
}

#[test]
fn the_double_spiral_goes_in_and_out_again() {
    let runs = contour_fill(
        &[square(0.0, 0.0, 40.0)],
        &numbers(1.0, ContourStrategy::DoubleSpiral),
    );
    let run = &runs[0];
    let centre = Point::new(20.0, 20.0);
    let first = run[0].distance(centre);
    let last = run[run.len() - 1].distance(centre);
    assert!(first > 15.0 && last > 15.0, "{first} {last}");
}
