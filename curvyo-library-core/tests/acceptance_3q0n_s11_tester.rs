#![allow(
    clippy::float_cmp,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::cast_precision_loss,
    clippy::clone_on_copy,
    clippy::unchecked_time_subtraction,
    clippy::doc_markdown,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 11 (axis calibration) for `curvyo-library-core`: S11-C1
//! (the one function, golden table), S11-C2 (refusals, "far", second entry), S11-C9 (discards) and
//! the pure step. Written from the specification and ADRs p4a3 and je51 before the
//! implementation's own tests were read (playbook: tester). The attack: hostile numbers never give
//! a NaN, zero, negative or absurd proposal; above 5 % the press needs an agreeing second entry.

use std::time::Duration;

use curvyo_library_core::{
    Axis, CalAction, CalEvent, CalPhase, CalResult, CalibrateRun, Correction, Fact, IDLE_LIMIT,
    LengthMm, MeasureError, Measurement, Outcome, SecondError, StepsPerMm, correct, round3,
    second_entry,
};

fn t(s: u64) -> Duration {
    Duration::from_secs(s)
}

fn run(old: f64, c: f64, m: f64) -> Result<Outcome, MeasureError> {
    correct(&Measurement::typed_steps(
        StepsPerMm(old),
        LengthMm(c),
        LengthMm(m),
    ))
}

fn proposal(old: f64, c: f64, m: f64) -> Correction {
    match run(old, c, m).unwrap() {
        Outcome::Propose(p) => p,
        Outcome::WithinTolerance { .. } => panic!("expected a proposal for {old} {c} {m}"),
    }
}

fn again(old: f64, c: f64, m: f64) -> Measurement {
    Measurement::typed_steps(StepsPerMm(old), LengthMm(c), LengthMm(m))
}

// S11-C1 ---------------------------------------------------------------------------------------

#[test]
fn s11_c1_golden_table_x_y_z() {
    // (old, commanded, measured, expected)
    let table = [
        (250.0, 100.0, 98.0, 255.102),
        (250.0, 100.0, 102.0, 245.098),
        (800.0, 100.0, 98.0, 816.327),
        (800.0, 100.0, 102.0, 784.314),
        (400.0, 10.0, 9.8, 408.163),
        (400.0, 10.0, 10.2, 392.157),
        (250.0, 100.0, 90.0, 277.778),
    ];
    for (old, c, m, want) in table {
        let p = proposal(old, c, m);
        let (o, n) = p.steps().unwrap();
        assert_eq!(o, old);
        assert_eq!(n, want, "{old} {c} {m}");
    }
}

#[test]
fn s11_c1_measured_equals_commanded_is_within_tolerance() {
    for (old, c) in [(250.0, 100.0), (800.0, 100.0), (400.0, 10.0)] {
        assert!(matches!(
            run(old, c, c).unwrap(),
            Outcome::WithinTolerance { .. }
        ));
    }
}

#[test]
fn s11_c1_within_tolerance_edge() {
    assert!(matches!(
        run(250.0, 100.0, 100.04).unwrap(),
        Outcome::WithinTolerance { .. }
    ));
    assert!(matches!(
        run(250.0, 100.0, 99.96).unwrap(),
        Outcome::WithinTolerance { .. }
    ));
    assert!(matches!(
        run(250.0, 100.0, 100.06).unwrap(),
        Outcome::Propose(_)
    ));
    assert!(matches!(
        run(250.0, 100.0, 99.9).unwrap(),
        Outcome::Propose(_)
    ));
}

#[test]
fn s11_c1_three_decimals_only() {
    for (old, c, m) in [
        (250.0, 100.0, 97.3),
        (333.333, 77.7, 76.1),
        (80.0, 3.0, 2.9),
    ] {
        let (_, n) = proposal(old, c, m).steps().unwrap();
        assert_eq!(n, round3(n), "{n} has more than three decimals");
    }
}

// S11-C2 ---------------------------------------------------------------------------------------

#[test]
fn s11_c2_refuses_nonsense_measured() {
    for m in [
        0.0,
        -0.0,
        -1.0,
        -100.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MIN,
    ] {
        assert!(
            run(250.0, 100.0, m).is_err(),
            "measured {m} must be refused"
        );
    }
}

#[test]
fn s11_c2_hostile_sweep_never_proposes_nonsense() {
    let specials = [
        0.0,
        -0.0,
        -1.0,
        1e-300,
        1e-9,
        0.001,
        0.01,
        0.05,
        1.0,
        10.0,
        100.0,
        1e3,
        1e6,
        1e9,
        1e300,
        f64::MAX,
        f64::MIN_POSITIVE,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    let mut proposals = 0_u32;
    for &old in &specials {
        for &c in &specials {
            for &m in &specials {
                match run(old, c, m) {
                    Ok(Outcome::Propose(p)) => {
                        proposals += 1;
                        let (o, n) = p.steps().unwrap();
                        assert!(n.is_finite() && n > 0.0, "new {n} from {old} {c} {m}");
                        assert!(n <= 1_000_000.0, "absurd new {n} from {old} {c} {m}");
                        assert_eq!(o, old);
                        assert_eq!(n, round3(n));
                    }
                    Ok(Outcome::WithinTolerance { residual }) => {
                        assert!(residual.0.is_finite() && residual.0 >= 0.0);
                        assert!(old.is_finite() && old > 0.0);
                    }
                    Err(_) => {}
                }
            }
        }
    }
    assert!(proposals > 0);
}

#[test]
fn s11_c2_bad_old_and_commanded_refused() {
    for old in [0.0, -250.0, f64::NAN, f64::INFINITY] {
        assert!(run(old, 100.0, 98.0).is_err(), "old {old}");
    }
    for c in [0.0, -100.0, f64::NAN, f64::INFINITY] {
        assert!(run(250.0, c, 98.0).is_err(), "commanded {c}");
    }
}

#[test]
fn s11_c2_far_is_flagged_not_refused() {
    let p = proposal(250.0, 100.0, 40.0);
    assert!(p.far);
    assert_eq!(p.steps().unwrap().1, 625.0);
    let p = proposal(250.0, 100.0, 250.0);
    assert!(p.far);
    assert!(!proposal(250.0, 100.0, 98.0).far);
    assert!(!proposal(250.0, 100.0, 60.0).far);
    assert!(!proposal(250.0, 100.0, 190.0).far);
}

#[test]
fn s11_c2_absurd_results_refused() {
    // old huge and measurement 1/100 of the commanded one
    assert!(run(500_000.0, 100.0, 1.0).is_err());
    // rounds to 0.000
    assert!(run(250.0, 0.000_001, 1.0).is_err());
    assert!(run(0.001, 1.0, 1000.0).is_err());
    // overflow in old * commanded
    assert!(run(1e308, 1e308, 1.0).is_err());
}

#[test]
fn s11_c2_noop_proposal_is_not_a_change() {
    // The residual is above the accuracy, but the rounded value equals the old one: nothing to write.
    let r = run(250.0, 100_000.0, 100_000.06).unwrap();
    if let Outcome::Propose(p) = r {
        let (o, n) = p.steps().unwrap();
        assert_ne!(o, n, "a proposal that changes nothing must not be offered");
    }
}

// Second entry ---------------------------------------------------------------------------------

#[test]
fn s11_c2_above_five_percent_needs_second_entry() {
    assert!(proposal(250.0, 100.0, 90.0).needs_second_entry);
    assert!(proposal(250.0, 100.0, 110.0).needs_second_entry);
    assert!(!proposal(250.0, 100.0, 98.0).needs_second_entry);
    assert!(!proposal(250.0, 100.0, 102.0).needs_second_entry);
    // correction 4.7 %, 6.0 %
    assert!(!proposal(250.0, 100.0, 95.5).needs_second_entry);
    assert!(proposal(250.0, 100.0, 94.5).needs_second_entry);
}

#[test]
fn s11_c2_second_entry_agrees_or_discards() {
    let first = proposal(250.0, 100.0, 90.0);
    assert!(first.needs_second_entry);
    let ok = second_entry(&first, &again(250.0, 100.0, 90.03)).unwrap();
    assert!(!ok.needs_second_entry);
    assert_eq!(ok.steps(), first.steps());
    match second_entry(&first, &again(250.0, 100.0, 90.5)) {
        Err(SecondError::Disagree { difference }) => assert!((difference.0 - 0.5).abs() < 1e-9),
        other => panic!("{other:?}"),
    }
    assert!(second_entry(&first, &again(250.0, 100.0, 0.0)).is_err());
    assert!(second_entry(&first, &again(250.0, 100.0, f64::NAN)).is_err());
    assert!(second_entry(&first, &again(250.0, 100.0, -90.0)).is_err());
    // another move: other commanded length, other old value
    assert_eq!(
        second_entry(&first, &again(250.0, 50.0, 45.0)),
        Err(SecondError::Other)
    );
    assert_eq!(
        second_entry(&first, &again(251.0, 100.0, 90.0)),
        Err(SecondError::Other)
    );
}

// The step --------------------------------------------------------------------------------------

fn ctx(old: Option<f64>, travel: Option<f64>) -> CalEvent {
    CalEvent::Context { old, travel }
}

fn ready(old: f64) -> CalibrateRun {
    let mut r = CalibrateRun::new();
    r.step(ctx(Some(old), Some(300.0)), t(0));
    r
}

fn proposal_of(r: &CalibrateRun) -> Option<Correction> {
    match r.result() {
        CalResult::Proposal(p) => Some(p.clone()),
        _ => None,
    }
}

#[test]
fn s11_step_defaults_and_travel() {
    let mut r = CalibrateRun::new();
    assert_eq!(r.axis(), Axis::X);
    assert_eq!(r.commanded().unwrap(), 100.0);
    r.step(CalEvent::Pick(Axis::Z), t(0));
    assert_eq!(r.commanded().unwrap(), 10.0);
    r.step(ctx(Some(400.0), Some(50.0)), t(0));
    r.step(CalEvent::Commanded("80".into()), t(1));
    assert!(r.commanded().is_err());
    assert!(r.mark_refusal().is_some());
    for bad in ["0", "-5", "abc", "NaN", "inf", ""] {
        r.step(CalEvent::Commanded(bad.into()), t(2));
        assert!(r.commanded().is_err(), "{bad:?}");
    }
}

#[test]
fn s11_step_proposal_uses_only_the_last_read() {
    let mut r = ready(250.0);
    r.step(CalEvent::Measured("98".into()), t(1));
    let p = proposal_of(&r).unwrap();
    assert_eq!(p.steps().unwrap(), (250.0, 255.102));
    // The controller's value changes: the proposal is discarded, never recomputed from the old one.
    r.step(ctx(Some(255.102), Some(300.0)), t(2));
    assert!(proposal_of(&r).is_none());
}

#[test]
fn s11_step_no_read_no_proposal() {
    let mut r = CalibrateRun::new();
    r.step(CalEvent::Measured("98".into()), t(1));
    assert!(matches!(r.result(), CalResult::Empty));
    assert!(r.measured_refusal().is_some());
}

#[test]
fn s11_step_refuses_nonsense_with_reason() {
    for bad in ["0", "-3", "x", "NaN", "inf", "1e999", " "] {
        let mut r = ready(250.0);
        r.step(CalEvent::Measured(bad.into()), t(1));
        assert!(proposal_of(&r).is_none(), "{bad:?}");
        assert!(!matches!(r.result(), CalResult::Within), "{bad:?}");
    }
    let mut r = ready(250.0);
    r.step(CalEvent::Measured("100".into()), t(1));
    assert!(matches!(r.result(), CalResult::Within));
}

#[test]
fn s11_step_second_entry_flow() {
    let mut r = ready(250.0);
    r.step(CalEvent::Measured("90".into()), t(1));
    assert!(proposal_of(&r).unwrap().needs_second_entry);
    r.step(CalEvent::Again("90.02".into()), t(2));
    assert!(!proposal_of(&r).unwrap().needs_second_entry);

    let mut r = ready(250.0);
    r.step(CalEvent::Measured("90".into()), t(1));
    r.step(CalEvent::Again("91".into()), t(2));
    assert!(proposal_of(&r).is_none());
    assert!(matches!(r.result(), CalResult::Differ(_)));
    // a further agreeing "again" must not resurrect the discarded proposal
    r.step(CalEvent::Again("90".into()), t(3));
    assert!(proposal_of(&r).is_none());
    // a changed first measurement clears the second
    let mut r = ready(250.0);
    r.step(CalEvent::Measured("90".into()), t(1));
    r.step(CalEvent::Again("90".into()), t(2));
    r.step(CalEvent::Measured("80".into()), t(3));
    assert!(proposal_of(&r).unwrap().needs_second_entry);
    assert_eq!(r.again_text(), "");
}

#[test]
fn s11_c9_every_cause_discards() {
    let causes: Vec<(&str, CalEvent)> = vec![
        ("back", CalEvent::Back),
        ("stop", CalEvent::Stop),
        ("lost", CalEvent::Lost),
        ("done", CalEvent::Done),
        ("hold", CalEvent::StateChanged(Fact::Hold)),
        ("alarm", CalEvent::StateChanged(Fact::Alarm)),
        ("busy", CalEvent::StateChanged(Fact::Busy)),
        ("old moved", ctx(Some(999.0), Some(300.0))),
        ("pick", CalEvent::Pick(Axis::Y)),
        ("commanded", CalEvent::Commanded("50".into())),
    ];
    for (name, ev) in causes {
        let mut r = ready(250.0);
        r.step(CalEvent::Measured("98".into()), t(1));
        assert!(proposal_of(&r).is_some(), "{name}");
        r.step(ev, t(2));
        assert!(proposal_of(&r).is_none(), "{name} did not discard");
    }
}

#[test]
fn s11_c9_ten_minutes_discard_on_injected_clock() {
    let mut r = ready(250.0);
    r.step(CalEvent::Measured("98".into()), t(100));
    assert!(proposal_of(&r).is_some());
    r.step(
        CalEvent::StateChanged(Fact::Ready),
        t(100) + IDLE_LIMIT - t(1),
    );
    assert!(proposal_of(&r).is_some());
    // typing resets the clock
    r.step(CalEvent::Again("98".into()), t(100) + IDLE_LIMIT - t(1));
    r.step(
        CalEvent::Context {
            old: Some(250.0),
            travel: Some(300.0),
        },
        t(100) + IDLE_LIMIT + t(1),
    );
    // after the limit with no input the next event finds nothing
    let mut r = ready(250.0);
    r.step(CalEvent::Measured("98".into()), t(100));
    r.step(CalEvent::Back, t(100) + IDLE_LIMIT);
    assert!(proposal_of(&r).is_none());
    let mut r = ready(250.0);
    r.step(CalEvent::Measured("98".into()), t(100));
    // a late "Measured" with the same text recomputes (a new entry), but a late tick-like event
    // that is not input must find the proposal expired
    r.step(CalEvent::MarkEnded, t(100) + IDLE_LIMIT + t(5));
    assert!(
        proposal_of(&r).is_none(),
        "ten minutes without input keep a proposal"
    );
}

#[test]
fn s11_c9_state_changes_while_proposal_shown_compute_only_when_ready() {
    let mut r = ready(250.0);
    r.step(CalEvent::Measured("98".into()), t(1));
    r.step(CalEvent::StateChanged(Fact::Busy), t(2));
    assert!(proposal_of(&r).is_none());
    // coming back to Ready must not resurrect the discarded proposal without a new entry
    r.step(CalEvent::StateChanged(Fact::Ready), t(3));
    assert!(proposal_of(&r).is_none(), "a discarded proposal came back");
}

#[test]
fn s11_c6_mark_rules_in_the_step() {
    for fact in [Fact::Busy, Fact::Hold, Fact::Alarm] {
        let mut r = ready(250.0);
        r.step(CalEvent::StateChanged(fact), t(0));
        assert!(r.mark_refusal().is_some(), "{fact:?}");
        r.step(CalEvent::MarkPressed, t(1));
        assert_eq!(r.phase(), CalPhase::Setup, "{fact:?}");
    }
    // Stop, Back, Lost, Hold and Alarm during Marking cancel; Done cancels too.
    for ev in [
        CalEvent::Stop,
        CalEvent::Back,
        CalEvent::Lost,
        CalEvent::Done,
        CalEvent::StateChanged(Fact::Hold),
        CalEvent::StateChanged(Fact::Alarm),
    ] {
        let mut r = ready(250.0);
        r.step(CalEvent::MarkPressed, t(1));
        assert_eq!(r.phase(), CalPhase::Marking);
        let a = r.step(ev.clone(), t(2));
        assert_eq!(a, vec![CalAction::Cancel], "{ev:?}");
        assert_eq!(r.phase(), CalPhase::Setup);
    }
    // Pick and typing the length are ignored while marking; a second Mark press is refused.
    let mut r = ready(250.0);
    r.step(CalEvent::MarkPressed, t(1));
    r.step(CalEvent::Pick(Axis::Y), t(2));
    assert_eq!(r.axis(), Axis::X);
    r.step(CalEvent::Commanded("5".into()), t(2));
    assert_eq!(r.commanded().unwrap(), 100.0);
    assert!(r.mark_refusal().is_some());
}

#[test]
fn s11_x_and_y_are_separate_corrections() {
    let mut r = ready(250.0);
    r.step(CalEvent::Measured("98".into()), t(1));
    r.step(CalEvent::Pick(Axis::Y), t(2));
    // the proposal of X is gone and Y has no read yet
    assert!(proposal_of(&r).is_none());
    assert_eq!(r.old(), None);
    assert_eq!(r.measured_text(), "");
}

#[test]
fn s11_c2_percent_is_finite_even_for_a_tiny_old_value() {
    // old = 2.2e-308 is not a real axis, but the function accepts it and must not print "inf %".
    if let Ok(Outcome::Propose(p)) = run(f64::MIN_POSITIVE, 1e300, 1e-9) {
        assert!(p.percent().is_finite(), "percent {}", p.percent());
    }
}
