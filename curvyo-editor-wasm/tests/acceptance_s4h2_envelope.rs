//! Acceptance tests of `specs/s4h2-select-lasso-area/` criteria 20 to 24 (the outer envelope,
//! amended 2026-12-07 after the customer's spiral photo) at the `Session`: the Select lasso takes
//! what its envelope holds, holes of overlapping loops included, and the answer does not depend
//! on where the line started. Millimetres; the gesture hovers through the vertices.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::many_single_char_names,
    missing_docs
)]

use curvyo_document_core::{Document, Length, NodeId, Point, RectBounds, pack};
use curvyo_editor_wasm::{Session, Tool};

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn rect(d: &Document, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    d.create_rect(RectBounds {
        origin: pt(x, y),
        width: Length::from_mm(w),
        height: Length::from_mm(h),
    })
}

fn open(d: &Document) -> Session {
    let mut s = Session::open(2, &pack(d, "0.1.0").unwrap()).unwrap();
    s.resize_viewport(1400.0, 1000.0);
    s.set_tool(Tool::Select);
    s
}

/// Alt held throughout: press at the first vertex, hover through the rest. The pointer stays
/// down at the last vertex.
fn drag(s: &mut Session, line: &[Point]) {
    s.modifiers_changed(false, false, true);
    s.pointer_hover(line[0], false, false);
    s.pointer_down(line[0], false);
    for &p in &line[1..] {
        s.pointer_hover(p, false, false);
    }
}

fn legend(s: &Session) -> String {
    s.live_readout().map(|r| r.text).unwrap_or_default()
}

fn release(s: &mut Session, line: &[Point]) {
    s.pointer_up(*line.last().unwrap(), false, false);
    s.modifiers_changed(false, false, false);
}

fn sel(s: &Session) -> Vec<String> {
    let mut v: Vec<String> = s
        .style_scope()
        .ids
        .iter()
        .map(|id| format!("{id:?}"))
        .collect();
    v.sort();
    v
}

fn ids(list: &[NodeId]) -> Vec<String> {
    let mut v: Vec<String> = list.iter().map(|id| format!("{id:?}")).collect();
    v.sort();
    v
}

fn lasso(d: &Document, line: &[Point]) -> (Vec<String>, String) {
    let mut s = open(d);
    drag(&mut s, line);
    let text = legend(&s);
    release(&mut s, line);
    (sel(&s), text)
}

/// Three loops of growing radius round the origin, from (10, 0) out to (40, 0), then back near
/// the press: the loops overlap the ground of the last.
fn spiral() -> Vec<Point> {
    let mut line: Vec<Point> = (0..=600)
        .map(|i| {
            let t = f64::from(i) / 600.0;
            let a = 3.0 * std::f64::consts::TAU * t;
            let r = 10.0 + 30.0 * t;
            pt(r * libm::cos(a), r * libm::sin(a))
        })
        .collect();
    line.push(pt(10.0, 0.5));
    line
}

fn circle(r: f64, steps: u32) -> Vec<Point> {
    (0..steps)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / f64::from(steps);
            pt(r * libm::cos(a), r * libm::sin(a))
        })
        .collect()
}

/// Criterion 20: a square in the gap between two loops, clear of the line, is selected, the
/// legend says `1 object`; one beyond the last loop is not.
#[test]
fn c20_a_square_in_the_gap_of_a_three_loop_spiral_is_selected() {
    let d = Document::new(1);
    // The loops cross the negative x axis at about -15, -25 and -35.
    let gap = rect(&d, -33.0, -2.0, 4.0, 4.0);
    let _beyond = rect(&d, 60.0, -2.0, 4.0, 4.0);
    let (selected, text) = lasso(&d, &spiral());
    assert_eq!(selected, ids(&[gap]));
    assert_eq!(text, "1 object \u{b7} Replace");
}

/// Criterion 21: the donut path takes the square in the middle of the inner circle, not one
/// outside the outer contour.
#[test]
fn c21_a_donut_path_takes_the_middle() {
    let d = Document::new(1);
    let middle = rect(&d, -2.0, -2.0, 4.0, 4.0);
    let _outside = rect(&d, 50.0, -2.0, 4.0, 4.0);
    let mut line = circle(30.0, 120);
    line.extend(circle(10.0, 60));
    let (selected, _) = lasso(&d, &line);
    assert_eq!(selected, ids(&[middle]));
}

/// Criterion 22: a figure-eight takes both loops; an object within 0.001 mm of the line near the
/// crossing is taken by crossing, one in a top gap is not.
#[test]
fn c22_a_figure_eight_takes_both_loops_and_the_line_neighbourhood() {
    let d = Document::new(1);
    let left = rect(&d, 2.0, 18.5, 3.0, 3.0);
    let right = rect(&d, 35.0, 18.5, 3.0, 3.0);
    // Lies in the top gap, outside the envelope; its corner (10.0005, 10) is 0.00035 mm from the
    // diagonal y = x, so it is taken by crossing alone.
    let near = rect(&d, 10.0005, 3.0, 7.0, 7.0);
    let _top = rect(&d, 24.0, 3.0, 3.0, 3.0);
    let eight = [pt(0.0, 0.0), pt(40.0, 40.0), pt(40.0, 0.0), pt(0.0, 40.0)];
    let (selected, _) = lasso(&d, &eight);
    assert_eq!(selected, ids(&[left, right, near]));
}

/// Criterion 23: the lasso ends 60 mm from its start; the closing line is a side of the shape.
#[test]
fn c23_the_closing_line_is_the_last_side() {
    let d = Document::new(1);
    let crossed_by_the_closing_line = rect(&d, 28.0, 17.0, 4.0, 4.0);
    let inside = rect(&d, 5.0, 30.0, 4.0, 4.0);
    let _beyond = rect(&d, 40.0, 5.0, 4.0, 4.0);
    let line = [pt(0.0, 0.0), pt(0.0, 40.0), pt(60.0, 40.0)];
    let (selected, text) = lasso(&d, &line);
    assert_eq!(selected, ids(&[crossed_by_the_closing_line, inside]));
    assert_eq!(text, "2 objects \u{b7} Replace");
}

/// Criterion 24: the same points twice, and the same closed shape from other start vertices,
/// give the same selection and the same legend count.
#[test]
fn c24_the_start_point_and_a_second_run_change_nothing() {
    let d = Document::new(1);
    let _a = rect(&d, -33.0, -2.0, 4.0, 4.0);
    let _b = rect(&d, -2.0, -2.0, 4.0, 4.0);
    let _c = rect(&d, 60.0, -2.0, 4.0, 4.0);
    // A closed shape (the first point repeated at the end), so a rotated start is the same line.
    let mut ring = spiral();
    ring.pop();
    ring.push(ring[0]);
    let base = lasso(&d, &ring);
    assert_eq!(base, lasso(&d, &ring), "the same list twice");
    for shift in [1_usize, 97, 300] {
        let mut open_ring = ring.clone();
        open_ring.pop();
        open_ring.rotate_left(shift);
        open_ring.push(open_ring[0]);
        assert_eq!(base, lasso(&d, &open_ring), "start vertex {shift}");
    }
    assert_eq!(base.0.len(), 2, "gap square and middle");
}
