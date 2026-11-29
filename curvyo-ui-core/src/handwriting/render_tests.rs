//! The line raster (`specs/0158-pen-display` slice 6 criterion 6).

use curvyo_document_core::{Angle, Length, Point};

use super::*;
use crate::handwriting::baseline::Baseline;
use crate::handwriting::lines::WrittenLine;

/// A level line of H 10 mm at y 20 holding `strokes`.
fn level(strokes: &[Vec<Point>]) -> WrittenLine {
    WrittenLine {
        strokes: (0..strokes.len()).collect(),
        marks: Vec::new(),
        kept: Vec::new(),
        h: Length::from_mm(10.0),
        baseline: Baseline {
            origin: Point::new(0.0, 20.0),
            angle: Angle::from_radians(0.0),
        },
    }
}

#[test]
fn a_vertical_stroke_is_a_black_bar_on_white_from_baseline_to_cap_line() {
    let strokes = vec![vec![Point::new(0.0, 20.0), Point::new(0.0, 10.0)]];
    let grey = render_line(&level(&strokes), &strokes, 48, PEN_WIDTH).unwrap();
    assert_eq!(grey.height, 48);
    assert_eq!(grey.pixels.len(), grey.width * 48);
    // 48 rows are 17.5 mm: the baseline at row 1.25 H * 48 / 1.75 H = 34.3, the cap at 6.9.
    let column = 8; // 0.3 H in (8.2 px), where the stroke stands
    let at = |x: usize, y: usize| grey.pixels[y * grey.width + x];
    assert_eq!(at(column, 20), 0);
    assert_eq!(at(column, 2), 255);
    assert_eq!(at(column, 45), 255);
    assert_eq!(at(grey.width - 1, 20), 255);
}

#[test]
fn the_crop_does_not_depend_on_where_the_line_stands() {
    let strokes = vec![vec![
        Point::new(0.0, 20.0),
        Point::new(3.0, 10.0),
        Point::new(6.0, 20.0),
    ]];
    let moved: Vec<Vec<Point>> = strokes
        .iter()
        .map(|s| {
            s.iter()
                .map(|p| Point::new(p.x + 100.0, p.y - 50.0))
                .collect()
        })
        .collect();
    let mut line = level(&moved);
    line.baseline.origin = Point::new(100.0, -30.0);
    let a = render_line(&level(&strokes), &strokes, 48, PEN_WIDTH).unwrap();
    let b = render_line(&line, &moved, 48, PEN_WIDTH).unwrap();
    assert_eq!(a, b);
}

#[test]
fn a_long_line_is_squeezed_into_the_widest_crop() {
    let strokes = vec![vec![Point::new(0.0, 20.0), Point::new(2000.0, 20.0)]];
    let grey = render_line(&level(&strokes), &strokes, 48, PEN_WIDTH).unwrap();
    assert_eq!(grey.width, MAX_COLUMNS);
}

#[test]
fn a_single_point_draws_a_dot() {
    let strokes = vec![vec![Point::new(0.0, 15.0)]];
    let grey = render_line(&level(&strokes), &strokes, 48, PEN_WIDTH).unwrap();
    assert!(grey.pixels.contains(&0) || grey.pixels.iter().any(|&g| g < 128));
}
