use super::*;

fn m(old: f64, c: f64, measured: f64) -> Measurement {
    Measurement::typed_steps(StepsPerMm(old), LengthMm(c), LengthMm(measured))
}

fn proposal(old: f64, c: f64, measured: f64) -> Proposal {
    match correct(&m(old, c, measured)).unwrap() {
        Outcome::Propose(p) => p,
        Outcome::WithinTolerance { .. } => panic!("expected a proposal"),
    }
}

fn new_of(p: &Proposal) -> f64 {
    p.steps().unwrap().1
}

#[test]
fn s11_c1_golden_table_of_the_formula_per_axis() {
    // (axis, old, commanded, measured, expected): m = c, 2 % short, 2 % long.
    let table = [
        ("X", 800.0, 100.0, 100.0, 800.0),
        ("X", 800.0, 100.0, 98.0, 816.327),
        ("X", 800.0, 100.0, 102.0, 784.314),
        ("Y", 250.0, 100.0, 100.0, 250.0),
        ("Y", 250.0, 100.0, 98.0, 255.102),
        ("Y", 250.0, 100.0, 102.0, 245.098),
        ("Z", 400.0, 10.0, 10.0, 400.0),
        ("Z", 400.0, 10.0, 9.8, 408.163),
        ("Z", 400.0, 10.0, 10.2, 392.157),
    ];
    for (axis, old, c, measured, expected) in table {
        assert!(
            (steps_formula(old, c, measured) - expected).abs() < 1e-9,
            "{axis} {old} {c} {measured}"
        );
    }
}

#[test]
fn s11_c1_a_measurement_equal_to_the_command_is_within_tolerance_and_a_close_one_too() {
    assert!(matches!(
        correct(&m(800.0, 100.0, 100.0)),
        Ok(Outcome::WithinTolerance { .. })
    ));
    assert!(matches!(
        correct(&m(800.0, 100.0, 100.04)),
        Ok(Outcome::WithinTolerance { .. })
    ));
    assert!(matches!(
        correct(&m(800.0, 100.0, 100.06)),
        Ok(Outcome::Propose(_))
    ));
}

#[test]
fn s11_c1_the_proposal_is_rounded_to_three_decimals_and_the_percent_follows_the_rounded_value() {
    let p = proposal(800.0, 100.0, 98.6);
    assert!((new_of(&p) - 811.359).abs() < 1e-9);
    let percent = p.percent();
    assert!((percent - (811.359 - 800.0) / 800.0 * 100.0).abs() < 1e-12);
    assert_eq!(percent_text(percent), "+1.42 %");
    assert_eq!(steps_text(new_of(&p)), "811.359");
    assert_eq!(percent_text(-4.5), "\u{2212}4.50 %");
    assert!(!p.needs_second_entry);
    assert!(!p.far);
}

#[test]
fn s11_c2_zero_negative_and_not_a_number_are_refused_with_no_proposal() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            correct(&m(800.0, 100.0, bad)),
            Err(MeasureError::NotPositive)
        );
    }
    assert_eq!(
        correct(&m(800.0, 0.0, 100.0)),
        Err(MeasureError::BadCommanded)
    );
    assert_eq!(
        correct(&m(800.0, -5.0, 100.0)),
        Err(MeasureError::BadCommanded)
    );
    assert_eq!(correct(&m(0.0, 100.0, 90.0)), Err(MeasureError::BadOld));
    assert_eq!(
        correct(&m(f64::NAN, 100.0, 90.0)),
        Err(MeasureError::BadOld)
    );
}

#[test]
fn s11_c2_absurd_ratios_are_flagged_far_not_refused_unless_the_result_cannot_be_stored() {
    let short = proposal(800.0, 100.0, 30.0);
    assert!(short.far && short.needs_second_entry);
    assert!((new_of(&short) - 2666.667).abs() < 1e-9);
    let long = proposal(800.0, 100.0, 250.0);
    assert!(long.far);
    let edge = proposal(800.0, 100.0, 50.0);
    assert!(!edge.far);
    // A tiny positive measurement is far; one that overflows or rounds to 0.000 is refused.
    assert!(proposal(800.0, 100.0, 0.5).far);
    assert_eq!(correct(&m(800.0, 100.0, 1e-3)), Err(MeasureError::Absurd));
    assert_eq!(correct(&m(800.0, 100.0, 1e-300)), Err(MeasureError::Absurd));
    assert_eq!(correct(&m(1e-3, 1.0, 1e9)), Err(MeasureError::Absurd));
}

#[test]
fn a_correction_above_five_percent_needs_a_second_entry_that_agrees() {
    let first = proposal(800.0, 100.0, 90.0);
    assert!(first.needs_second_entry);
    let agreed = second_entry(&first, &m(800.0, 100.0, 90.03)).unwrap();
    assert!(!agreed.needs_second_entry);
    assert_eq!(agreed.new, first.new);
    match second_entry(&first, &m(800.0, 100.0, 90.3)) {
        Err(SecondError::Disagree { difference }) => assert!((difference.0 - 0.3).abs() < 1e-9),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        second_entry(&first, &m(800.0, 100.0, 0.0)),
        Err(SecondError::Measure(MeasureError::NotPositive))
    );
    assert_eq!(
        second_entry(&first, &m(801.0, 100.0, 90.0)),
        Err(SecondError::Other)
    );
}

#[test]
fn an_old_value_that_is_no_sane_steps_per_mm_is_refused() {
    for old in [
        f64::MIN_POSITIVE,
        5e-324,
        0.0,
        -1.0,
        f64::NAN,
        f64::INFINITY,
        0.0009,
    ] {
        assert_eq!(
            correct(&m(old, 100.0, 90.0)),
            Err(MeasureError::BadOld),
            "{old}"
        );
    }
}

#[test]
fn a_rounded_value_equal_to_the_old_one_is_within_tolerance() {
    let accurate = Measurement {
        accuracy: Accuracy(LengthMm(0.0001)),
        ..m(250.0, 100_000.0, 100_000.0 + 0.06)
    };
    assert!(matches!(
        correct(&accurate),
        Ok(Outcome::WithinTolerance { .. })
    ));
}

fn watts(old: f64, measured: f64) -> Result<Outcome, MeasureError> {
    correct(&Measurement::meter_watts(Watts(old), Watts(measured)))
}

#[test]
fn s12_c10_the_power_scale_is_the_reading_rounded_to_a_tenth_with_both_values() {
    let Outcome::Propose(p) = watts(40.0, 38.24).unwrap() else {
        panic!("a proposal")
    };
    assert_eq!(p.watts(), Some((40.0, 38.2)));
    assert_eq!(p.steps(), None);
    assert_eq!(p.source.words(), "From the power meter readings");
    assert!((p.percent() - -4.5).abs() < 1e-9);
    assert!(!p.needs_second_entry);
}

#[test]
fn s12_c10_a_reading_that_rounds_to_the_old_value_changes_nothing() {
    assert!(matches!(
        watts(40.0, 40.04).unwrap(),
        Outcome::WithinTolerance { .. }
    ));
}

#[test]
fn s12_c10_a_reading_that_is_not_a_positive_number_gives_no_proposal() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(watts(40.0, bad), Err(MeasureError::NotPositive), "{bad}");
    }
    assert_eq!(watts(0.0, 10.0), Err(MeasureError::BadOld));
    assert_eq!(watts(f64::NAN, 10.0), Err(MeasureError::BadOld));
    assert_eq!(watts(40.0, 2.0e6), Err(MeasureError::Absurd));
}

#[test]
fn s16_c08_the_offset_kind_proposes_the_difference_and_names_the_probe() {
    let m = Measurement::probed_offset(LengthMm(-257.4), LengthMm(-249.9884), LengthMm(0.05));
    let Outcome::Propose(p) = correct(&m).unwrap() else {
        panic!("a proposal");
    };
    assert_eq!(p.offset(), Some((-257.4, -249.988)));
    assert!((p.difference().unwrap() - 7.412).abs() < 1e-9);
    assert_eq!(p.source, Source::Probe);
    assert_eq!(p.source.words(), "From the probe");
    assert_eq!(p.accuracy.0, LengthMm(0.05));
    // 7.4 mm is above the 2 mm of S14-C3
    assert!(p.needs_second_entry);
    // an offset that rounds to the old one proposes nothing
    let same = Measurement::probed_offset(LengthMm(10.0), LengthMm(10.0004), LengthMm(0.05));
    assert!(matches!(
        correct(&same).unwrap(),
        Outcome::WithinTolerance { .. }
    ));
}

#[test]
fn s14_c3_a_typed_second_entry_may_equal_the_first() {
    // Proposal: the maker's typed second value is his statement; it may be the same number
    // (re-sent or typed twice). It is the maker's, not a replay: only a probe's own replay never
    // counts, and that is the session's (an unfinished cycle gives no second run).
    let first = proposal(100.0, 100.0, 90.0);
    let agreed = second_entry(&first, &m(100.0, 100.0, 90.0)).unwrap();
    assert!(!agreed.needs_second_entry);
    let w = match correct(&Measurement::meter_watts(Watts(100.0), Watts(120.0))).unwrap() {
        Outcome::Propose(p) => p,
        Outcome::WithinTolerance { .. } => panic!("expected a proposal"),
    };
    let again = Measurement::meter_watts(Watts(100.0), Watts(120.0));
    assert!(!second_entry(&w, &again).unwrap().needs_second_entry);
}

#[test]
fn s14_c2_numbers_are_checked_once_at_the_boundary() {
    for acc in [0.0, -0.05, f64::NAN, f64::INFINITY] {
        let mut bad = m(80.0, 100.0, 99.0);
        bad.accuracy = Accuracy(LengthMm(acc));
        assert_eq!(correct(&bad), Err(MeasureError::BadAccuracy), "{acc}");
    }
    let huge = Measurement::probed_offset(LengthMm(0.0), LengthMm(1e300), LengthMm(0.05));
    assert_eq!(correct(&huge), Err(MeasureError::NotFinite));
    let nan = Measurement::probed_offset(LengthMm(f64::NAN), LengthMm(1.0), LengthMm(0.05));
    assert_eq!(correct(&nan), Err(MeasureError::NotFinite));
    // Exactly the accuracy is not smaller than it, whatever the float noise of the subtraction.
    assert!(matches!(
        correct(&m(80.0, 100.0, 100.05)),
        Ok(Outcome::Propose(_))
    ));
    assert!(matches!(
        correct(&m(80.0, 100.0, 100.04)),
        Ok(Outcome::WithinTolerance { .. })
    ));
}

#[test]
fn s14_c4_an_unreadable_old_value_or_clock_ends_the_proposal() {
    use std::time::Duration;
    assert!(!clock_is_sane(f64::NAN) && !clock_is_sane(-1.0) && !clock_is_sane(f64::INFINITY));
    assert!(clock_is_sane(0.0) && clock_is_sane(1500.0));
    assert_eq!(clock(f64::INFINITY), Duration::MAX);
    let mut life = Life::default();
    life.arm(80.0, Duration::from_secs(1));
    assert!(!life.alive(true, true, f64::INFINITY, Some(Duration::from_secs(1))));
}
