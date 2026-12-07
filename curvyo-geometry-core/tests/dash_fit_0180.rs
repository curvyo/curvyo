//! The dash pattern fitted to an outline's corners (`specs/0180-dash-corners` criteria 2 to 10):
//! pure functions of the outline and the pattern, checked on their arc-length spans.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::cast_precision_loss
)]

use curvyo_document_core::{
    CornerRadii, DashPattern, Length, LineCap, LineJoin, Markers, Point, RectBounds, Tolerance,
    Vec2, rect_outline,
};
use curvyo_geometry_core::{
    DashPiece, DashSpan, Outline, StrokeShape, WidthPoint, WidthProfile, fitted_dash_pieces,
    fitted_dash_spans, variable_stroke_outline,
};

type Triple = (Point, Vec2, Vec2);

/// Exact arithmetic of the fit, millimetres.
const EXACT: f64 = 1e-6;
/// Criteria 7 and 12: the comparison of dash intervals.
const INTERVAL: f64 = 0.01;
/// The largest stretch of a period (criterion 9).
const MAX_STRETCH: f64 = 4.0 / 3.0;

fn corner(x: f64, y: f64) -> Triple {
    (Point::new(x, y), Vec2::ZERO, Vec2::ZERO)
}

fn pattern(lengths: &[f64]) -> DashPattern {
    DashPattern::new(lengths.to_vec()).unwrap()
}

/// The spans of `anchors` at a 1 mm stroke with a Butt cap, as `(start, end)` millimetres.
fn spans(anchors: &[Triple], closed: bool, lengths: &[f64]) -> Vec<(f64, f64)> {
    fitted_dash_spans(
        Outline::new(anchors, closed),
        &pattern(lengths),
        Length::from_mm(1.0),
        LineCap::Butt,
    )
    .unwrap()
    .iter()
    .map(|DashSpan { start, end }| (start.as_mm(), end.as_mm()))
    .collect()
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

fn assert_spans(got: &[(f64, f64)], want: &[(f64, f64)], tolerance: f64) {
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!(
            close(g.0, w.0, tolerance) && close(g.1, w.1, tolerance),
            "{g:?} vs {w:?} in {got:?}"
        );
    }
}

/// The spans of one section of `pattern 6 4` at width 1 laid from `from` with the factor `f`,
/// `lead` and `tail` the share of the first dash at its ends (corner 0.5, path end 1).
fn section(from: f64, f: f64, n: usize, lead: f64, tail: f64) -> Vec<(f64, f64)> {
    let (dash, gap) = (6.0 * f, 4.0 * f);
    let mut out = vec![(from, from + dash * lead)];
    let mut at = from + dash * lead;
    for rep in 0..n {
        at += gap;
        let share = if rep + 1 == n { tail } else { 1.0 };
        out.push((at, at + dash * share));
        at += dash * share;
    }
    out
}

/// Joins spans that touch (a dash across a corner).
fn joined(mut spans: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    for span in spans {
        match out.last_mut() {
            Some(last) if span.0 - last.1 <= EXACT => last.1 = span.1,
            _ => out.push(span),
        }
    }
    out
}

/// Criterion 2: each section takes one factor with a whole number of periods; the ratio stays.
#[test]
fn criterion_2_each_section_is_scaled_by_one_factor_keeping_the_ratio() {
    // An L: 47 mm (path start to corner) and 23 mm (corner to path end).
    let anchors = [corner(0.0, 0.0), corner(47.0, 0.0), corner(47.0, 23.0)];
    let got = spans(&anchors, false, &[6.0, 4.0]);
    // First: ends 3, n = round(44 / 10) = 4, factor 47 / 43. Second: n = 2, factor 23 / 23.
    let f1 = 47.0 / 43.0;
    let mut want = section(0.0, f1, 4, 1.0, 0.5);
    want.extend(section(47.0, 1.0, 2, 0.5, 1.0));
    assert_spans(&got, &joined(want), EXACT);
    // The factor is within 0.01 % of the exact ratio and dash to gap stays 6 to 4.
    let dash = got[1].1 - got[1].0;
    let gap = got[2].0 - got[1].1;
    assert!(close(dash / 6.0, f1, f1 * 1e-4));
    assert!(close(dash / gap, 1.5, 1e-6));
}

/// Criterion 3: one dash centred on every corner, half from each section.
#[test]
fn criterion_3_a_dash_is_centred_on_every_corner() {
    // A 63 x 41 rectangle from a corner: sides 63 (factor 1.05, n 6) and 41 (factor 1.025, n 4).
    let anchors = [
        corner(0.0, 0.0),
        corner(63.0, 0.0),
        corner(63.0, 41.0),
        corner(0.0, 41.0),
    ];
    let got = spans(&anchors, true, &[6.0, 4.0]);
    let (long, short) = (63.0 / 60.0, 41.0 / 40.0);
    for (at, before, after) in [
        (63.0, long, short),
        (104.0, short, long),
        (167.0, long, short),
    ] {
        let dash = got
            .iter()
            .find(|(a, b)| *a < at && *b > at)
            .expect("a dash across the corner");
        assert!(close(at - dash.0, 3.0 * before, EXACT), "{at}: {dash:?}");
        assert!(close(dash.1 - at, 3.0 * after, EXACT), "{at}: {dash:?}");
    }
    // The start node is a corner as well: its dash is the last and the first span.
    assert!(close(got[0].0, 0.0, EXACT) && close(got[0].1, 3.0 * long, EXACT));
    let last = got.last().unwrap();
    assert!(close(last.0, 208.0 - 3.0 * short, EXACT) && close(last.1, 208.0, EXACT));
}

/// Criterion 4: a closed path's start at a smooth point is no corner; a circle is one section that
/// ends in a gap at the start.
#[test]
fn criterion_4_a_smooth_start_is_no_corner_and_a_circle_ends_in_a_gap() {
    let from_corner = [
        corner(0.0, 0.0),
        corner(63.0, 0.0),
        corner(63.0, 41.0),
        corner(0.0, 41.0),
    ];
    let from_middle = [
        corner(31.5, 0.0),
        corner(63.0, 0.0),
        corner(63.0, 41.0),
        corner(0.0, 41.0),
        corner(0.0, 0.0),
    ];
    let total = 208.0;
    let shifted = joined(
        spans(&from_corner, true, &[6.0, 4.0])
            .into_iter()
            .flat_map(|(a, b)| {
                let (a, b) = (a - 31.5, b - 31.5);
                if a < 0.0 && b <= 0.0 {
                    vec![(a + total, b + total)]
                } else if a < 0.0 {
                    vec![(a + total, total), (0.0, b)]
                } else {
                    vec![(a, b)]
                }
            })
            .collect(),
    );
    assert_spans(&spans(&from_middle, true, &[6.0, 4.0]), &shifted, EXACT);

    let circle = circle(20.0, false);
    let length = outline_length(&circle, true);
    let got = spans(&circle, true, &[6.0, 4.0]);
    let n = (length / 10.0).round();
    let f = length / (n * 10.0);
    assert_eq!(got.len() as f64, n);
    assert!(close(got[0].0, 0.0, EXACT));
    let last = got.last().unwrap();
    assert!(
        close(length - last.1, 4.0 * f, EXACT),
        "ends in a whole gap"
    );
}

/// The exact length of the outline through `anchors`.
fn outline_length(anchors: &[Triple], closed: bool) -> f64 {
    use kurbo::ParamCurveArclen;
    let count = if closed {
        anchors.len()
    } else {
        anchors.len() - 1
    };
    (0..count)
        .map(|i| {
            let (p0, _, out) = anchors[i];
            let (p3, hin, _) = anchors[(i + 1) % anchors.len()];
            kurbo::CubicBez::new(
                kurbo_point(p0),
                kurbo_point(p0.translated(out)),
                kurbo_point(p3.translated(hin)),
                kurbo_point(p3),
            )
            .arclen(1e-9)
        })
        .sum()
}

/// A circle of `radius` from four cubic quarter arcs (the start node repeated at the end when
/// `repeat_start`).
fn circle(radius: f64, repeat_start: bool) -> Vec<Triple> {
    const KAPPA: f64 = 0.552_284_749_830_793_4;
    let k = KAPPA * radius;
    let mut anchors = vec![
        (
            Point::new(radius, 0.0),
            Vec2::new(0.0, -k),
            Vec2::new(0.0, k),
        ),
        (
            Point::new(0.0, radius),
            Vec2::new(k, 0.0),
            Vec2::new(-k, 0.0),
        ),
        (
            Point::new(-radius, 0.0),
            Vec2::new(0.0, k),
            Vec2::new(0.0, -k),
        ),
        (
            Point::new(0.0, -radius),
            Vec2::new(-k, 0.0),
            Vec2::new(k, 0.0),
        ),
    ];
    if repeat_start {
        anchors[0].1 = Vec2::ZERO;
        anchors.push((Point::new(radius, 0.0), Vec2::new(0.0, -k), Vec2::ZERO));
    }
    anchors
}

/// Criterion 5: a repeated first node that kept its incoming handle (the closing piece runs out
/// along that handle and back) adds no length: the same dashes as the plain circle.
#[test]
fn criterion_5_a_repeated_start_node_with_a_handle_adds_nothing() {
    let plain = circle(20.0, false);
    let mut repeated = plain.clone();
    repeated.push((plain[0].0, plain[0].1, Vec2::ZERO));
    assert_spans(
        &spans(&repeated, true, &[6.0, 4.0]),
        &spans(&plain, true, &[6.0, 4.0]),
        EXACT,
    );
}

/// Criterion 5: with the first and last node on one point, the seam gap is the section's gap.
#[test]
fn criterion_5_the_seam_gap_of_a_repeated_start_node_is_an_ordinary_gap() {
    let got = spans(&circle(20.0, true), true, &[6.0, 4.0]);
    let length = outline_length(&circle(20.0, false), true);
    let gap = got[1].0 - got[0].1;
    let seam = length - got.last().unwrap().1 + got[0].0;
    assert!(close(seam, gap, EXACT), "{seam} vs {gap}");
    // Exactly: the repeated node is no corner, so the fit is the same as without it.
    assert_spans(&got, &spans(&circle(20.0, false), true, &[6.0, 4.0]), 1e-6);
}

/// Criterion 6: an open path starts and ends with a whole dash.
#[test]
fn criterion_6_an_open_path_starts_and_ends_with_a_whole_dash() {
    let got = spans(&[corner(0.0, 0.0), corner(47.0, 0.0)], false, &[6.0, 4.0]);
    // n = round(41 / 10) = 4, nominal 46, factor 47 / 46.
    assert_spans(&got, &section(0.0, 47.0 / 46.0, 4, 1.0, 1.0), EXACT);
}

/// The corner points of the 60 x 40, r 8 rectangle on its arc length, in path order.
fn rounded_rectangle() -> Vec<Triple> {
    rect_outline(
        RectBounds {
            origin: Point::new(0.0, 0.0),
            width: Length::from_mm(60.0),
            height: Length::from_mm(40.0),
        },
        CornerRadii::uniform(Length::from_mm(8.0)),
    )
    .iter()
    .map(|a| (a.point, a.handle_in, a.handle_out))
    .collect()
}

/// Criterion 7: the four rounded corners of a 60 x 40 rectangle, radius 8, pattern `6 4` at a
/// 1 mm stroke, have the same dashes up to mirroring, and no two dashes meet at the start node.
#[test]
fn criterion_7_the_corners_of_a_rounded_rectangle_look_the_same() {
    let anchors = rounded_rectangle();
    let got = spans(&anchors, true, &[6.0, 4.0]);
    // The path starts at the end of the top-left arc: top side 44, arc, right side 24, arc, ...
    let arc = outline_length(&anchors[1..3], false);
    let total = outline_length(&anchors, true);
    assert!(close(total, 2.0 * 44.0 + 2.0 * 24.0 + 4.0 * arc, EXACT));
    let corners = [
        44.0 + arc / 2.0,
        44.0 + arc + 24.0 + arc / 2.0,
        2.0 * 44.0 + 2.0 * arc + 24.0 + arc / 2.0,
        2.0 * 44.0 + 3.0 * arc + 2.0 * 24.0 + arc / 2.0,
    ];
    let around = |at: f64| -> Vec<(f64, f64)> {
        let mut near: Vec<(f64, f64)> = got
            .iter()
            .flat_map(|&(a, b)| [(a, b), (a - total, b - total), (a + total, b + total)])
            .map(|(a, b)| (a - at, b - at))
            .filter(|(a, b)| *b > -15.0 && *a < 15.0)
            .collect();
        near.sort_by(|x, y| x.0.total_cmp(&y.0));
        near
    };
    let mirrored = |list: Vec<(f64, f64)>| -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> = list.into_iter().map(|(a, b)| (-b, -a)).collect();
        out.sort_by(|x, y| x.0.total_cmp(&y.0));
        out
    };
    let first = around(corners[0]);
    let centred = first
        .iter()
        .find(|(a, b)| *a < 0.0 && *b > 0.0)
        .expect("a dash on the corner");
    // Half a dash on either side, each in its own section's factor.
    let half = 3.0 * 0.75..=3.0 * MAX_STRETCH;
    assert!(
        half.contains(&-centred.0) && half.contains(&centred.1),
        "{centred:?}"
    );
    assert_spans(&mirrored(around(corners[1])), &first, INTERVAL);
    assert_spans(&around(corners[2]), &first, INTERVAL);
    assert_spans(&mirrored(around(corners[3])), &first, INTERVAL);
    // No two dashes touch at the start node: one piece runs through it or a gap is there.
    let pieces = fitted_dash_pieces(
        Outline::new(&anchors, true),
        &pattern(&[6.0, 4.0]),
        Length::from_mm(1.0),
        LineCap::Butt,
    )
    .unwrap();
    let start = kurbo_point(anchors[0].0);
    let ends_at_start = pieces.iter().any(|piece| match piece {
        DashPiece::Dash(chain) => {
            kurbo::ParamCurve::end(chain.last().unwrap()).distance(start) < EXACT
        }
        DashPiece::Dot { .. } => false,
    });
    let starts_at_start = pieces.iter().any(|piece| match piece {
        DashPiece::Dash(chain) => kurbo::ParamCurve::start(&chain[0]).distance(start) < EXACT,
        DashPiece::Dot { .. } => false,
    });
    assert!(!(ends_at_start && starts_at_start));
}

fn kurbo_point(p: Point) -> kurbo::Point {
    kurbo::Point::new(p.x, p.y)
}

/// Criterion 8: a section shorter than one period is one solid dash.
#[test]
fn criterion_8_a_too_short_section_is_one_solid_dash() {
    // Sections 20 (start to corner), 5 (corner to corner), 20 (corner to end).
    let anchors = [
        corner(0.0, 0.0),
        corner(20.0, 0.0),
        corner(20.0, 5.0),
        corner(40.0, 5.0),
    ];
    let got = spans(&anchors, false, &[6.0, 4.0]);
    let across = got
        .iter()
        .find(|(a, _)| *a < 20.0 && *a > 10.0)
        .expect("the dash at the first corner");
    assert!(across.1 >= 25.0, "the short section is covered: {across:?}");
    // The neighbours stay fitted: n = round(17 / 10) = 2, factor 20 / 23.
    assert!(close(across.0, 20.0 - 3.0 * 20.0 / 23.0, EXACT));
    assert!(close(across.1, 25.0 + 3.0 * 20.0 / 23.0, EXACT));
}

/// Criterion 9: past the stretch limit the dashes stop at four thirds and the gaps take the rest;
/// with no fit possible, the unfitted pattern from the section start.
#[test]
fn criterion_9_the_stretch_limit_puts_the_rest_on_the_gaps_or_falls_back() {
    // A middle section of 14 mm between two corners: n = 1 needs 1.4, n = 2 needs 0.7.
    let anchors = [
        corner(0.0, 0.0),
        corner(30.0, 0.0),
        corner(30.0, 14.0),
        corner(60.0, 14.0),
    ];
    let got = spans(&anchors, false, &[6.0, 4.0]);
    let after_first = got.iter().find(|(a, b)| *a < 30.0 && *b > 30.0).unwrap();
    let before_second = got.iter().find(|(a, b)| *a < 44.0 && *b > 44.0).unwrap();
    assert!(close(after_first.1, 30.0 + 3.0 * MAX_STRETCH, EXACT));
    assert!(close(before_second.0, 44.0 - 3.0 * MAX_STRETCH, EXACT));
    // The one gap of the section is 14 - 8 = 6 mm long, not 4 x 1.4.
    assert!(close(before_second.0 - after_first.1, 6.0, EXACT));

    // An open 11 mm line: n = 1 needs 16 mm (0.69); the plain pattern from the start.
    let fallback = spans(&[corner(0.0, 0.0), corner(11.0, 0.0)], false, &[6.0, 4.0]);
    assert_spans(&fallback, &[(0.0, 6.0), (10.0, 11.0)], EXACT);
}

/// Criterion 10: a width profile does not change where the dashes are: the fit runs on the
/// path's length.
#[test]
fn criterion_10_a_width_profile_keeps_the_dashes_of_the_path() {
    let anchors = [corner(0.0, 0.0), corner(47.0, 0.0)];
    let points = [(0.0, 1.0), (0.5, 3.0), (1.0, 1.0)]
        .iter()
        .enumerate()
        .map(|(i, &(at, m))| WidthPoint::new(i as u128 + 1, at, m, false).unwrap())
        .collect();
    let profile = WidthProfile::new(points, false).unwrap();
    let shape = StrokeShape {
        width: Length::from_mm(1.0),
        join: LineJoin::Miter,
        cap: LineCap::Butt,
        dash: pattern(&[6.0, 4.0]),
        markers: Markers::default(),
        dash_fit: true,
    };
    let result = variable_stroke_outline(
        Outline::new(&anchors, false),
        &shape,
        &profile,
        Tolerance::from_mm(0.01),
    )
    .unwrap();
    let mut extents: Vec<(f64, f64)> = result
        .outlines()
        .iter()
        .map(|ring| {
            ring.iter().fold((f64::MAX, f64::MIN), |(lo, hi), a| {
                (lo.min(a.point.x), hi.max(a.point.x))
            })
        })
        .collect();
    extents.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_spans(&extents, &spans(&anchors, false, &[6.0, 4.0]), INTERVAL);
}
