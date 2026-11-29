//! The baseline and H fit on synthetic strokes (`specs/0158-pen-display` slice 6 criteria 5, 10).

use super::*;

/// A down-up letter like "u" from `x` over `width`, from `bottom - height` down to `bottom`.
fn cup(x: f64, bottom: f64, width: f64, height: f64) -> Vec<Point> {
    vec![
        Point::new(x, bottom - height),
        Point::new(x + width * 0.5, bottom),
        Point::new(x + width, bottom - height),
    ]
}

/// A "g": a cup on the baseline, then a descender `depth` below it.
fn g(x: f64, bottom: f64, width: f64, height: f64, depth: f64) -> Vec<Point> {
    let mut s = cup(x, bottom, width, height);
    s.push(Point::new(x + width, bottom + depth));
    s.push(Point::new(x, bottom + depth * 0.6));
    s
}

/// A "j": only a descender from the x-height.
fn j(x: f64, bottom: f64, height: f64, depth: f64) -> Vec<Point> {
    vec![
        Point::new(x, bottom - height),
        Point::new(x, bottom + depth),
        Point::new(x - 1.0, bottom + depth * 0.7),
    ]
}

fn scale(strokes: &[Vec<Point>]) -> f64 {
    median_height(strokes.iter().map(|s| height_of(s)))
}

fn all(strokes: &[Vec<Point>]) -> Vec<usize> {
    (0..strokes.len()).collect()
}

#[test]
fn the_anchor_is_the_highest_strong_bottom_of_a_stroke() {
    let a = anchor(&g(0.0, 20.0, 4.0, 3.0, 4.0), 0.5).unwrap();
    assert!((a.y - 20.0).abs() < 1e-9, "{a:?}");
    let a = anchor(&j(0.0, 20.0, 3.0, 4.0), 0.5).unwrap();
    assert!((a.y - 24.0).abs() < 1e-9, "{a:?}");
    let bar = vec![Point::new(0.0, 10.0), Point::new(5.0, 10.1)];
    assert!(anchor(&bar, 0.5).is_none());
}

#[test]
fn descenders_do_not_move_the_baseline_even_when_most_letters_have_one() {
    // "gjgjg": three g, two j, all with deep descenders.
    let strokes = vec![
        g(0.0, 20.0, 4.0, 3.0, 4.0),
        j(6.0, 20.0, 3.0, 4.0),
        g(8.0, 20.0, 4.0, 3.0, 4.0),
        j(14.0, 20.0, 3.0, 4.0),
        g(16.0, 20.0, 4.0, 3.0, 4.0),
    ];
    let f = fit(&strokes, &all(&strokes), scale(&strokes));
    assert!((f.baseline.y_at(0.0) - 20.0).abs() < 0.05, "{f:?}");
    assert!((f.h - 3.0).abs() < 0.05, "{f:?}");
}

#[test]
fn h_is_the_cap_height_above_the_baseline_not_the_stroke_heights() {
    // A capital whose stroke dives 4 below the baseline (a script G) and three x-height cups.
    let mut big = cup(0.0, 20.0, 5.0, 6.0);
    big.push(Point::new(5.0, 24.0));
    let strokes = vec![
        big,
        cup(6.0, 20.0, 3.0, 3.0),
        cup(10.0, 20.0, 3.0, 3.0),
        cup(14.0, 20.0, 3.0, 3.0),
    ];
    let f = fit(&strokes, &all(&strokes), scale(&strokes));
    assert!((f.baseline.y_at(0.0) - 20.0).abs() < 0.05, "{f:?}");
    assert!((f.h - 6.0).abs() < 0.05, "{f:?}");
}

#[test]
fn a_single_short_letter_stays_level() {
    let strokes = vec![
        vec![Point::new(0.0, 14.0), Point::new(0.0, 20.0)],
        vec![Point::new(4.0, 14.0), Point::new(4.0, 21.0)],
    ];
    let f = fit(&strokes, &all(&strokes), scale(&strokes));
    assert!(f.baseline.angle.as_radians().abs() < 1e-9, "{f:?}");
}
