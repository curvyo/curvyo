use super::*;

const T0: Duration = Duration::from_secs(1000);

fn run() -> CalibrateRun {
    let mut r = CalibrateRun::new();
    r.step(
        CalEvent::Context {
            old: Some(800.0),
            travel: Some(300.0),
        },
        T0,
    );
    r
}

fn proposed() -> CalibrateRun {
    let mut r = run();
    r.step(CalEvent::Measured("98.6".to_owned()), T0);
    assert!(matches!(r.result(), CalResult::Proposal(_)));
    r
}

#[test]
fn s11_c3_defaults_per_axis_and_the_travel_bound() {
    let mut r = run();
    assert_eq!(r.commanded_text(), "100.000");
    r.step(CalEvent::Pick(Axis::Z), T0);
    assert_eq!(r.commanded_text(), "10.000");
    r.step(CalEvent::Pick(Axis::Y), T0);
    r.step(
        CalEvent::Context {
            old: Some(250.0),
            travel: Some(80.0),
        },
        T0,
    );
    assert_eq!(r.commanded(), Err("At most the Y travel, 80 mm".to_owned()));
    assert!(r.mark_refusal().is_some());
    r.step(CalEvent::Commanded("50".to_owned()), T0);
    assert_eq!(r.commanded(), Ok(50.0));
    assert_eq!(r.mark_refusal(), None);
}

#[test]
fn s11_c3_a_measured_length_needs_the_controllers_value() {
    let mut r = CalibrateRun::new();
    assert_eq!(r.measured_refusal(), Some("Read the settings first"));
    r.step(CalEvent::Measured("98".to_owned()), T0);
    assert_eq!(r.result(), &CalResult::Empty);
}

#[test]
fn s11_c2_zero_negative_and_text_are_refused_and_far_is_flagged_not_refused() {
    let mut r = run();
    for bad in ["0", "-5", "abc"] {
        r.step(CalEvent::Measured(bad.to_owned()), T0);
        assert_eq!(
            r.measured_error().as_deref(),
            Some("A positive number"),
            "{bad}"
        );
        assert_eq!(r.result(), &CalResult::Empty, "{bad}");
    }
    // A length the controller could not store is refused with the reason, not silently dropped.
    r.step(CalEvent::Measured("0.001".to_owned()), T0);
    assert_eq!(
        r.measured_error().as_deref(),
        Some("The measurement gives a value the controller cannot store")
    );
    assert_eq!(r.result(), &CalResult::Empty);
    r.step(CalEvent::Measured("30".to_owned()), T0);
    let CalResult::Proposal(p) = r.result() else {
        panic!("{:?}", r.result())
    };
    assert!(p.far && p.needs_second_entry);
}

#[test]
fn s11_c1_within_tolerance_has_no_proposal() {
    let mut r = run();
    r.step(CalEvent::Measured("100.02".to_owned()), T0);
    assert_eq!(r.result(), &CalResult::Within);
}

#[test]
fn s11_c9_back_stop_lost_and_a_busy_machine_discard_the_proposal_and_keep_the_typed_number() {
    for event in [
        CalEvent::Back,
        CalEvent::Stop,
        CalEvent::Lost,
        CalEvent::Done,
        CalEvent::StateChanged(Fact::Alarm),
        CalEvent::StateChanged(Fact::Hold),
        CalEvent::StateChanged(Fact::Busy),
    ] {
        let mut r = proposed();
        r.step(event.clone(), T0);
        assert_eq!(r.result(), &CalResult::Empty, "{event:?}");
        assert_eq!(r.measured_text(), "98.6");
    }
}

#[test]
fn s11_c9_ten_minutes_without_input_discard_and_input_renews() {
    let mut r = proposed();
    r.step(
        CalEvent::Context {
            old: Some(800.0),
            travel: Some(300.0),
        },
        T0 + Duration::from_secs(599),
    );
    assert!(matches!(r.result(), CalResult::Proposal(_)));
    r.step(
        CalEvent::Context {
            old: Some(800.0),
            travel: Some(300.0),
        },
        T0 + Duration::from_secs(600),
    );
    assert_eq!(r.result(), &CalResult::Empty);
    // A new entry computes again.
    r.step(
        CalEvent::Measured("98.6".to_owned()),
        T0 + Duration::from_secs(700),
    );
    assert!(matches!(r.result(), CalResult::Proposal(_)));
}

#[test]
fn s11_c9_a_measurement_typed_while_busy_waits_for_idle_and_a_moved_controller_value_discards() {
    let mut r = run();
    r.step(CalEvent::StateChanged(Fact::Busy), T0);
    r.step(CalEvent::Measured("98.6".to_owned()), T0);
    assert_eq!(r.result(), &CalResult::Empty);
    r.step(CalEvent::StateChanged(Fact::Ready), T0);
    assert!(matches!(r.result(), CalResult::Proposal(_)));
    r.step(
        CalEvent::Context {
            old: Some(805.0),
            travel: Some(300.0),
        },
        T0,
    );
    assert_eq!(r.result(), &CalResult::Empty);
}

#[test]
fn s11_c9_stop_and_hold_while_marking_cancel_and_a_proposal_cannot_start_a_mark_while_busy() {
    let mut r = run();
    r.step(CalEvent::MarkPressed, T0);
    assert_eq!(r.phase(), CalPhase::Marking);
    assert_eq!(r.step(CalEvent::Stop, T0), vec![CalAction::Cancel]);
    assert_eq!(r.phase(), CalPhase::Setup);
    r.step(CalEvent::MarkPressed, T0);
    assert_eq!(
        r.step(CalEvent::StateChanged(Fact::Hold), T0),
        vec![CalAction::Cancel]
    );
    r.step(CalEvent::StateChanged(Fact::Busy), T0);
    assert!(r.mark_refusal().is_some());
    r.step(CalEvent::MarkPressed, T0);
    assert_eq!(r.phase(), CalPhase::Setup);
}

#[test]
fn a_large_correction_needs_a_second_agreeing_measurement() {
    let mut r = run();
    r.step(CalEvent::Measured("90".to_owned()), T0);
    let CalResult::Proposal(p) = r.result().clone() else {
        panic!()
    };
    assert!(p.needs_second_entry);
    r.step(CalEvent::Again("90.02".to_owned()), T0);
    let CalResult::Proposal(p) = r.result().clone() else {
        panic!()
    };
    assert!(!p.needs_second_entry);
    let mut r = run();
    r.step(CalEvent::Measured("90".to_owned()), T0);
    r.step(CalEvent::Again("90.4".to_owned()), T0);
    assert!(matches!(r.result(), CalResult::Differ(d) if (d - 0.4).abs() < 1e-9));
}

#[test]
fn s14_c2_commas_are_thousands_marks_only_in_groups_of_three() {
    for (text, ok) in [
        ("1,234.5", true),
        ("1,234", true),
        ("98.6", true),
        ("1,5,5", false),
        ("12,34", false),
        ("1,5", false),
        ("98,6", false),
        (",100", false),
        ("100.5,5", false),
    ] {
        let mut r = run();
        r.step(CalEvent::Measured(text.to_owned()), T0);
        let proposed = !matches!(r.result(), CalResult::Empty);
        assert_eq!(proposed, ok, "{text}");
    }
}
