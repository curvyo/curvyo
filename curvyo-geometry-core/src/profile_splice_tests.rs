//! Tests of the profile splice (`specs/0158-pen-display` slice 3 criteria 16, 18, 20, 28).

use super::*;
use crate::WidthPoint;

fn profile(points: &[(f64, f64)], closed: bool) -> WidthProfile {
    let points = points
        .iter()
        .enumerate()
        .filter_map(|(i, &(at, m))| WidthPoint::new(i as u128, at, m, closed))
        .collect();
    WidthProfile::new(points, closed).unwrap()
}

fn mm(v: f64) -> Length {
    Length::from_mm(v)
}

/// A wavy open profile on 100 mm.
fn wavy() -> WidthProfile {
    profile(
        &[
            (0.0, 0.5),
            (0.13, 1.4),
            (0.31, 0.7),
            (0.52, 1.9),
            (0.77, 0.9),
            (1.0, 1.2),
        ],
        false,
    )
}

fn old(profile: Option<&WidthProfile>) -> OldWidths<'_> {
    OldWidths {
        profile,
        length: mm(100.0),
        stroke_width: mm(2.0),
    }
}

/// The result's multiplier at arc `s` of a result `total` mm long.
fn at(points: &[(f64, f64)], closed: bool, s: f64, total: f64) -> f64 {
    profile(points, closed).sample(s / total).unwrap()
}

/// Asserts that the result on `result_from..` equals the old profile on `old_from..old_to` within
/// 0.01 mm of width.
fn kept_equal(
    points: &[(f64, f64)],
    closed: bool,
    total: f64,
    (result_from, old_from, old_to): (f64, f64, f64),
) {
    let base = wavy();
    let mut s = old_from;
    while s <= old_to {
        let want = base.sample((s / 100.0).rem_euclid(1.0).min(1.0)).unwrap();
        let got = at(points, closed, result_from + s - old_from, total);
        assert!(
            ((got - want) * 2.0).abs() <= 0.01,
            "at {s}: {got} vs {want}"
        );
        s += 0.1;
    }
}

#[test]
fn criterion_16_a_continue_keeps_the_old_part_and_blends_into_the_stroke() {
    let base = wavy();
    let stroke = [
        (mm(0.0), 2.0),
        (mm(10.0), 2.2),
        (mm(30.0), 2.4),
        (mm(50.0), 2.0),
    ];
    let spans = [
        SpliceSpan::Kept {
            from: mm(0.0),
            to: mm(100.0),
        },
        SpliceSpan::New {
            length: mm(50.0),
            widths: Some(&stroke),
        },
    ];
    let points = profile_splice(&old(Some(&base)), &spans, false);
    kept_equal(&points, false, 150.0, (0.0, 0.0, 100.0));
    // Past the 2 mm blend the stroke's own widths hold.
    assert!((at(&points, false, 130.0, 150.0) - 2.4).abs() < 1e-9);
    assert!(
        points
            .iter()
            .all(|&(p, _)| p <= 100.0 / 150.0 + 1e-9 || p >= 102.0 / 150.0)
    );
    // A stroke without pressure holds the width of the end node.
    let plain = [
        SpliceSpan::Kept {
            from: mm(0.0),
            to: mm(100.0),
        },
        SpliceSpan::New {
            length: mm(50.0),
            widths: None,
        },
    ];
    let points = profile_splice(&old(Some(&base)), &plain, false);
    assert!((at(&points, false, 140.0, 150.0) - 1.2).abs() < 1e-9);
    // Prepended: the new stretch first.
    let before = [
        SpliceSpan::New {
            length: mm(20.0),
            widths: Some(&stroke[..2]),
        },
        SpliceSpan::Kept {
            from: mm(0.0),
            to: mm(100.0),
        },
    ];
    let points = profile_splice(&old(Some(&base)), &before, false);
    kept_equal(&points, false, 120.0, (20.0, 0.0, 100.0));
}

#[test]
fn criterion_20_a_redraw_keeps_both_ends_and_goes_smoothly_between() {
    let base = wavy();
    let spans = [
        SpliceSpan::Kept {
            from: mm(0.0),
            to: mm(30.0),
        },
        SpliceSpan::New {
            length: mm(45.0),
            widths: None,
        },
        SpliceSpan::Kept {
            from: mm(70.0),
            to: mm(100.0),
        },
    ];
    let points = profile_splice(&old(Some(&base)), &spans, false);
    kept_equal(&points, false, 105.0, (0.0, 0.0, 30.0));
    kept_equal(&points, false, 105.0, (75.0, 70.0, 100.0));
    assert!(
        points
            .iter()
            .all(|&(p, _)| p <= 30.0 / 105.0 + 1e-9 || p >= 75.0 / 105.0 - 1e-9)
    );
}

#[test]
fn criterion_28_an_erased_piece_keeps_its_widths() {
    let base = wavy();
    let spans = [SpliceSpan::Kept {
        from: mm(20.0),
        to: mm(61.0),
    }];
    let points = profile_splice(&old(Some(&base)), &spans, false);
    kept_equal(&points, false, 41.0, (0.0, 20.0, 61.0));
}

#[test]
fn criterion_18_a_closed_result_is_periodic_with_a_point_at_zero() {
    let base = profile(&[(0.0, 1.0), (0.25, 1.6), (0.5, 0.6), (0.75, 1.3)], true);
    let stroke = [(mm(0.0), 1.0), (mm(8.0), 2.0), (mm(16.0), 1.0)];
    let spans = [
        SpliceSpan::Kept {
            from: mm(80.0),
            to: mm(20.0),
        },
        SpliceSpan::New {
            length: mm(16.0),
            widths: Some(&stroke),
        },
    ];
    let old = OldWidths {
        profile: Some(&base),
        length: mm(100.0),
        stroke_width: mm(2.0),
    };
    let points = profile_splice(&old, &spans, true);
    assert_eq!(points[0].0, 0.0);
    assert!(points.iter().all(|&(p, _)| (0.0..1.0).contains(&p)));
    let result = profile(&points, true);
    // The kept part round the old seam keeps its widths.
    for k in 0..=400 {
        let s = 80.0 + f64::from(k) * 0.1;
        let want = base.sample((s / 100.0).rem_euclid(1.0)).unwrap();
        let got = result.sample((s - 80.0) / 56.0).unwrap();
        assert!(((got - want) * 2.0).abs() <= 0.01, "at {s}");
    }
    // The new stretch's middle takes the stroke's width; the seam blends back.
    assert!((result.sample(48.0 / 56.0).unwrap() - 2.0).abs() < 1e-9);
}

#[test]
fn a_uniform_path_with_a_pressure_stroke_keeps_multiplier_one() {
    let stroke = [(mm(0.0), 0.4), (mm(20.0), 0.9), (mm(40.0), 0.4)];
    let spans = [
        SpliceSpan::Kept {
            from: mm(0.0),
            to: mm(100.0),
        },
        SpliceSpan::New {
            length: mm(40.0),
            widths: Some(&stroke),
        },
    ];
    let points = profile_splice(&old(None), &spans, false);
    assert!((at(&points, false, 50.0, 140.0) - 1.0).abs() < 1e-12);
    assert!((at(&points, false, 120.0, 140.0) - 0.9).abs() < 1e-9);
}
