use super::*;

fn open<'a>() -> GateFacts<'a> {
    GateFacts {
        owner: true,
        supported: true,
        link_cause: None,
        state: Some("Idle"),
        door_open: false,
        no_status: false,
    }
}

fn ready() -> PowerRun {
    let mut run = PowerRun::default();
    for i in 0..CHECKS.len() {
        run.set_check(i, true);
    }
    run
}

#[test]
fn s12_c05_the_steps_fire_in_ascending_order_one_per_press_at_most_the_maximum() {
    let mut run = ready();
    let mut seen = Vec::new();
    for _ in 0..CURVE_STEPS {
        let order = run.fire(1000, &open()).unwrap();
        assert!(order.s <= 1000);
        assert_eq!(order.dwell_ms, 2_000);
        seen.push((order.step, order.s));
        assert_eq!(run.fire(1000, &open()), None, "one step per press");
        run.ended(Ended::Done);
        run.status(true, None);
    }
    let want: Vec<_> = (0..10_u32).map(|i| (i as usize, (i + 1) * 100)).collect();
    assert_eq!(seen, want);
    assert_eq!(run.current(), None);
    assert_eq!(run.cause(&open()).as_deref(), Some("Start over"));
    run.start_over();
    assert_eq!(run.current(), Some(0));
}

#[test]
fn s12_c05_s_is_never_above_the_maximum_and_never_zero() {
    for s_max in [1, 7, 255, 1000, 24_000, u32::MAX] {
        let mut run = ready();
        for _ in 0..CURVE_STEPS {
            let order = run.fire(s_max, &open()).unwrap();
            assert!((1..=s_max).contains(&order.s), "{s_max}: {order:?}");
            run.ended(Ended::Done);
            run.status(true, None);
        }
    }
    assert_eq!(ready().fire(0, &open()), None);
}

#[test]
fn s12_c05_the_checklist_and_the_duration_gate_the_press() {
    let mut run = PowerRun::default();
    assert_eq!(
        run.cause(&open()).as_deref(),
        Some("Not everything confirmed")
    );
    for i in 0..CHECKS.len() {
        run.set_check(i, true);
    }
    assert_eq!(run.cause(&open()), None);
    run.set_check(2, false);
    assert!(run.fire(1000, &open()).is_none());
    run.set_check(2, true);
    for (text, words) in [
        ("3.1", "At most 3 s"),
        ("0", "A number of seconds"),
        ("x", "A number of seconds"),
        ("-1", "A number of seconds"),
        ("NaN", "A number of seconds"),
        ("inf", "A number of seconds"),
        ("0.05", "At least 0.1 s"),
    ] {
        run.set_duration(text);
        assert_eq!(run.cause(&open()).as_deref(), Some(words), "{text}");
        assert!(run.fire(1000, &open()).is_none());
    }
    run.set_duration("3,0");
    assert_eq!(run.fire(1000, &open()).unwrap().dwell_ms, 3_000);
}

#[test]
fn s12_c07_the_door_no_status_and_a_busy_machine_keep_fire_grey() {
    let run = ready();
    let cases = [
        (
            GateFacts {
                door_open: true,
                ..open()
            },
            "The door is open",
        ),
        (
            GateFacts {
                no_status: true,
                ..open()
            },
            "No recent status",
        ),
        (
            GateFacts {
                state: Some("Running"),
                ..open()
            },
            "A job is running",
        ),
        (
            GateFacts {
                state: Some("Alarm"),
                ..open()
            },
            "The machine is in Alarm",
        ),
        (
            GateFacts {
                state: Some("Jogging"),
                ..open()
            },
            "The machine is not idle",
        ),
        (
            GateFacts {
                state: None,
                ..open()
            },
            "The machine is not idle",
        ),
        (
            GateFacts {
                owner: false,
                ..open()
            },
            "Only an owner fires",
        ),
        (
            GateFacts {
                supported: false,
                ..open()
            },
            "This connector cannot fire a test",
        ),
        (
            GateFacts {
                link_cause: Some("Connection lost"),
                ..open()
            },
            "Connection lost",
        ),
    ];
    for (facts, words) in cases {
        assert_eq!(run.cause(&facts).as_deref(), Some(words));
        assert_eq!(run.clone().fire(1000, &facts), None);
    }
}

#[test]
fn s12_c06_every_end_leaves_laser_state_not_confirmed_until_a_status_shows_idle() {
    let ends = [
        Ended::Done,
        Ended::Stopped,
        Ended::Failed("Door".to_owned()),
        Ended::Lost,
    ];
    for end in ends {
        let mut run = ready();
        run.fire(1000, &open()).unwrap();
        assert_eq!(run.phase(), Phase::Firing(0));
        run.ended(end);
        assert!(run.unconfirmed());
        assert_eq!(
            run.cause(&open()).as_deref(),
            Some("Laser state not confirmed")
        );
        run.status(false, None);
        assert!(run.unconfirmed(), "not Idle");
        run.status(true, Some(true));
        assert!(run.unconfirmed(), "the spindle is reported on");
        run.status(true, Some(false));
        assert!(!run.unconfirmed());
    }
}

#[test]
fn s12_c06_a_step_that_failed_is_not_marked_fired_and_names_its_step() {
    let mut run = ready();
    run.fire(1000, &open()).unwrap();
    run.ended(Ended::Done);
    run.status(true, None);
    run.fire(1000, &open()).unwrap();
    run.ended(Ended::Failed("The pulse did not end".to_owned()));
    assert_eq!(
        run.words(),
        Some("Fire stopped at step 2: The pulse did not end.")
    );
    assert!(run.fired(0) && !run.fired(1));
    run.status(true, None);
    assert_eq!(run.current(), Some(1), "the step is offered again");
}

#[test]
fn s12_c06_a_refusal_wrote_nothing_and_leaves_the_state_ready() {
    let mut run = ready();
    run.fire(1000, &open()).unwrap();
    run.ended(Ended::Refused("No recent status.".to_owned()));
    assert_eq!(run.phase(), Phase::Ready);
    assert_eq!(
        run.words(),
        Some("Fire stopped at step 1: No recent status.")
    );
    assert_eq!(run.current(), Some(0));
}

#[test]
fn s12_c08_nothing_continues_by_itself_after_stop() {
    let mut run = ready();
    run.fire(1000, &open()).unwrap();
    run.ended(Ended::Stopped);
    run.status(true, None);
    assert_eq!(run.current(), Some(0), "the step did not count");
    // An end that nobody fired changes nothing.
    let mut idle = ready();
    idle.ended(Ended::Done);
    assert_eq!(idle, ready());
}

#[test]
fn s12_c05_leaving_clears_the_checklist_and_keeps_the_readings() {
    let mut run = ready();
    run.set_reading(3, "12.5");
    run.fire(1000, &open()).unwrap();
    run.ended(Ended::Done);
    run.leave();
    assert!(run.checks().iter().all(|on| !on));
    assert_eq!(run.readings()[3], "12.5");
    assert!(run.fired(0));
}

#[test]
fn s12_c09_a_reading_is_kept_as_typed_and_a_bad_one_is_a_gap_with_its_refusal() {
    let mut run = PowerRun::default();
    run.set_reading(0, "4,5");
    run.set_reading(1, "-2");
    run.set_reading(2, "abc");
    run.set_reading(3, "");
    let watts = run.watts();
    assert_eq!(watts[0].map(|w| w.0), Some(4.5));
    assert!(watts[1].is_none() && watts[2].is_none() && watts[3].is_none());
    assert!(run.reading_error(1).is_some() && run.reading_error(2).is_some());
    assert!(run.reading_error(0).is_none() && run.reading_error(3).is_none());
}
