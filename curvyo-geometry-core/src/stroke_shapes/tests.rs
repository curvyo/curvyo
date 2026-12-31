//! Unit tests of the recogniser's parts; the labelled set is `tests/stroke_shapes.rs`.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use super::*;

fn circle(centre: Point, r: f64, n: usize) -> Vec<Point> {
    (0..n)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            Point::new(centre.x + r * libm::cos(t), centre.y + r * libm::sin(t))
        })
        .collect()
}

#[test]
fn the_least_squares_circle_of_a_circle_is_that_circle() {
    let (c, r) = conics::circle_fit(&circle(Point::new(3.0, -2.0), 7.0, 50)).unwrap();
    assert!((c.x - 3.0).abs() < 1e-9 && (c.y + 2.0).abs() < 1e-9);
    assert!((r - 7.0).abs() < 1e-9);
}

#[test]
fn a_circle_has_no_corners_and_a_square_has_four() {
    let ring = circle(Point::new(0.0, 0.0), 30.0, 300);
    assert_eq!(
        closing::ring_corners(&ring, 4.8, 40.0, 0.7),
        Vec::<Point>::new()
    );
    let mut square = Vec::new();
    for i in 0..100 {
        let t = f64::from(i) / 100.0 * 60.0;
        square.push(Point::new(t, 0.0));
    }
    for i in 0..100 {
        square.push(Point::new(60.0, f64::from(i) / 100.0 * 60.0));
    }
    for i in 0..100 {
        square.push(Point::new(60.0 - f64::from(i) / 100.0 * 60.0, 60.0));
    }
    for i in 0..100 {
        square.push(Point::new(0.0, 60.0 - f64::from(i) / 100.0 * 60.0));
    }
    assert_eq!(closing::ring_corners(&square, 4.8, 40.0, 0.7).len(), 4);
}

#[test]
fn the_minimum_area_box_of_a_turned_rectangle_has_its_turn() {
    let (sin, cos) = libm::sincos(0.3_f64);
    let points: Vec<Point> = [(-20.0, -10.0), (20.0, -10.0), (20.0, 10.0), (-20.0, 10.0)]
        .iter()
        .map(|&(u, v)| Point::new(u * cos - v * sin + 5.0, u * sin + v * cos))
        .collect();
    let b = minimum_area_box(&points).unwrap();
    assert!((b.rotation.as_radians() - 0.3).abs() < 1e-9);
    assert!((b.width.as_mm() - 40.0).abs() < 1e-9 && (b.height.as_mm() - 20.0).abs() < 1e-9);
    assert!((b.centre.x - 5.0).abs() < 1e-9 && b.centre.y.abs() < 1e-9);
}

#[test]
fn a_closed_ring_drops_its_overshoot() {
    let mut tips = circle(Point::new(0.0, 0.0), 10.0, 100);
    tips.extend(circle(Point::new(0.0, 0.0), 10.0, 100).into_iter().take(10));
    let length = closing::path_length(&tips);
    let ring = closing::closed_ring(&tips, length).unwrap();
    assert_eq!(ring.len(), 101, "up to the tip on the start");
}
