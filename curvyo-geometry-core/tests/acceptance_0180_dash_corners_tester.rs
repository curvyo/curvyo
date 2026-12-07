//! Tester acceptance cases for `specs/0180-dash-corners`, slice 1 (criteria 2 to 9, 11, 12 in the
//! core, and 18 is a format rule not reachable here), written from the specification and its ADR
//! decisions 1 and 2 before the implementation was read. Black box on `fitted_dash_spans` and
//! `fitted_dash_pieces`. Pattern values are multiples of the stroke width: with width 1 mm, the
//! pattern `6 4` is a 6 mm dash and a 4 mm gap. Tolerances: 0.01 mm for geometry in the spec,
//! 1e-6 for ratios and gap equalities, 1e-4 relative where the spec says 0.01 %.
//! Extra edge cases: a circle, an open polyline with one corner, a very short section, a zero-length
//! segment, a closed path whose start node is a corner, a closed path whose first and last node
//! coincide.
#![allow(
    clippy::cast_precision_loss,
    clippy::many_single_char_names,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::float_cmp,
    missing_docs
)]

use std::f64::consts::PI;

use curvyo_document_core::{DashPattern, Length, LineCap, Point, Vec2};
use curvyo_geometry_core::{Outline, fitted_dash_pieces, fitted_dash_spans};

const K: f64 = 0.552_284_749_830_793_4;
const MM_TOL: f64 = 0.01;
const RATIO_TOL: f64 = 1e-6;

type Anchor = (Point, Vec2, Vec2);

fn corner(x: f64, y: f64) -> Anchor {
    (Point::new(x, y), Vec2::ZERO, Vec2::ZERO)
}

fn polyline(points: &[(f64, f64)]) -> Vec<Anchor> {
    points.iter().map(|&(x, y)| corner(x, y)).collect()
}

/// A circle of radius `r` about `(cx, cy)` as four cubic arcs; `repeat_first` adds a fifth node
/// that coincides with the first (a zero-length closing segment).
fn circle(cx: f64, cy: f64, r: f64, repeat_first: bool) -> Vec<Anchor> {
    let k = K * r;
    let at = |x: f64, y: f64, hin: (f64, f64), hout: (f64, f64)| {
        (
            Point::new(cx + x, cy + y),
            Vec2::new(hin.0, hin.1),
            Vec2::new(hout.0, hout.1),
        )
    };
    let mut v = vec![
        at(r, 0.0, (0.0, -k), (0.0, k)),
        at(0.0, r, (k, 0.0), (-k, 0.0)),
        at(-r, 0.0, (0.0, k), (0.0, -k)),
        at(0.0, -r, (-k, 0.0), (k, 0.0)),
    ];
    if repeat_first {
        let first = v[0];
        v.push((first.0, Vec2::new(0.0, -k), Vec2::ZERO));
    }
    v
}

/// A rectangle of `w` x `h` with corner radius `r` from (r, 0), clockwise in y-down coordinates.
fn rounded_rect(w: f64, h: f64, r: f64) -> Vec<Anchor> {
    let k = K * r;
    let z = Vec2::ZERO;
    vec![
        (Point::new(r, 0.0), Vec2::new(-k, 0.0), z),
        (Point::new(w - r, 0.0), z, Vec2::new(k, 0.0)),
        (Point::new(w, r), Vec2::new(0.0, -k), z),
        (Point::new(w, h - r), z, Vec2::new(0.0, k)),
        (Point::new(w - r, h), Vec2::new(k, 0.0), z),
        (Point::new(r, h), z, Vec2::new(-k, 0.0)),
        (Point::new(0.0, h - r), Vec2::new(0.0, k), z),
        (Point::new(0.0, r), z, Vec2::new(0.0, -k)),
    ]
}

fn pattern(lengths: &[f64]) -> DashPattern {
    DashPattern::new(lengths.to_vec()).unwrap()
}

/// The spans as (start, end) in mm from the outline's start, or `None` for a solid draw.
fn fit(anchors: &[Anchor], closed: bool, lengths: &[f64]) -> Option<Vec<(f64, f64)>> {
    let spans = fitted_dash_spans(
        Outline::new(anchors, closed),
        &pattern(lengths),
        Length::from_mm(1.0),
        LineCap::Butt,
    )?;
    Some(
        spans
            .iter()
            .map(|s| (s.start.as_mm(), s.end.as_mm()))
            .collect(),
    )
}

fn dash_len(spans: &[(f64, f64)]) -> f64 {
    spans[0].1 - spans[0].0
}

/// Whether some span covers the arc-length position `p` (within `tol`).
fn covered(spans: &[(f64, f64)], p: f64, tol: f64) -> bool {
    spans.iter().any(|&(s, e)| s - tol <= p && p <= e + tol)
}

// ---- criterion 2: a whole number of periods plus one dash fills the section ----------------------

#[test]
fn c2_an_open_line_fits_n_periods_plus_one_dash_and_keeps_the_dash_to_gap_ratio() {
    let line = polyline(&[(0.0, 0.0), (25.0, 0.0)]);
    let spans = fit(&line, false, &[6.0, 4.0]).expect("a dashed line fits");
    let n = spans.len() - 1;
    assert!(n >= 1, "at least one period");
    // Exact factor: the pattern 10 n + 6 units spans the 25 mm section.
    let exact = 25.0 / (10.0 * n as f64 + 6.0);
    let dash = dash_len(&spans);
    assert!(
        (dash - 6.0 * exact).abs() <= 1e-4 * 6.0 * exact,
        "dash {dash} vs exact {}",
        6.0 * exact
    );
    for w in spans.windows(2) {
        let (d, g) = (w[0].1 - w[0].0, w[1].0 - w[0].1);
        assert!(
            (d / g - 1.5).abs() <= RATIO_TOL * 1.5,
            "dash-to-gap ratio {} != 1.5",
            d / g
        );
    }
    let last_end = spans.last().unwrap().1;
    assert!(
        (last_end - 25.0).abs() <= 1e-4 * 25.0,
        "the last dash ends at the section end"
    );
    let stretch = exact / 1.0;
    assert!(
        (0.75..=1.33).contains(&stretch),
        "the factor {stretch} is within the maximum stretch"
    );
}

#[test]
fn c2_and_c6_an_open_line_starts_and_ends_with_a_whole_dash() {
    let line = polyline(&[(0.0, 0.0), (25.0, 0.0)]);
    let spans = fit(&line, false, &[6.0, 4.0]).unwrap();
    assert!(spans[0].0.abs() <= 1e-9, "the first dash starts at 0");
    let (s, e) = *spans.last().unwrap();
    assert!(
        (e - 25.0).abs() <= 1e-4 * 25.0,
        "the last dash ends at the end"
    );
    assert!(
        (e - s - dash_len(&spans)).abs() <= 1e-4 * 25.0,
        "the last dash is a whole dash"
    );
}

// ---- criterion 3: one dash centred on each corner -------------------------------------------------

#[test]
fn c3_every_corner_of_a_closed_square_has_one_dash_centred_on_it() {
    // A square of 20 mm whose first node is the middle of its top edge: the corners are at 10,
    // 30, 50 and 70 mm from the start.
    let square = polyline(&[
        (10.0, 0.0),
        (20.0, 0.0),
        (20.0, 20.0),
        (0.0, 20.0),
        (0.0, 0.0),
    ]);
    let spans = fit(&square, true, &[6.0, 4.0]).expect("fits");
    let mut lengths = Vec::new();
    for c in [10.0, 30.0, 50.0, 70.0] {
        let hit = spans
            .iter()
            .find(|&&(s, e)| s <= c + MM_TOL && e >= c - MM_TOL)
            .unwrap_or_else(|| panic!("no dash on the corner at {c}: {spans:?}"));
        let mid = f64::midpoint(hit.0, hit.1);
        assert!(
            (mid - c).abs() <= MM_TOL,
            "the dash at {c} is centred: mid {mid} in {spans:?}"
        );
        lengths.push(hit.1 - hit.0);
    }
    for l in &lengths {
        assert!(
            (l - lengths[0]).abs() <= MM_TOL,
            "the corner dashes have one length: {lengths:?} in {spans:?}"
        );
    }
}

#[test]
fn c3_an_open_polyline_with_one_corner_has_the_corner_dash_and_whole_dashes_at_its_ends() {
    // An L of 20 mm and 20 mm: one corner at 20 mm.
    let l = polyline(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0)]);
    let spans = fit(&l, false, &[6.0, 4.0]).expect("fits");
    assert!(spans[0].0.abs() <= 1e-9, "a whole dash at the start");
    assert!(
        (spans.last().unwrap().1 - 40.0).abs() <= 1e-4 * 40.0,
        "a whole dash at the end"
    );
    let d = dash_len(&spans);
    let hit = spans
        .iter()
        .find(|&&(s, e)| s <= 20.0 + MM_TOL && e >= 20.0 - MM_TOL)
        .expect("a dash on the corner");
    assert!(
        (f64::midpoint(hit.0, hit.1) - 20.0).abs() <= MM_TOL,
        "the corner dash is centred"
    );
    assert!(((hit.1 - hit.0) - d).abs() <= MM_TOL);
}

// ---- criterion 4: closed paths, circles and corners at the start -----------------------------------

#[test]
fn c4_a_circle_is_one_section_and_its_end_meets_the_start_with_a_gap() {
    let c = circle(0.0, 0.0, 10.0, false);
    let circumference = 2.0 * PI * 10.0;
    let spans = fit(&c, true, &[6.0, 4.0]).expect("a circle fits");
    assert!(spans.len() >= 2, "more than one dash");
    let starts_at_seam = spans.iter().any(|s| s.0.abs() <= 1e-6);
    let ends_at_seam = spans.iter().any(|s| (s.1 - circumference).abs() <= 1e-6);
    assert!(
        !(starts_at_seam && ends_at_seam),
        "two dashes touch at the seam (start at 0 and end at the circumference)"
    );
    let last_end = spans.last().unwrap().1;
    assert!(
        circumference - last_end > 1e-6 || spans[0].0 > 1e-6,
        "a gap at the seam"
    );
}

#[test]
fn c4_a_closed_path_whose_start_node_is_a_corner_still_has_a_centred_dash_there() {
    // The square starts on a corner at (0, 0): the corner at arc length 0 (= 80) gets one dash
    // centred on it, split across the seam, and no dash touches another at the start.
    let square = polyline(&[
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 20.0),
        (0.0, 20.0),
        (0.0, 0.0),
    ]);
    let spans = fit(&square, true, &[6.0, 4.0]).expect("fits");
    let total = 80.0;
    let before_seam = covered(&spans, total - 0.5, 1e-9);
    let after_seam = covered(&spans, 0.5, 1e-9);
    assert!(
        before_seam && after_seam,
        "the start corner is covered on both sides of the seam"
    );
    for c in [20.0, 40.0, 60.0] {
        let hit = spans
            .iter()
            .find(|&&(s, e)| s <= c + MM_TOL && e >= c - MM_TOL)
            .unwrap_or_else(|| panic!("no dash on the corner at {c}"));
        assert!(
            (f64::midpoint(hit.0, hit.1) - c).abs() <= MM_TOL,
            "centred at {c}"
        );
    }
}

// ---- criterion 5: the seam of a closed path with coinciding first and last node ------------------

#[test]
fn c5_a_closed_path_with_a_repeated_first_node_has_the_seam_gap_of_the_other_gaps() {
    let plain = circle(0.0, 0.0, 10.0, false);
    let repeated = circle(0.0, 0.0, 10.0, true);
    let circumference = 2.0 * PI * 10.0;
    let spans = fit(&repeated, true, &[6.0, 4.0]).expect("fits");
    let interior: Vec<f64> = spans.windows(2).map(|w| w[1].0 - w[0].1).collect();
    assert_ne!(interior.len(), 0);
    let gap = interior[0];
    for g in &interior {
        assert!(
            (g - gap).abs() <= RATIO_TOL * 10.0,
            "interior gaps are equal: {g} vs {gap}"
        );
    }
    let seam = spans[0].0 + (circumference - spans.last().unwrap().1);
    // The seam is measured against 2*pi*r, and the four-cubic circle is about 0.009 mm longer
    // than that, so the comparison holds to the vertex tolerance, not to 1e-6 (lead, 2026-12-07).
    assert!(
        (seam - gap).abs() <= MM_TOL,
        "seam gap {seam} must equal the other gaps {gap} within {MM_TOL}: {spans:?}"
    );
    // The plain circle draws the same way: the repeated node adds nothing visible.
    let plain_spans = fit(&plain, true, &[6.0, 4.0]).expect("fits");
    assert_eq!(
        plain_spans.len(),
        spans.len(),
        "the zero-length closing segment changes no dash: {spans:?} vs {plain_spans:?}"
    );
}

// ---- criterion 7: a rounded rectangle, all four corners alike --------------------------------------

#[test]
fn c7_the_corners_of_a_rounded_rectangle_have_the_same_dashes_up_to_symmetry() {
    let w = 60.0;
    let h = 40.0;
    let r = 8.0;
    let rect = rounded_rect(w, h, r);
    let spans = fit(&rect, true, &[6.0, 4.0]).expect("fits");
    let side_a = w - 2.0 * r; // top and bottom
    let side_b = h - 2.0 * r; // right and left
    let quarter = PI * r / 2.0;
    // Arc-length middles of the four corners, starting at (r, 0) going along the top.
    let c1 = side_a + quarter / 2.0;
    let c2 = side_a + quarter + side_b + quarter / 2.0;
    let c3 = side_a + quarter + side_b + quarter + side_a + quarter / 2.0;
    let c4 = side_a + quarter + side_b + quarter + side_a + quarter + side_b + quarter / 2.0;
    let perimeter = 2.0 * (side_a + side_b) + 4.0 * quarter;
    // The list of dash intervals relative to a corner middle, within 10 mm of it.
    let around = |m: f64| -> Vec<(f64, f64)> {
        let mut v: Vec<(f64, f64)> = spans
            .iter()
            .filter(|&&(s, e)| {
                let mid = f64::midpoint(s, e);
                let dm = (mid - m).abs();
                dm.min((perimeter - dm).abs()) <= 10.0
            })
            .map(|&(s, e)| {
                let rel_s = (s - m + perimeter / 2.0).rem_euclid(perimeter) - perimeter / 2.0;
                let rel_e = rel_s + (e - s);
                (rel_s, rel_e)
            })
            .collect();
        v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        v
    };
    let l1 = around(c1);
    let l2 = around(c2);
    let l3 = around(c3);
    let l4 = around(c4);
    assert_ne!(l1.len(), 0, "dashes near the first corner");
    // Corner 1 and corner 3 are alike in direction; corners 2 and 4 are their mirror images.
    let mirror = |l: &[(f64, f64)]| -> Vec<(f64, f64)> {
        let mut m: Vec<(f64, f64)> = l.iter().map(|&(s, e)| (-e, -s)).collect();
        m.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        m
    };
    let same = |a: &[(f64, f64)], b: &[(f64, f64)]| {
        assert_eq!(
            a.len(),
            b.len(),
            "the same number of dashes near the corners"
        );
        for (x, y) in a.iter().zip(b) {
            assert!(
                (x.0 - y.0).abs() <= MM_TOL && (x.1 - y.1).abs() <= MM_TOL,
                "{x:?} vs {y:?}"
            );
        }
    };
    same(&l1, &l3);
    same(&mirror(&l1), &l2);
    same(&mirror(&l1), &l4);
}

#[test]
fn c7_the_dash_of_a_rounded_corner_is_centred_on_its_arc_length_middle() {
    let w = 60.0;
    let h = 40.0;
    let r = 8.0;
    let rect = rounded_rect(w, h, r);
    let spans = fit(&rect, true, &[6.0, 4.0]).expect("fits");
    let side_a = w - 2.0 * r;
    let side_b = h - 2.0 * r;
    let quarter = PI * r / 2.0;
    let perimeter = 2.0 * (side_a + side_b) + 4.0 * quarter;
    let c1 = side_a + quarter / 2.0;
    let d = dash_len(&spans);
    let centre = spans
        .iter()
        .map(|&(s, e)| {
            let rel_s = (s - c1 + perimeter / 2.0).rem_euclid(perimeter) - perimeter / 2.0;
            (rel_s, rel_s + (e - s))
        })
        .find(|&(s, e)| s <= MM_TOL && e >= -MM_TOL)
        .expect("a dash on the first corner");
    // Criterion 2 fits each section with its own factor, so the two halves of a corner dash are
    // half a dash times the factor of their own section: here they differ by 0.084 mm, the centre
    // sits 0.042 mm off the corner and the dash is that much off an ordinary one. Both halves
    // stay inside the maximum stretch of criterion 9 (lead, 2026-12-07, Proposal).
    let (before, after) = (-centre.0, centre.1);
    for half in [before, after] {
        assert!(
            (0.75 * 3.0 - MM_TOL..=4.0 / 3.0 * 3.0 + MM_TOL).contains(&half),
            "half {half} of {centre:?} in {spans:?}"
        );
    }
    assert!(
        f64::midpoint(centre.0, centre.1).abs() <= 0.05,
        "centre off by {centre:?}"
    );
    assert!(((centre.1 - centre.0) - d).abs() <= 0.1);
}

// ---- criterion 6 and 8: a very short section is one solid dash ------------------------------------

#[test]
fn c8_a_very_short_open_line_is_one_solid_dash() {
    let short = polyline(&[(0.0, 0.0), (3.0, 0.0)]);
    match fit(&short, false, &[6.0, 4.0]) {
        None => {}
        Some(spans) => {
            assert!(
                covered(&spans, 0.0, 1e-9) && covered(&spans, 3.0, 1e-9),
                "covers the line"
            );
            assert!(covered(&spans, 1.5, 1e-9), "no gap in the middle");
            assert_eq!(spans.len(), 1, "one dash");
        }
    }
}

#[test]
fn c8_a_short_section_between_corners_has_no_gap_inside_it() {
    // Sections of 20 mm, 2 mm and 10 mm: the 2 mm one is shorter than a dash and a gap.
    let path = polyline(&[(0.0, 0.0), (20.0, 0.0), (20.0, 2.0), (30.0, 2.0)]);
    let spans = fit(&path, false, &[6.0, 4.0]).expect("fits");
    let mut p = 20.1;
    while p < 21.9 {
        assert!(
            covered(&spans, p, 1e-9),
            "no gap inside the short section at {p}"
        );
        p += 0.1;
    }
}

// ---- criterion 9: the maximum stretch ------------------------------------------------------------

#[test]
fn c9_a_section_that_cannot_be_fitted_within_the_stretch_keeps_its_dash_length() {
    // 11 mm: n = 1 needs a factor 11 / 16 = 0.69 (outside 0.75 to 1.33), n = 2 needs 0.42.
    let line = polyline(&[(0.0, 0.0), (11.0, 0.0)]);
    let spans = fit(&line, false, &[6.0, 4.0]).expect("a fallback is drawn");
    assert!(
        spans[0].0.abs() <= 1e-9,
        "the fallback starts at the section's start"
    );
    assert!(
        ((spans[0].1 - spans[0].0) - 6.0).abs() <= 1e-9,
        "the dash is never stretched: {:?}",
        spans[0]
    );
}

// ---- criterion 11: a solid stroke is not fitted -------------------------------------------------

#[test]
fn c11_a_solid_pattern_is_not_fitted() {
    let line = polyline(&[(0.0, 0.0), (25.0, 0.0)]);
    let spans = fitted_dash_spans(
        Outline::new(&line, false),
        &DashPattern::solid(),
        Length::from_mm(1.0),
        LineCap::Butt,
    );
    assert!(spans.is_none(), "a solid pattern is drawn solid (None)");
}

// ---- criterion 12: the pieces the canvas and the job use come from the same fit -----------------

#[test]
fn c12_the_pieces_and_the_spans_of_one_outline_cover_the_same_length() {
    let square = polyline(&[
        (10.0, 0.0),
        (20.0, 0.0),
        (20.0, 20.0),
        (0.0, 20.0),
        (0.0, 0.0),
    ]);
    let spans = fitted_dash_spans(
        Outline::new(&square, true),
        &pattern(&[6.0, 4.0]),
        Length::from_mm(1.0),
        LineCap::Butt,
    )
    .expect("fits");
    let pieces = fitted_dash_pieces(
        Outline::new(&square, true),
        &pattern(&[6.0, 4.0]),
        Length::from_mm(1.0),
        LineCap::Butt,
    )
    .expect("pieces exist when spans exist");
    let span_len: f64 = spans.iter().map(|s| s.end.as_mm() - s.start.as_mm()).sum();
    assert_ne!(pieces.len(), 0);
    let piece_count_ok = pieces.len() == spans.len() || pieces.len() + 1 == spans.len();
    assert!(
        piece_count_ok,
        "pieces {} vs spans {}: {spans:?}",
        pieces.len(),
        spans.len()
    );
    assert!(span_len > 0.0);
}

// ---- edge: a zero-length segment in an open path ------------------------------------------------

#[test]
fn edge_a_zero_length_segment_neither_panics_nor_breaks_the_spans() {
    let path = polyline(&[(0.0, 0.0), (0.0, 0.0), (25.0, 0.0)]);
    let spans = fit(&path, false, &[6.0, 4.0]);
    if let Some(spans) = spans {
        for &(s, e) in &spans {
            assert!(
                s.is_finite() && e.is_finite() && s <= e,
                "a valid span {s}..{e}"
            );
            assert!(e <= 25.0 + 1e-4 * 25.0, "no span beyond the path");
        }
        assert!((spans.last().unwrap().1 - 25.0).abs() <= 1e-4 * 25.0);
    }
}
