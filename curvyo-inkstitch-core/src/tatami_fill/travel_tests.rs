use std::f64::consts::TAU;

use kurbo::Point;

use super::*;
use crate::{Angle, tatami_fill};

fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Point> {
    vec![
        Point::new(x, y),
        Point::new(x + w, y),
        Point::new(x + w, y + h),
        Point::new(x, y + h),
    ]
}

fn circle(c: Point, r: f64, n: u32) -> Vec<Point> {
    (0..n)
        .map(|k| {
            let a = TAU * f64::from(k) / f64::from(n);
            Point::new(c.x + r * libm::cos(a), c.y + r * libm::sin(a))
        })
        .collect()
}

fn numbers() -> Tatami {
    Tatami {
        angle: Angle::from_degrees(0.0).unwrap(),
        row_spacing: Mm::new(0.25).unwrap(),
        end_row_spacing: None,
        max_stitch: Mm::new(3.0).unwrap(),
        staggers: 4,
    }
}

/// The distinct row heights a list of needle points sews along (points of 2+ on one height).
fn row_heights(points: &[Point]) -> usize {
    let mut ys: Vec<f64> = points
        .windows(2)
        .filter(|w| (w[0].y - w[1].y).abs() < 1e-9 && (w[0].x - w[1].x).abs() > 0.05)
        .map(|w| w[0].y)
        .collect();
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    ys.len()
}

#[test]
fn a_square_with_a_round_hole_is_one_block_with_travel_inside_the_area() {
    // Criterion 110: one block, no jump, every needle point inside the area and none in the hole.
    let centre = Point::new(25.0, 25.0);
    let mut hole = circle(centre, 10.0, 64);
    hole.reverse();
    let rings = vec![rect(0.0, 0.0, 50.0, 50.0), hole];
    let runs = tatami_fill_travel(&rings, &numbers(), TravelEnds::default());
    assert_eq!(runs.len(), 1, "one block");
    let points = &runs[0];
    // The hole as its 64-gon: a point inside it lies nearer the centre than the polygon's
    // inradius by more than 0.1 mm.
    let inradius = 10.0 * libm::cos(std::f64::consts::PI / 64.0);
    for p in points {
        assert!(
            p.x > -0.1 && p.x < 50.1 && p.y > -0.1 && p.y < 50.1,
            "{p:?}"
        );
        assert!(p.distance(centre) > inradius - 0.1, "in the hole: {p:?}");
    }
    for w in points.windows(2) {
        assert!(w[0].distance(w[1]) <= 3.0 + 1e-6, "{w:?}");
    }
    // Every row of the Travel-off fill is sewn.
    let legacy = tatami_fill(&rings, &numbers()).concat();
    assert_eq!(row_heights(points), row_heights(&legacy));
}

#[test]
fn start_and_end_on_the_corners_are_met() {
    // Criterion 108, Travel on: Start bottom-left and End top-right of a 50 x 30 mm Tatami.
    let rings = vec![rect(0.0, 0.0, 50.0, 30.0)];
    let start = Point::new(0.0, 30.0);
    let end = Point::new(50.0, 0.0);
    let ends = TravelEnds {
        start: Some(start),
        end: Some(end),
    };
    let runs = tatami_fill_travel(&rings, &numbers(), ends);
    assert_eq!(runs.len(), 1);
    let first = runs[0][0];
    let last = *runs[0].last().unwrap();
    assert!(first.distance(start) <= 0.35, "{first:?}");
    assert!(last.distance(end) <= 0.35, "{last:?}");
}

#[test]
fn a_start_inside_the_area_is_met_within_the_travel_grid() {
    let rings = vec![rect(0.0, 0.0, 50.0, 30.0)];
    let start = Point::new(20.0, 15.0);
    let ends = TravelEnds {
        start: Some(start),
        end: None,
    };
    let runs = tatami_fill_travel(&rings, &numbers(), ends);
    assert!(runs[0][0].distance(start) <= 1.0, "{:?}", runs[0][0]);
}

#[test]
fn two_exports_of_the_same_fill_are_identical() {
    let centre = Point::new(25.0, 25.0);
    let rings = vec![rect(0.0, 0.0, 50.0, 50.0), circle(centre, 10.0, 64)];
    let a = tatami_fill_travel(&rings, &numbers(), TravelEnds::default());
    let b = tatami_fill_travel(&rings, &numbers(), TravelEnds::default());
    assert_eq!(a, b);
}
