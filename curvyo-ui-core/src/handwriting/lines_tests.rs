//! Line grouping on synthetic written strokes (`specs/0158-pen-display` slice 6 criteria 5, 10).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use super::*;

/// A letter-like stroke: a zig-zag from `x` over `width`, from `bottom` up to `bottom - height`.
fn letter(x: f64, bottom: f64, width: f64, height: f64) -> Vec<Point> {
    vec![
        Point::new(x, bottom),
        Point::new(x + width * 0.3, bottom - height),
        Point::new(x + width * 0.7, bottom - height * 0.5),
        Point::new(x + width, bottom),
    ]
}

/// A dot at `(x, y)`.
fn dot(x: f64, y: f64) -> Vec<Point> {
    vec![Point::new(x, y), Point::new(x + 0.1, y + 0.05)]
}

/// `strokes` turned by `degrees` about the origin.
fn turned(strokes: Vec<Vec<Point>>, degrees: f64) -> Vec<Vec<Point>> {
    let (s, c) = libm::sincos(degrees * (core::f64::consts::PI / 180.0));
    strokes
        .into_iter()
        .map(|st| {
            st.into_iter()
                .map(|p| Point::new(c * p.x - s * p.y, s * p.x + c * p.y))
                .collect()
        })
        .collect()
}

/// "Häuser": a capital, four x-height letters, two umlaut dots over the a and an i-like dot.
fn haeuser(base: f64) -> Vec<Vec<Point>> {
    vec![
        letter(0.0, base, 7.0, 10.0),
        letter(8.0, base, 5.0, 5.0),
        dot(9.0, base - 7.5),
        dot(11.5, base - 7.5),
        letter(14.0, base, 5.0, 5.0),
        letter(20.0, base, 5.0, 5.0),
        letter(26.0, base, 5.0, 5.0),
        letter(32.0, base, 4.0, 5.0),
        dot(33.5, base - 7.0),
    ]
}

#[test]
fn umlaut_dots_join_the_line_of_their_letter_as_marks() {
    let lines = group_lines(&haeuser(20.0));
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].marks, vec![2, 3, 8]);
    assert_eq!(lines[0].strokes.len(), 9);
    assert!((lines[0].baseline.origin.y - 20.0).abs() < 0.01);
    assert!((lines[0].h.as_mm() - 10.0).abs() < 0.01, "{:?}", lines[0].h);
}

#[test]
fn strokes_are_ordered_by_their_left_edge() {
    let mut strokes = haeuser(20.0);
    strokes.reverse();
    let lines = group_lines(&strokes);
    let xs: Vec<f64> = lines[0]
        .strokes
        .iter()
        .map(|&i| strokes[i].iter().map(|p| p.x).fold(f64::INFINITY, f64::min))
        .collect();
    assert!(xs.windows(2).all(|w| w[0] <= w[1]), "{xs:?}");
}

#[test]
fn two_lines_one_point_six_h_apart_are_two_lines_top_first() {
    let mut strokes = haeuser(36.0);
    strokes.extend(haeuser(20.0));
    let lines = group_lines(&strokes);
    assert_eq!(lines.len(), 2);
    assert!((lines[0].baseline.origin.y - 20.0).abs() < 0.01);
    assert!((lines[1].baseline.origin.y - 36.0).abs() < 0.01);
    assert!(lines[0].strokes.iter().all(|&i| i >= 9));
}

#[test]
fn a_descender_and_a_tall_letter_stay_on_one_line_and_leave_the_baseline() {
    let strokes = vec![
        letter(0.0, 20.0, 5.0, 5.0),
        letter(6.0, 24.0, 5.0, 9.0), // g: x-height plus a descender of 4
        letter(12.0, 20.0, 2.0, 10.0), // l
        letter(15.0, 20.0, 5.0, 5.0),
        letter(21.0, 20.0, 5.0, 5.0),
    ];
    let lines = group_lines(&strokes);
    assert_eq!(lines.len(), 1);
    assert!((lines[0].baseline.origin.y - 20.0).abs() < 0.01);
    assert!(lines[0].baseline.angle.as_radians().abs() < 1e-9);
}

#[test]
fn a_line_sloped_by_five_degrees_is_one_line_with_its_slope() {
    let mut flat = haeuser(0.0);
    flat.extend(haeuser(0.0).into_iter().map(|s| {
        s.into_iter()
            .map(|p| Point::new(p.x + 40.0, p.y))
            .collect::<Vec<_>>()
    }));
    let lines = group_lines(&turned(flat, 5.0));
    assert_eq!(lines.len(), 1);
    let degrees = lines[0].baseline.angle.as_radians() * (180.0 / core::f64::consts::PI);
    assert!((degrees - 5.0).abs() < 0.5, "{degrees}");
}

#[test]
fn fuss_with_a_cross_bar_is_one_line() {
    let strokes = vec![
        letter(0.0, 20.0, 1.0, 10.0),                       // F stem
        vec![Point::new(0.0, 10.0), Point::new(5.0, 10.0)], // F top bar
        vec![Point::new(0.0, 15.0), Point::new(4.0, 15.0)], // F middle bar
        letter(6.0, 20.0, 5.0, 5.0),                        // u
        letter(12.0, 20.0, 5.0, 10.5),                      // ß
    ];
    let lines = group_lines(&strokes);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].strokes.len(), 5);
    assert!((lines[0].baseline.origin.y - 20.0).abs() < 0.01);
}

#[test]
fn no_strokes_give_no_lines() {
    assert_eq!(group_lines(&[]), Vec::new());
    assert_eq!(group_lines(&[Vec::new()]), Vec::new());
}

#[test]
fn the_dots_over_a_capital_are_marks_of_its_line() {
    let strokes = vec![
        letter(0.0, 20.0, 7.0, 10.0), // U
        dot(2.0, 4.0),
        dot(5.0, 4.0),
        letter(8.0, 20.0, 5.0, 5.0),
        letter(14.0, 20.0, 5.0, 5.0),
        letter(20.0, 20.0, 5.0, 5.0),
    ];
    let lines = group_lines(&strokes);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].marks, vec![1, 2]);
}
