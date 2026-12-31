// SPDX-License-Identifier: GPL-3.0-or-later
// Part of the Ink/Stitch port (https://github.com/inkstitch/inkstitch); Copyright (c) 2010 Authors
// (see git history). Tests of the ported satin column; see `NOTICE.md`.

//! Tests of the satin column port (`specs/0160-embroidery` criteria 56 to 61), in mm before
//! rounding.

#![allow(clippy::cast_precision_loss)]

use kurbo::Point;

use super::*;
use crate::{Mm, Offset};

fn mm(v: f64) -> Mm {
    Mm::new(v).unwrap()
}

fn plain() -> SatinColumnSettings {
    SatinColumnSettings {
        zigzag_spacing: mm(0.4),
        pull_compensation: Offset::new(0.0).unwrap(),
        short_stitch_inset: 0.15,
        short_stitch_distance: mm(0.25),
        centre_walk: None,
        contour: None,
        zigzag: None,
    }
}

/// Criterion 58 (a): two straight 40 mm rails 3 mm apart (y 0 and y 3).
fn ladder() -> (Vec<Point>, Vec<Point>) {
    (
        vec![Point::new(0.0, 0.0), Point::new(40.0, 0.0)],
        vec![Point::new(0.0, 3.0), Point::new(40.0, 3.0)],
    )
}

fn column_of(lines: &[Vec<Point>]) -> SatinColumn {
    let subpaths: Vec<Subpath<'_>> = lines
        .iter()
        .map(|l| Subpath { line: l, nodes: l })
        .collect();
    SatinColumn::from_subpaths(&subpaths).unwrap()
}

#[test]
fn c58_a_two_straight_rails_give_101_stations_alternating_0_4_mm_apart() {
    let (a, b) = ladder();
    let points = satin_column(&column_of(&[a, b]), &plain());
    assert_eq!(points.len(), 202);
    for (i, p) in points.iter().enumerate() {
        let rail = if i % 2 == 0 { 0.0 } else { 3.0 };
        assert!((p.y - rail).abs() < 0.1, "point {i} {p:?} alternates");
    }
    for w in points.iter().step_by(2).collect::<Vec<_>>().windows(2) {
        assert!((w[1].x - w[0].x - 0.4).abs() < 0.05, "{w:?}");
    }
}

#[test]
fn c56_rails_drawn_in_opposite_directions_are_matched() {
    let (a, mut b) = ladder();
    b.reverse();
    let points = satin_column(&column_of(&[a, b]), &plain());
    assert_eq!(points.len(), 202);
    assert!(points[0].x.abs() < 1e-9 && points[1].x.abs() < 1e-9);
}

#[test]
fn c56_b_three_crossing_lines_are_rungs_and_the_two_others_the_rails() {
    let (a, b) = ladder();
    let rung = |x: f64| vec![Point::new(x, -1.0), Point::new(x, 4.0)];
    let column = column_of(&[rung(10.0), a, rung(20.0), b, rung(30.0)]);
    assert_eq!(column.sections.len(), 4);
    let points = satin_column(&column, &plain());
    assert!(
        points
            .iter()
            .all(|p| p.y.abs() < 1e-6 || (p.y - 3.0).abs() < 1e-6)
    );
    assert!(points.len() >= 200);
}

#[test]
fn c56_three_subpaths_without_rungs_are_no_column() {
    let (a, b) = ladder();
    let c = vec![Point::new(0.0, 10.0), Point::new(40.0, 10.0)];
    let subpaths: Vec<Subpath<'_>> = [&a, &b, &c]
        .iter()
        .map(|l| Subpath { line: l, nodes: l })
        .collect();
    assert!(SatinColumn::from_subpaths(&subpaths).is_none());
    assert!(SatinColumn::from_subpaths(&subpaths[..1]).is_none());
}

fn circle(d: f64, n: usize) -> Vec<Point> {
    (0..=n)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / n as f64;
            Point::new(d / 2.0 * libm::cos(t), d / 2.0 * libm::sin(t))
        })
        .collect()
}

#[test]
fn c58_c_two_circles_are_one_closed_column_ending_on_its_first_station() {
    let (inner, outer) = (circle(30.0, 720), circle(40.0, 720));
    let nodes = |c: &[Point]| vec![c[0], c[180], c[360], c[540], c[720]];
    let (ni, no) = (nodes(&inner), nodes(&outer));
    let column = SatinColumn::from_subpaths(&[
        Subpath {
            line: &inner,
            nodes: &ni,
        },
        Subpath {
            line: &outer,
            nodes: &no,
        },
    ])
    .unwrap();
    let points = satin_column(&column, &plain());
    for p in &points {
        let r = p.to_vec2().hypot();
        assert!((r - 15.0).abs() < 0.1 || (r - 20.0).abs() < 0.1, "{p:?}");
    }
    let n = points.len();
    let (end, start) = ((points[n - 2], points[n - 1]), (points[0], points[1]));
    assert!(
        end.0.distance(start.0) < 0.1 && end.1.distance(start.1) < 0.1,
        "{end:?} meets {start:?}"
    );
}

#[test]
fn c59_pull_compensation_moves_each_pair_apart_on_each_side() {
    let (a, b) = ladder();
    let column = column_of(&[a, b]);
    for (p, width) in [(0.2, 3.4), (-0.2, 2.6)] {
        let s = SatinColumnSettings {
            pull_compensation: Offset::new(p).unwrap(),
            ..plain()
        };
        let points = satin_column(&column, &s);
        for pair in points.chunks(2) {
            assert!((pair[0].y + p).abs() < 0.05, "{pair:?}");
            assert!((pair[1].y - pair[0].y - width).abs() < 0.05, "{pair:?}");
        }
    }
}

#[test]
fn c60_short_stitches_inset_three_of_four_inner_points() {
    let (inner, outer) = (circle(2.0, 720), circle(12.0, 720));
    let nodes = |c: &[Point]| vec![c[0], c[180], c[360], c[540], c[720]];
    let (ni, no) = (nodes(&inner), nodes(&outer));
    let column = SatinColumn::from_subpaths(&[
        Subpath {
            line: &outer,
            nodes: &no,
        },
        Subpath {
            line: &inner,
            nodes: &ni,
        },
    ])
    .unwrap();
    let points = satin_column(&column, &plain());
    let radius = |p: &Point| p.to_vec2().hypot();
    assert!(
        points
            .iter()
            .step_by(2)
            .all(|p| (radius(p) - 6.0).abs() < 0.05)
    );
    let inner_points: Vec<f64> = points.iter().skip(1).step_by(2).map(radius).collect();
    let on_rail = inner_points
        .iter()
        .filter(|r| (*r - 1.0).abs() < 0.05)
        .count();
    let inset = inner_points
        .iter()
        .filter(|r| (*r - 1.75).abs() < 0.05)
        .count();
    assert_eq!(on_rail + inset, inner_points.len(), "{inner_points:?}");
    let quarter = inner_points.len() as f64 / 4.0;
    assert!(
        (on_rail as f64 - quarter).abs() <= 2.0,
        "{on_rail} of {}",
        inner_points.len()
    );
    let off = SatinColumnSettings {
        short_stitch_distance: mm(0.0),
        ..plain()
    };
    let points = satin_column(&column, &off);
    assert!(
        points
            .iter()
            .skip(1)
            .step_by(2)
            .all(|p| (radius(p) - 1.0).abs() < 0.05)
    );
}

#[test]
fn c61_the_underlays_run_centre_walk_contour_zigzag_then_the_top() {
    let (a, b) = ladder();
    let column = column_of(&[a, b]);
    let walk = SatinColumnSettings {
        centre_walk: Some(CentreWalk {
            stitch_length: mm(3.0),
            repeats: 2,
        }),
        ..plain()
    };
    let points = satin_column(&column, &walk);
    let under = &points[..points.len() - 202];
    assert!(under.iter().all(|p| (p.y - 1.5).abs() < 0.1));
    assert!(under.windows(2).all(|w| w[0].distance(w[1]) <= 3.0 + 1e-6));
    assert!(
        under.first().unwrap().x < 0.5 && under.last().unwrap().x < 0.5,
        "there and back"
    );
    let contour = SatinColumnSettings {
        contour: Some(ContourUnderlay {
            stitch_length: mm(3.0),
            inset: Offset::new(0.4).unwrap(),
        }),
        ..plain()
    };
    let points = satin_column(&column, &contour);
    let under = &points[..points.len() - 202];
    // The contour, then the running join to the top's first point at (0, 0).
    let rails: Vec<&Point> = under.iter().filter(|p| p.x > 0.3).collect();
    assert!(rails.len() > 20);
    assert!(
        rails.iter().all(|p| ((p.y - 1.5).abs() - 1.1).abs() < 0.05),
        "{under:?}"
    );
    let zigzag = SatinColumnSettings {
        zigzag: Some(ZigzagUnderlay {
            spacing: mm(3.0),
            inset: Offset::new(0.2).unwrap(),
        }),
        ..plain()
    };
    let points = satin_column(&column, &zigzag);
    let under = &points[..points.len() - 202];
    let off: Vec<f64> = under.iter().map(|p| (p.y - 1.5).abs()).collect();
    // Forth and back, each 1.3 mm off the centre line; between them and before the top the
    // running joins of `connect_and_add` (the last ends on the top's first point).
    let joins = off.iter().filter(|d| (*d - 1.3).abs() >= 0.1).count();
    assert!(joins <= 3, "{off:?}");
    // The forth pass up to its last station (the column's end, closer than a spacing).
    let forth: Vec<&Point> = under.iter().take(under.len() / 2 - 2).collect();
    for w in forth.iter().step_by(2).collect::<Vec<_>>().windows(2) {
        assert!((w[1].x - w[0].x - 3.0).abs() < 0.1, "{w:?}");
    }
    let all = SatinColumnSettings {
        centre_walk: walk.centre_walk,
        contour: contour.contour,
        zigzag: zigzag.zigzag,
        ..plain()
    };
    let points = satin_column(&column, &all);
    assert!(
        points.windows(2).all(|w| w[0].distance(w[1]) < 12.0),
        "no jump in the block"
    );
}
