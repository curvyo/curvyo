#![allow(
    clippy::float_cmp,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::match_wildcard_for_single_variants,
    clippy::doc_markdown,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 12 (S12-C10) for `curvyo-library-core`: the measured power
//! scale is the one `correct` function with old, new and percent; hostile readings never give a
//! NaN, zero, negative or absurd proposal; a proposal is only a value, never stored here.
//! Written from the specification and ADR p4a3 before the implementation's tests were read.

use curvyo_library_core::{
    Change, Correction, MeasureError, Measurement, Outcome, Quantity, Watts, correct,
};

fn run(old: f64, measured: f64) -> Result<Outcome, MeasureError> {
    correct(&Measurement::meter_watts(Watts(old), Watts(measured)))
}

fn proposal(old: f64, measured: f64) -> Correction {
    match run(old, measured).unwrap() {
        Outcome::Propose(p) => p,
        other => panic!("{other:?}"),
    }
}

#[test]
fn s12_c10_old_new_and_percent() {
    let p = proposal(5.0, 4.4);
    assert_eq!(p.old, Quantity::Watts(Watts(5.0)));
    assert_eq!(p.new, Quantity::Watts(Watts(4.4)));
    let Change::Percent(pct) = p.change else {
        panic!("not a percent")
    };
    assert!((pct - -12.0).abs() < 1e-9, "{pct}");
    // Slice 14 (S14-C3) supersedes "never asked": a power change above 5 % needs a second reading.
    assert!(p.needs_second_entry);
    let p = proposal(10.0, 12.5);
    let Change::Percent(pct) = p.change else {
        panic!()
    };
    assert!((pct - 25.0).abs() < 1e-9);
}

#[test]
fn s12_c10_the_same_power_is_within_tolerance() {
    assert!(matches!(run(5.0, 5.0), Ok(Outcome::WithinTolerance { .. })));
    assert!(matches!(
        run(5.0, 5.04),
        Ok(Outcome::WithinTolerance { .. })
    ));
}

#[test]
fn s12_c10_hostile_numbers_never_give_a_proposal_that_is_nan_zero_negative_or_absurd() {
    let hostile = [
        0.0,
        -0.0,
        -1.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MIN_POSITIVE,
        1e-300,
        1e300,
        f64::MAX,
        0.04,
        2_000_000.0,
    ];
    for &m in &hostile {
        for &old in &[5.0, 0.0, -3.0, f64::NAN, f64::INFINITY, 1e-300] {
            if let Ok(Outcome::Propose(p)) = run(old, m) {
                let (Quantity::Watts(o), Quantity::Watts(n)) = (p.old, p.new) else {
                    panic!("not watts");
                };
                let Change::Percent(c) = p.change else {
                    panic!()
                };
                assert!(
                    n.0.is_finite() && n.0 > 0.0 && n.0 <= 1_000_000.0,
                    "old {old} measured {m}: new {n:?}"
                );
                assert!(o.0.is_finite() && o.0 > 0.0, "old {old}");
                assert!(c.is_finite(), "old {old} measured {m}: percent {c}");
            }
        }
    }
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(run(5.0, bad).is_err(), "measured {bad}");
        assert!(run(bad, 5.0).is_err(), "old {bad}");
    }
}
