//! Tester acceptance for `specs/qg91-machine-heads` criterion 26 (black-box, written before the
//! code was read): a head's spot size is a number from 0.01 to 2 mm with two decimals, rounded to
//! 0.01 mm; a value outside the range once rounded, or a value that is not a number, is refused.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_laser_core::SpotSize;

fn hundredths(mm: f64) -> Option<u16> {
    SpotSize::from_mm(mm).map(SpotSize::hundredths)
}

/// Criterion 26: the range ends are inclusive, 0.01 and 2 mm are valid.
#[test]
fn tester_mh26_range_ends_are_inclusive() {
    assert_eq!(hundredths(0.01), Some(1));
    assert_eq!(hundredths(2.0), Some(200));
    assert_eq!(SpotSize::from_mm(0.01).map(SpotSize::mm), Some(0.01));
}

/// Criterion 26: values just outside the range are refused.
#[test]
fn tester_mh26_just_outside_the_range_is_refused() {
    assert_eq!(hundredths(0.004), None, "rounds to 0.00");
    assert_eq!(hundredths(0.0), None);
    assert_eq!(hundredths(-0.01), None);
    assert_eq!(hundredths(2.006), None, "rounds to 2.01");
    assert_eq!(hundredths(2.5), None);
}

/// Criterion 26: two decimals; a third decimal is rounded to 0.01 mm before the range test.
#[test]
fn tester_mh26_rounds_to_two_decimals_before_the_range_test() {
    assert_eq!(hundredths(0.006), Some(1), "0.006 rounds up to 0.01");
    assert_eq!(hundredths(0.084), Some(8), "0.084 rounds to 0.08");
    assert_eq!(hundredths(2.004), Some(200), "2.004 rounds down to 2.00");
}

/// Criterion 26: numbers that are not finite are refused, never guessed.
#[test]
fn tester_mh26_non_finite_is_refused() {
    assert_eq!(hundredths(f64::NAN), None);
    assert_eq!(hundredths(f64::INFINITY), None);
    assert_eq!(hundredths(f64::NEG_INFINITY), None);
}

/// Criterion 26 and the step of the interval field: the stored hundredths map to the same mm.
#[test]
fn tester_mh26_hundredths_bounds_match_the_mm_range() {
    assert_eq!(SpotSize::from_hundredths(0).map(SpotSize::hundredths), None);
    assert_eq!(SpotSize::from_hundredths(1).map(SpotSize::mm), Some(0.01));
    assert_eq!(SpotSize::from_hundredths(200).map(SpotSize::mm), Some(2.0));
    assert_eq!(
        SpotSize::from_hundredths(201).map(SpotSize::hundredths),
        None
    );
}
