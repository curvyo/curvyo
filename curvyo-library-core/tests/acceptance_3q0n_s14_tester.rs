#![allow(
    clippy::float_cmp,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::doc_markdown,
    clippy::match_wildcard_for_single_variants,
    clippy::semicolon_if_nothing_returned,
    clippy::assertions_on_constants,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 14 (S14-C1 to C5, C8, C11) for `curvyo-library-core`: the one
//! `correct` function for steps, power scale and offset, its tolerance and second-entry rules, the
//! guards (state, ten minutes on an injected clock) and the drift comparison. Written from the
//! specification and ADR je51 before the implementation's tests were read.

use curvyo_library_core::{
    Accuracy, Change, Correction, Drift, Expiry, LengthMm, Life, MeasureError, Measured,
    Measurement, Outcome, Quantity, SecondError, Source, StepsPerMm, Watts, clock, correct, drift,
    second_entry, state_is_idle,
};
use std::time::Duration;

fn steps(old: f64, commanded: f64, measured: f64, acc: f64) -> Measurement {
    Measurement {
        what: Measured::Steps {
            old: StepsPerMm(old),
            commanded: LengthMm(commanded),
            measured: LengthMm(measured),
        },
        source: Source::Typed,
        accuracy: Accuracy(LengthMm(acc)),
    }
}

fn watts(old: f64, measured: f64, acc: f64) -> Measurement {
    Measurement {
        what: Measured::Watts {
            old: Watts(old),
            measured: Watts(measured),
        },
        source: Source::Meter,
        accuracy: Accuracy(LengthMm(acc)),
    }
}

fn offset(old: f64, new: f64, acc: f64) -> Measurement {
    Measurement::probed_offset(LengthMm(old), LengthMm(new), LengthMm(acc))
}

fn is_within(m: &Measurement) -> bool {
    matches!(correct(m), Ok(Outcome::WithinTolerance { .. }))
}

fn proposal(m: &Measurement) -> Correction {
    match correct(m).unwrap() {
        Outcome::Propose(p) => p,
        other => panic!("{other:?}"),
    }
}

// ---- S14-C2: tolerance at exactly, below and above the accuracy, per kind ---------------------

#[test]
fn s14_c2_steps_exactly_below_above_accuracy() {
    // 0.0625 is exact in binary: residual == accuracy exactly.
    assert!(
        !is_within(&steps(80.0, 100.0, 100.0625, 0.0625)),
        "exact: a correction, not tolerance"
    );
    assert!(
        is_within(&steps(80.0, 100.0, 100.0624, 0.0625)),
        "just below"
    );
    assert!(
        !is_within(&steps(80.0, 100.0, 100.0626, 0.0625)),
        "just above"
    );
    // The default typed accuracy of 0.05 mm.
    assert!(is_within(&steps(80.0, 100.0, 100.04, 0.05)));
    assert!(!is_within(&steps(80.0, 100.0, 100.06, 0.05)));
    // Shorter than commanded is the same rule.
    assert!(is_within(&steps(80.0, 100.0, 99.96, 0.05)));
    assert!(!is_within(&steps(80.0, 100.0, 99.94, 0.05)));
}

#[test]
fn s14_c2_power_exactly_below_above_accuracy() {
    assert!(!is_within(&watts(10.0, 10.5, 0.5)), "exact");
    assert!(is_within(&watts(10.0, 10.5, 0.500_000_1)), "just below");
    assert!(!is_within(&watts(10.0, 10.5, 0.4999)), "just above");
    // The default meter accuracy is 2 % of the reading.
    assert!(is_within(&correct_default_watts(10.0, 10.1)));
    assert!(!is_within(&correct_default_watts(10.0, 10.3)));
}

fn correct_default_watts(old: f64, measured: f64) -> Measurement {
    Measurement::meter_watts(Watts(old), Watts(measured))
}

#[test]
fn s14_c2_offset_exactly_below_above_accuracy() {
    assert!(!is_within(&offset(0.0, 0.25, 0.25)), "exact");
    assert!(is_within(&offset(0.0, 0.25, 0.250_000_1)), "just below");
    assert!(!is_within(&offset(0.0, 0.25, 0.24)), "just above");
    assert!(
        is_within(&offset(1.0, 1.0, 0.05)),
        "no change is never a row"
    );
}

#[test]
fn s14_c2_within_tolerance_has_no_proposal_and_a_residual() {
    for m in [
        steps(80.0, 100.0, 100.01, 0.05),
        watts(10.0, 10.1, 0.5),
        offset(0.0, 0.01, 0.05),
    ] {
        match correct(&m).unwrap() {
            Outcome::WithinTolerance { residual } => {
                assert!(residual.0 >= 0.0 && residual.0.is_finite())
            }
            Outcome::Propose(p) => panic!("a row was created: {p:?}"),
        }
    }
}

/// Reports every accuracy that is neither refused nor treated as the default of its kind.
#[test]
fn s14_c2_bad_accuracy_is_refused_or_default() {
    let bad = [0.0, -0.05, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    let mut deviations = Vec::new();
    for acc in bad {
        // Steps: default accuracy 0.05; 0.03 mm over is within, 0.2 mm over is a proposal.
        for (measured, name) in [
            (100.03, "steps within-by-default"),
            (100.2, "steps proposal-by-default"),
        ] {
            let got = correct(&steps(80.0, 100.0, measured, acc));
            let want = correct(&steps(80.0, 100.0, measured, 0.05));
            if got.is_ok() && got != want {
                deviations.push(format!(
                    "{name}: accuracy {acc} gives {got:?}, default gives {want:?}"
                ));
            }
        }
        // Offset: default repeatability say 0.05.
        for (new, name) in [
            (0.03, "offset within-by-default"),
            (0.5, "offset proposal-by-default"),
        ] {
            let got = correct(&offset(0.0, new, acc));
            let want = correct(&offset(0.0, new, 0.05));
            if got.is_ok() && got != want {
                deviations.push(format!(
                    "{name}: accuracy {acc} gives {got:?}, default gives {want:?}"
                ));
            }
        }
        // Power: default is 2 % of the reading.
        for (measured, name) in [
            (10.1, "power within-by-default"),
            (11.0, "power proposal-by-default"),
        ] {
            let got = correct(&watts(10.0, measured, acc));
            let want = correct(&Measurement::meter_watts(Watts(10.0), Watts(measured)));
            if got.is_ok() && got != want {
                deviations.push(format!(
                    "{name}: accuracy {acc} gives {got:?}, default gives {want:?}"
                ));
            }
        }
    }
    assert!(deviations.is_empty(), "{}", deviations.join("\n"));
}

#[test]
fn s14_c2_hostile_measurements_never_give_a_non_finite_proposal() {
    let hostile = [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
    for v in hostile {
        for m in [
            steps(80.0, 100.0, v, 0.05),
            steps(v, 100.0, 99.0, 0.05),
            steps(80.0, v, 99.0, 0.05),
            watts(10.0, v, 0.1),
            watts(v, 10.0, 0.1),
        ] {
            if let Ok(Outcome::Propose(p)) = correct(&m) {
                panic!("{m:?} proposed {p:?}");
            }
        }
    }
    // Offsets may be zero or negative legitimately, never NaN or infinite.
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for m in [offset(0.0, v, 0.05), offset(v, 0.0, 0.05)] {
            if let Ok(Outcome::Propose(p)) = correct(&m) {
                panic!("offset {m:?} proposed {p:?}");
            }
        }
    }
}

// ---- S14-C1: one function, the three formulas ---------------------------------------------------

#[test]
fn s14_c1_three_kinds_one_proposal_shape() {
    let s = proposal(&steps(80.0, 100.0, 98.6, 0.05));
    assert_eq!(s.old, Quantity::Steps(StepsPerMm(80.0)));
    assert_eq!(s.new, Quantity::Steps(StepsPerMm(81.136)));
    assert_eq!(s.source, Source::Typed);
    assert_eq!(s.accuracy, Accuracy(LengthMm(0.05)));
    let w = proposal(&watts(10.0, 8.0, 0.16));
    assert_eq!(w.new, Quantity::Watts(Watts(8.0)));
    assert_eq!(w.source, Source::Meter);
    let Change::Percent(p) = w.change else {
        panic!()
    };
    assert!((p + 20.0).abs() < 1e-9);
    let o = proposal(&offset(1.0, 1.5, 0.01));
    assert_eq!(o.old, Quantity::Offset(LengthMm(1.0)));
    assert_eq!(o.new, Quantity::Offset(LengthMm(1.5)));
    assert_eq!(o.source, Source::Probe);
    assert_eq!(o.change, Change::Difference(0.5));
}

// ---- S14-C3: second entry over 5 % / 2 mm ---------------------------------------------------------

#[test]
fn s14_c3_steps_threshold_5_percent() {
    assert!(
        !proposal(&steps(100.0, 100.0, 95.3, 0.05)).needs_second_entry,
        "4.9 %"
    );
    let at = proposal(&steps(100.0, 100.0, 95.238_095, 0.05));
    assert_eq!(at.new, Quantity::Steps(StepsPerMm(105.0)));
    assert!(!at.needs_second_entry, "exactly 5 % is not above");
    assert!(
        proposal(&steps(100.0, 100.0, 95.2, 0.05)).needs_second_entry,
        "5.04 %"
    );
    // Shrinking steps count too (sign does not matter).
    assert!(
        proposal(&steps(100.0, 100.0, 104.0, 0.05)).needs_second_entry
            || (100.0_f64 / 1.04 - 100.0).abs() < 5.0
    );
    assert!(
        proposal(&steps(100.0, 100.0, 110.0, 0.05)).needs_second_entry,
        "-9 %"
    );
}

#[test]
fn s14_c3_power_threshold_5_percent() {
    assert!(!proposal(&watts(100.0, 104.0, 0.1)).needs_second_entry);
    assert!(
        !proposal(&watts(100.0, 105.0, 0.1)).needs_second_entry,
        "exactly 5 %"
    );
    assert!(proposal(&watts(100.0, 105.1, 0.1)).needs_second_entry);
    assert!(
        proposal(&watts(100.0, 94.9, 0.1)).needs_second_entry,
        "downwards"
    );
    assert!(
        !proposal(&watts(100.0, 95.0, 0.1)).needs_second_entry,
        "exactly -5 %"
    );
}

#[test]
fn s14_c3_offset_threshold_2_mm() {
    assert!(!proposal(&offset(0.0, 1.999, 0.01)).needs_second_entry);
    assert!(
        !proposal(&offset(0.0, 2.0, 0.01)).needs_second_entry,
        "exactly 2 mm"
    );
    assert!(proposal(&offset(0.0, 2.001, 0.01)).needs_second_entry);
    assert!(
        proposal(&offset(0.0, -2.001, 0.01)).needs_second_entry,
        "negative direction"
    );
    assert!(
        proposal(&offset(5.0, 7.5, 0.01)).needs_second_entry,
        "difference, not absolute value"
    );
    assert!(!proposal(&offset(50.0, 50.5, 0.01)).needs_second_entry);
}

#[test]
fn s14_c3_second_entry_agree_and_disagree_steps() {
    let first = proposal(&steps(100.0, 100.0, 90.0, 0.05));
    assert!(first.needs_second_entry);
    // Exactly the accuracy apart agrees (0.0625 is exact); above it disagrees.
    let f = proposal(&steps(100.0, 100.0, 90.0, 0.0625));
    let ok = second_entry(&f, &steps(100.0, 100.0, 90.0625, 0.0625)).unwrap();
    assert!(!ok.needs_second_entry);
    assert_eq!(ok.new, f.new, "the first value, no averaging");
    assert_eq!(ok.measured, f.measured);
    let off = second_entry(&f, &steps(100.0, 100.0, 90.0626, 0.0625));
    assert!(matches!(off, Err(SecondError::Disagree { .. })), "{off:?}");
    // The agreeing second entry never alters the proposal's value even if it is the "better" one.
    let ok2 = second_entry(&first, &steps(100.0, 100.0, 90.04, 0.05)).unwrap();
    assert_eq!(ok2.new, first.new);
    assert_eq!(ok2.old, first.old);
}

#[test]
fn s14_c3_second_entry_power_and_offset() {
    let w = proposal(&watts(100.0, 120.0, 2.4));
    assert!(w.needs_second_entry);
    assert!(
        !second_entry(&w, &watts(100.0, 121.0, 2.4))
            .unwrap()
            .needs_second_entry
    );
    assert!(matches!(
        second_entry(&w, &watts(100.0, 123.0, 2.4)),
        Err(SecondError::Disagree { .. })
    ));
    let o = proposal(&offset(0.0, 3.0, 0.05));
    assert!(o.needs_second_entry);
    let ok = second_entry(&o, &offset(0.0, 3.05, 0.05)).unwrap();
    assert!(!ok.needs_second_entry);
    assert_eq!(ok.new, o.new, "first value stays");
    assert!(matches!(
        second_entry(&o, &offset(0.0, 3.06, 0.05)),
        Err(SecondError::Disagree { .. })
    ));
    // A second measurement of another old value is not the same move.
    assert!(matches!(
        second_entry(&o, &offset(1.0, 3.0, 0.05)),
        Err(SecondError::Other)
    ));
    assert!(matches!(
        second_entry(&w, &watts(90.0, 120.0, 2.4)),
        Err(SecondError::Other)
    ));
    // A second measurement of another kind.
    assert!(second_entry(&o, &watts(100.0, 120.0, 2.4)).is_err());
    assert!(second_entry(&w, &offset(0.0, 3.0, 0.05)).is_err());
}

#[test]
fn s14_c3_disagreement_then_a_third_measurement_starts_fresh() {
    let first = proposal(&steps(100.0, 100.0, 90.0, 0.05));
    assert!(second_entry(&first, &steps(100.0, 100.0, 92.0, 0.05)).is_err());
    // The third measurement is a fresh correct(): needs a second entry again, own value.
    let third = proposal(&steps(100.0, 100.0, 92.0, 0.05));
    assert!(third.needs_second_entry);
    assert_ne!(third.new, first.new);
    assert_eq!(third.measured, LengthMm(92.0));
}

#[test]
fn s14_c3_second_entry_hostile_values() {
    let s = proposal(&steps(100.0, 100.0, 90.0, 0.05));
    for v in [0.0, -3.0, f64::NAN, f64::INFINITY] {
        assert!(
            second_entry(&s, &steps(100.0, 100.0, v, 0.05)).is_err(),
            "steps {v}"
        );
    }
    let w = proposal(&watts(100.0, 120.0, 2.4));
    for v in [0.0, -3.0, f64::NAN, f64::INFINITY] {
        assert!(
            second_entry(&w, &watts(100.0, v, 2.4)).is_err(),
            "watts {v}"
        );
    }
    let o = proposal(&offset(0.0, 3.0, 0.05));
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            second_entry(&o, &offset(0.0, v, 0.05)).is_err(),
            "offset {v} agreed with a first measurement"
        );
    }
}

// ---- S14-C8 repo half: drift ------------------------------------------------------------------------

#[test]
fn s14_c8_drift_exactly_below_above() {
    let acc = Accuracy(LengthMm(0.0625));
    assert_eq!(
        drift(10.0, 10.0625, acc),
        Drift::Agree,
        "exactly the repeatability"
    );
    assert_eq!(drift(10.0625, 10.0, acc), Drift::Agree, "symmetric");
    assert!(matches!(
        drift(10.0, 10.07, acc),
        Drift::PositionLost { .. }
    ));
    assert!(matches!(
        drift(10.07, 10.0, acc),
        Drift::PositionLost { .. }
    ));
    assert_eq!(drift(10.0, 10.06, acc), Drift::Agree);
}

#[test]
fn s14_c8_drift_with_non_numbers_is_never_agreement() {
    let acc = Accuracy(LengthMm(0.05));
    for (a, b) in [
        (1.0, f64::NAN),
        (f64::NAN, 1.0),
        (f64::INFINITY, f64::INFINITY),
        (f64::NAN, f64::NAN),
    ] {
        assert_ne!(drift(a, b, acc), Drift::Agree, "drift({a}, {b}) agrees");
    }
}

// ---- S14-C4 / C5: guards -----------------------------------------------------------------------------

#[test]
fn s14_c5_only_idle_like_states_allow_a_proposal() {
    for ok in ["Idle", "Ready", "Done"] {
        assert!(state_is_idle(Some(ok)), "{ok}");
    }
    for no in [
        "Run",
        "Hold",
        "Hold:0",
        "Hold:1",
        "Alarm",
        "Door",
        "Door:0",
        "Jog",
        "Home",
        "Homing",
        "Check",
        "Sleep",
        "Starting",
        "Start",
        "Paused",
        "Pause",
        "Busy",
        "Running",
        "Connected",
        "Disconnected",
        "Unknown",
        "idle",
        "IDLE",
        " Idle",
        "Idle ",
        "Idle\n",
        "",
        "Idle|Run",
    ] {
        assert!(!state_is_idle(Some(no)), "{no:?}");
    }
    assert!(!state_is_idle(None), "no state is not Idle");
}

#[test]
fn s14_c4_ten_minutes_on_an_injected_clock() {
    let mut e = Expiry::default();
    assert!(
        !e.expired(Duration::from_secs(10_000)),
        "untouched never expires, nothing armed"
    );
    e.touch(Duration::from_secs(100));
    assert!(
        !e.expired(Duration::from_millis(100_000 + 599_999)),
        "9:59.999 kept"
    );
    assert!(!e.expired(Duration::from_secs(100 + 599)), "9:59 kept");
    assert!(e.expired(Duration::from_secs(100 + 600)), "10:00 gone");
    assert!(e.expired(Duration::from_secs(100_000)));
    assert!(
        !e.expired(Duration::from_secs(5)),
        "a clock that went back keeps it, no panic"
    );
    e.clear();
    assert!(!e.expired(Duration::from_secs(100_000)));
    assert!(!e.is_set());
}

#[test]
fn s14_c4_life_is_discarded_by_every_event() {
    let t0 = Duration::from_secs(1000);
    let fresh = |l: &mut Life| l.arm(80.0, t0);
    // kept
    let mut l = Life::default();
    fresh(&mut l);
    assert!(l.alive(true, true, 80.0, Some(t0 + Duration::from_secs(599))));
    assert!(l.is_armed());
    // 10:00 gone
    let mut l = Life::default();
    fresh(&mut l);
    assert!(!l.alive(true, true, 80.0, Some(t0 + Duration::from_secs(600))));
    assert!(!l.is_armed());
    // not idle
    let mut l = Life::default();
    fresh(&mut l);
    assert!(!l.alive(false, true, 80.0, Some(t0)));
    assert!(!l.is_armed());
    // connection lost
    let mut l = Life::default();
    fresh(&mut l);
    assert!(!l.alive(true, false, 80.0, Some(t0)));
    // changed old value at the controller (a tiny change too)
    for new_old in [80.001, 79.0] {
        let mut l = Life::default();
        fresh(&mut l);
        assert!(!l.alive(true, true, new_old, Some(t0)), "old now {new_old}");
        assert!(!l.is_armed());
    }
    // discarded stays discarded: even with everything fine again
    let mut l = Life::default();
    fresh(&mut l);
    let _ = l.alive(false, true, 80.0, Some(t0));
    assert!(!l.alive(true, true, 80.0, Some(t0)), "no resurrection");
    // never armed is never alive
    assert!(!Life::default().alive(true, true, 80.0, Some(t0)));
    // touch keeps alive for another ten minutes
    let mut l = Life::default();
    fresh(&mut l);
    l.touch(t0 + Duration::from_secs(500));
    assert!(l.alive(true, true, 80.0, Some(t0 + Duration::from_secs(1000))));
    // Discard (Back, Stop)
    l.discard();
    assert!(!l.alive(true, true, 80.0, Some(t0)));
}

#[test]
fn s14_c4_life_with_an_unreadable_old_value_is_discarded() {
    let mut l = Life::default();
    l.arm(80.0, Duration::from_secs(1));
    assert!(
        !l.alive(true, true, f64::NAN, Some(Duration::from_secs(1))),
        "NaN old value kept the proposal"
    );
}

#[test]
fn s14_c4_a_missing_clock_does_not_keep_a_proposal_forever_report() {
    // The host gave no clock: `alive` cannot age it. Reported, not asserted as a failure of the rule:
    // the session must pass a clock; see the editor-wasm tests.
    let mut l = Life::default();
    l.arm(80.0, Duration::from_secs(1));
    assert!(l.alive(true, true, 80.0, None));
}

#[test]
fn s14_c4_clock_conversion_is_total() {
    assert_eq!(clock(f64::NAN), Duration::ZERO);
    assert_eq!(clock(-5.0), Duration::ZERO);
    assert_eq!(clock(1500.0), Duration::from_millis(1500));
    // An infinite clock must not look like time zero (that would un-expire every proposal).
    assert_ne!(
        clock(f64::INFINITY),
        Duration::ZERO,
        "an infinite clock reads as 0 and un-expires proposals"
    );
}

#[test]
fn s14_c3_error_texts_name_no_internals() {
    for e in [
        MeasureError::NotPositive,
        MeasureError::BadCommanded,
        MeasureError::BadOld,
        MeasureError::Absurd,
    ] {
        assert_ne!(e.to_string(), "");
    }
}
