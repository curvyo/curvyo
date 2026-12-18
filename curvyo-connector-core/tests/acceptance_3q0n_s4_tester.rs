//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 4 (Jog tab) written by the tester
//! from the criteria alone (S4-C3 to S4-C9): the typed step and speed, the access rule, the jog
//! rules of the job machine for `JogBy`, and the travel box. No wall time: the machine's clock
//! is an injected duration.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use std::time::Duration;

use common::{JOB_TEXT, chunk, job_id, submit};
use curvyo_connector_core::{
    AxisValues, ControllerCommand, ControllerSettings, EntryError, ErrorCode, Event, Feed, JobKind,
    JogAxis, JogDirection, Machine, Message, Millimetres, Options, Output, Peer, Role, State,
    TravelBox, clamp, typed_jog,
};
use curvyo_connector_core::{Mode, admit};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn by(axis: JogAxis, distance: f64, feed: f64, hold: bool) -> Message {
    Message::JogBy {
        axis,
        direction: JogDirection::Plus,
        distance: Millimetres(distance),
        feed: Feed(feed),
        hold,
    }
}

fn machine() -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m
}

fn say(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn jogs(out: &Output) -> Vec<&ControllerCommand> {
    out.commands
        .iter()
        .filter(|c| matches!(c, ControllerCommand::Jog { .. }))
        .collect()
}

fn cancels(out: &Output) -> usize {
    out.commands
        .iter()
        .filter(|c| matches!(c, ControllerCommand::JogCancel))
        .count()
}

fn settings() -> ControllerSettings {
    ControllerSettings {
        laser_mode: None,
        s_max: None,
        travel: Some([Millimetres(300.0), Millimetres(200.0)]),
        rapid: Some(AxisValues {
            x: Some(Feed(5_000.0)),
            y: Some(Feed(4_000.0)),
            z: Some(Feed(1_000.0)),
        }),
        acceleration: None,
        travel_z: Some(Millimetres(40.0)),
        homing: None,
    }
}

fn bare() -> ControllerSettings {
    ControllerSettings {
        laser_mode: None,
        s_max: None,
        travel: None,
        rapid: None,
        acceleration: None,
        travel_z: None,
        homing: None,
    }
}

// --- S4-C5: typed step and speed ------------------------------------------------------------

#[test]
fn s4_c5_values_that_are_not_positive_numbers_are_refused() {
    for bad in [
        "", " ", "0", "0.0", "-1", "-0.5", "abc", "NaN", "nan", "inf", "-inf", "Infinity", "1e999",
        "--1", "1.2.3", ".",
    ] {
        for axis in [JogAxis::X, JogAxis::Z] {
            assert!(
                typed_jog(bad, "1000", axis, &settings()).is_err(),
                "step {bad:?}"
            );
            assert!(
                typed_jog("1", bad, axis, &settings()).is_err(),
                "speed {bad:?}"
            );
            assert!(
                typed_jog(bad, "1000", axis, &bare()).is_err(),
                "bare step {bad:?}"
            );
        }
    }
    assert_eq!(
        typed_jog("-1", "1000", JogAxis::X, &settings()).unwrap_err(),
        EntryError::NotPositive
    );
    // A step that rounds to nothing is refused as well.
    assert!(typed_jog("0.0001", "1000", JogAxis::X, &settings()).is_err());
}

#[test]
fn s4_c5_decimals_beyond_the_controller_are_rounded_never_sent_long() {
    let t = typed_jog("0.1234567", "1000", JogAxis::X, &settings()).unwrap();
    assert_eq!(t.distance.0, 0.123);
    let t = typed_jog("1", "1000.7", JogAxis::X, &settings()).unwrap();
    assert_eq!(t.feed.0, 1001.0);
    assert_eq!(t.clamps, Vec::new());
}

#[test]
fn s4_c5_speed_and_step_are_clamped_per_axis_and_the_words_name_the_setting() {
    let t = typed_jog("10", "999999", JogAxis::X, &settings()).unwrap();
    assert_eq!(t.feed.0, 5_000.0);
    assert!(
        t.clamps.iter().any(|c| c.words().contains("$110")),
        "{:?}",
        t.clamps
    );
    let t = typed_jog("10", "999999", JogAxis::Y, &settings()).unwrap();
    assert_eq!(t.feed.0, 4_000.0);
    assert!(t.clamps.iter().any(|c| c.words().contains("$111")));
    let t = typed_jog("10", "999999", JogAxis::Z, &settings()).unwrap();
    assert_eq!(t.feed.0, 1_000.0);
    assert!(t.clamps.iter().any(|c| c.words().contains("$112")));
    // The step beyond the travel.
    let t = typed_jog("5000", "100", JogAxis::X, &settings()).unwrap();
    assert_eq!(t.distance.0, 300.0);
    assert!(t.clamps.iter().any(|c| c.words().contains("$130")));
    let t = typed_jog("5000", "100", JogAxis::Y, &settings()).unwrap();
    assert_eq!(t.distance.0, 200.0);
    let t = typed_jog("5000", "100", JogAxis::Z, &settings()).unwrap();
    assert_eq!(t.distance.0, 40.0);
    assert!(t.clamps.iter().any(|c| c.words().contains("$132")));
    // Inside the limits nothing is clamped and nothing is said.
    let t = typed_jog("5", "100", JogAxis::X, &settings()).unwrap();
    assert_eq!(t.clamps, Vec::new());
    assert_eq!((t.distance.0, t.feed.0), (5.0, 100.0));
}

#[test]
fn s4_c5_without_controller_values_nothing_beyond_the_hard_request_limits_goes_out() {
    // No $110 or $130 known: the largest request still is bounded, never passed through.
    for (step, speed) in [
        ("1000000000", "100"),
        ("100", "1000000000"),
        ("10001", "100"),
        ("1", "100001"),
    ] {
        assert_eq!(
            typed_jog(step, speed, JogAxis::X, &bare()).unwrap_err(),
            EntryError::TooLarge,
            "{step} {speed}"
        );
    }
    let t = typed_jog("10000", "100000", JogAxis::X, &bare()).unwrap();
    assert_eq!(t.clamps, Vec::new());
    // With controller values the oversize is clamped, never refused and never above the setting.
    let t = typed_jog("1000000000", "1000000000", JogAxis::X, &settings());
    if let Ok(t) = t {
        assert!(t.distance.0 <= 300.0 && t.feed.0 <= 5_000.0, "{t:?}");
    }
}

// --- S4-C6: the travel box -------------------------------------------------------------------

#[test]
fn s4_c6_homed_z_is_clamped_to_its_travel_and_never_leaves_it() {
    let b = TravelBox::new([300.0, 200.0], [false, false]).with_z(40.0);
    // From the top (0) down 100 mm: 40 at most.
    assert_eq!(
        clamp([0.0, 0.0, 0.0], JogAxis::Z, Millimetres(-100.0), &b).map(|m| m.0),
        Some(-40.0)
    );
    // Up from the top: nothing.
    assert_eq!(
        clamp([0.0, 0.0, 0.0], JogAxis::Z, Millimetres(5.0), &b),
        None
    );
    // At the bottom downward: nothing.
    assert_eq!(
        clamp([0.0, 0.0, -40.0], JogAxis::Z, Millimetres(-1.0), &b),
        None
    );
    // X and Y still clamp.
    assert_eq!(
        clamp([0.0, 0.0, 0.0], JogAxis::X, Millimetres(10.0), &b),
        None
    );
    assert_eq!(
        clamp([-295.0, 0.0, 0.0], JogAxis::X, Millimetres(-50.0), &b).map(|m| m.0),
        Some(-5.0)
    );
    // Degenerate travel (NaN, negative) never panics and never allows a jog beyond 0.
    for t in [f64::NAN, f64::INFINITY, -5.0, 0.0] {
        let b = TravelBox::new([t, t], [false, false]).with_z(t);
        for axis in [JogAxis::X, JogAxis::Y, JogAxis::Z] {
            if let Some(m) = clamp([0.0; 3], axis, Millimetres(-10.0), &b) {
                assert!(m.0.is_finite() && m.0.abs() <= 10.0 + 1e-9);
            }
        }
    }
    // A NaN or infinite delta moves nothing finite beyond the box.
    for delta in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        if let Some(m) = clamp([0.0; 3], JogAxis::X, Millimetres(delta), &b) {
            assert!(m.0.is_finite(), "{delta}: {m:?}");
        }
    }
}

// --- S4-C3: the owner rule ---------------------------------------------------------------------

#[test]
fn s4_c3_a_members_jog_requests_are_refused_with_owner_required() {
    let messages = [
        by(JogAxis::X, 1.0, 100.0, false),
        by(JogAxis::X, 1.0, 100.0, true),
        Message::JogKeep,
        Message::Home,
    ];
    for m in &messages[..3] {
        assert_eq!(
            admit(Mode::Configured, Some(Role::Member), m),
            Err(ErrorCode::OwnerRequired),
            "{m:?}"
        );
        assert!(admit(Mode::Configured, Some(Role::Owner), m).is_ok());
        assert_eq!(
            admit(Mode::Configured, None, m),
            Err(ErrorCode::PairingRequired)
        );
    }
    {
        let set_zero = Message::SetZero {
            axes: curvyo_connector_core::ZeroAxes::Xy,
        };
        assert_eq!(
            admit(Mode::Configured, Some(Role::Member), &set_zero),
            Err(ErrorCode::OwnerRequired)
        );
    }
}

// --- S4-C4, S4-C7: the machine's rules for JogBy --------------------------------------------

#[test]
fn s4_c4_jog_by_is_refused_while_a_job_runs_or_is_paused_or_homing_and_emits_nothing() {
    let mut m = machine();
    say(&mut m, submit(JOB_TEXT, JobKind::Job));
    say(&mut m, chunk(0, JOB_TEXT));
    say(&mut m, Message::Start { job_id: job_id() });
    assert_eq!(m.state(), State::Running);
    let out = say(&mut m, by(JogAxis::X, 1.0, 100.0, false));
    assert!(out.commands.is_empty(), "{:?}", out.commands);
    assert!(
        out.messages
            .iter()
            .any(|x| matches!(x, Message::Error { .. })),
        "{:?}",
        out.messages
    );
    assert_eq!(m.state(), State::Running);
    say(&mut m, Message::Pause);
    assert_eq!(m.state(), State::Paused);
    let out = say(&mut m, by(JogAxis::X, 1.0, 100.0, true));
    assert!(out.commands.is_empty(), "{:?}", out.commands);
    assert_eq!(m.state(), State::Paused);

    let mut h = machine();
    say(&mut h, Message::Home);
    assert_eq!(h.state(), State::Homing);
    let out = say(&mut h, by(JogAxis::X, 1.0, 100.0, false));
    assert!(out.commands.is_empty(), "{:?}", out.commands);
    assert_eq!(h.state(), State::Homing);
}

#[test]
fn s4_c5_jog_by_sends_exactly_the_typed_distance_and_feed() {
    let mut m = machine();
    let out = say(&mut m, by(JogAxis::Y, 0.123, 777.0, false));
    assert_eq!(m.state(), State::Jogging);
    let sent = jogs(&out);
    assert_eq!(sent.len(), 1);
    match sent[0] {
        ControllerCommand::Jog {
            axis,
            direction,
            distance,
            feed,
            ..
        } => {
            assert_eq!((*axis, *direction), (JogAxis::Y, JogDirection::Plus));
            assert_eq!((distance.0, feed.0), (0.123, 777.0));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn s4_c7_a_held_jog_by_is_cancelled_once_at_the_dead_man_and_never_jogs_after() {
    let mut m = machine();
    m.handle(Event::Clock(ms(1_000)));
    let out = say(&mut m, by(JogAxis::X, 10.0, 500.0, true));
    assert_eq!(cancels(&out), 0);
    assert_eq!(m.state(), State::Jogging);
    assert_eq!(m.handle(Event::Clock(ms(1_299))).commands, Vec::new());
    // A keep-alive moves the deadline.
    let out = say(&mut m, Message::JogKeep);
    assert_eq!(cancels(&out), 0);
    assert_eq!(m.handle(Event::Clock(ms(1_598))).commands, Vec::new());
    let out = m.handle(Event::Clock(ms(1_700)));
    assert_eq!(cancels(&out), 1);
    // After the cancel: later keep-alives, clocks and held presses cause no jog and no 2nd cancel.
    let mut after = Vec::new();
    after.push(say(&mut m, Message::JogKeep));
    after.push(m.handle(Event::Clock(ms(5_000))));
    after.push(say(&mut m, Message::JogStop));
    for out in &after {
        assert!(out.commands.is_empty(), "{:?}", out.commands);
    }
}

#[test]
fn s4_c7_the_release_and_stop_cancel_a_held_jog_by_exactly_once() {
    for end in [Message::JogStop, Message::Stop] {
        let mut m = machine();
        say(&mut m, by(JogAxis::Z, 5.0, 100.0, true));
        let out = say(&mut m, end.clone());
        assert_eq!(cancels(&out), 1, "{end:?}: {:?}", out.commands);
        assert!(
            out.commands
                .iter()
                .all(|c| matches!(c, ControllerCommand::JogCancel))
        );
        // Presses and a second release after the cancel add nothing (a step press is a new jog).
        let again = say(&mut m, Message::JogStop);
        assert!(again.commands.is_empty(), "{:?}", again.commands);
    }
}

#[test]
fn s4_c7_a_press_during_a_held_jog_by_is_dropped_and_adds_no_jog() {
    let mut m = machine();
    say(&mut m, by(JogAxis::X, 10.0, 500.0, true));
    for press in [
        by(JogAxis::Y, 1.0, 1.0, true),
        by(JogAxis::X, 1.0, 1.0, false),
    ] {
        let out = say(&mut m, press);
        assert!(jogs(&out).is_empty(), "{:?}", out.commands);
    }
}
