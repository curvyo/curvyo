//! Acceptance tests of `specs/3q0n-machine-setup-and-jog` slice 16 for `curvyo-connector-core`:
//! the job machine's probing leg by the injected clock (no wall time). The public API was read
//! first, so these are not blind. Attacks: hostile numbers before any command, every state that
//! must refuse, who may probe, the exact bound of a leg when the app goes silent.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

mod common;

use std::time::Duration;

use common::{JOB_TEXT, Rig};
use curvyo_connector_core::{
    ControllerCommand, ErrorCode, Event, Feed, JogAxis, Machine, Message, Millimetres, Mode,
    Options, Output, Peer, PointKey, PointSet, ProbeSign, Role, State, admit,
};

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn idle() -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m
}

fn leg(axis: JogAxis, direction: ProbeSign, travel: f64, feed: f64) -> Message {
    Message::Probe {
        axis,
        direction,
        max_travel: Millimetres(travel),
        feed: Feed(feed),
    }
}

fn send(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn error_of(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

fn started(out: &Output) -> bool {
    out.commands
        .iter()
        .any(|c| matches!(c, ControllerCommand::Probe { .. }))
}

fn stops(out: &Output) -> bool {
    out.commands
        .iter()
        .any(|c| matches!(c, ControllerCommand::Stop))
}

#[test]
fn s16_c02_hostile_numbers_are_refused_before_any_command() {
    let travels = [
        0.0,
        -5.0,
        -20.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e9,
        500.001,
        0.999,
    ];
    let feeds = [0.0, -1.0, f64::NAN, f64::INFINITY, 1.0e9, 2000.001, 0.5];
    for axis in [JogAxis::X, JogAxis::Y, JogAxis::Z] {
        for sign in [ProbeSign::Plus, ProbeSign::Minus] {
            for t in travels {
                let mut m = idle();
                let out = send(&mut m, leg(axis, sign, t, 100.0));
                assert_eq!(error_of(&out), Some(ErrorCode::Malformed), "travel {t}");
                assert!(out.commands.is_empty(), "travel {t}: {:?}", out.commands);
                assert_eq!(m.state(), State::Idle);
            }
            for f in feeds {
                let mut m = idle();
                let out = send(&mut m, leg(axis, sign, 10.0, f));
                assert_eq!(error_of(&out), Some(ErrorCode::Malformed), "feed {f}");
                assert!(out.commands.is_empty(), "feed {f}: {:?}", out.commands);
                assert_eq!(m.state(), State::Idle);
            }
        }
    }
    // the edges of the bounds are taken
    for (t, f) in [(1.0, 1.0), (500.0, 2000.0), (20.0, 100.0)] {
        let mut m = idle();
        assert!(
            started(&send(&mut m, leg(JogAxis::X, ProbeSign::Plus, t, f))),
            "{t} {f}"
        );
    }
}

#[test]
fn s16_c02_no_state_but_idle_takes_a_leg() {
    // a controller word of any kind
    for word in [
        "Hold", "Door", "Run", "Jog", "Home", "Check", "Sleep", "Alarm",
    ] {
        let mut m = idle();
        m.handle(Event::ControllerWord(Some(word.to_owned())));
        let out = send(&mut m, leg(JogAxis::X, ProbeSign::Plus, 10.0, 100.0));
        assert_eq!(error_of(&out), Some(ErrorCode::WrongState), "{word}");
        assert!(!started(&out), "{word}");
    }
    // an alarm
    let mut m = idle();
    m.handle(Event::Alarm {
        text: "Probe fail".to_owned(),
    });
    let out = send(&mut m, leg(JogAxis::X, ProbeSign::Plus, 10.0, 100.0));
    assert!(error_of(&out).is_some() && !started(&out), "{out:?}");
    // a connection that was lost
    let mut m = idle();
    m.handle(Event::ControllerLost);
    let out = send(&mut m, leg(JogAxis::X, ProbeSign::Plus, 10.0, 100.0));
    assert!(error_of(&out).is_some() && !started(&out));
}

#[test]
fn s16_c02_nothing_while_a_job_runs_or_is_paused() {
    let mut rig = Rig::ready(Options::default());
    rig.app(Message::Start {
        job_id: common::job_id(),
    });
    assert_eq!(rig.machine.state(), State::Running);
    for message in [
        leg(JogAxis::X, ProbeSign::Plus, 10.0, 100.0),
        Message::SetPoint {
            key: PointKey::G54,
            how: PointSet::Values {
                x: Some(Millimetres(1.0)),
                y: None,
                z: None,
            },
        },
    ] {
        let out = rig.app(message.clone());
        assert!(error_of(&out).is_some(), "running: {message:?}");
        assert!(
            out.commands.iter().all(|c| !matches!(
                c,
                ControllerCommand::Probe { .. } | ControllerCommand::SetPoint { .. }
            )),
            "running: {:?}",
            out.commands
        );
    }
    rig.app(Message::Pause);
    for message in [
        leg(JogAxis::Z, ProbeSign::Minus, 10.0, 100.0),
        Message::SetPoint {
            key: PointKey::G54,
            how: PointSet::Values {
                x: None,
                y: None,
                z: Some(Millimetres(1.0)),
            },
        },
    ] {
        let state = rig.machine.state();
        let out = rig.app(message.clone());
        assert!(error_of(&out).is_some(), "{state:?}: {message:?}");
        assert!(
            out.commands.iter().all(|c| !matches!(
                c,
                ControllerCommand::Probe { .. } | ControllerCommand::SetPoint { .. }
            )),
            "{state:?}: {:?}",
            out.commands
        );
    }
    let _ = JOB_TEXT;
}

#[test]
fn s16_c02_a_second_leg_while_one_runs_is_refused_and_stop_clears_the_slot() {
    let mut m = idle();
    assert!(started(&send(
        &mut m,
        leg(JogAxis::X, ProbeSign::Plus, 10.0, 100.0)
    )));
    let out = send(&mut m, leg(JogAxis::X, ProbeSign::Plus, 10.0, 100.0));
    assert!(!started(&out) && error_of(&out).is_some());
    let out = send(&mut m, Message::Stop);
    assert!(stops(&out));
    assert!(out.messages.iter().any(|x| matches!(
        x,
        Message::Probed {
            contact: None,
            text: Some(_)
        }
    )));
    // exactly one answer in total, never a contact after Stop
    let out = m.handle(Event::ProbeEnded(
        curvyo_connector_core::ProbeResult::Contact([
            Millimetres(0.0),
            Millimetres(0.0),
            Millimetres(0.0),
        ]),
    ));
    assert!(
        !out.messages
            .iter()
            .any(|x| matches!(x, Message::Probed { .. })),
        "a late contact after Stop answered again: {out:?}"
    );
}

#[test]
fn s16_c03_the_machines_own_deadline_is_status_plus_travel_time_plus_five_seconds() {
    // A silent client or a silent controller: the leg is ended by the clock, nothing earlier.
    for (travel, feed, seconds) in [(20.0, 100.0, 12.0), (5.0, 300.0, 1.0), (1.0, 2000.0, 0.03)] {
        let deadline = Duration::from_secs_f64(2.0 + seconds + 5.0);
        let mut m = idle();
        send(&mut m, leg(JogAxis::X, ProbeSign::Minus, travel, feed));
        let early = m.handle(Event::Clock(
            deadline.checked_sub(Duration::from_millis(50)).unwrap(),
        ));
        assert!(!stops(&early), "{travel} {feed}: stopped early");
        assert_eq!(m.state(), State::Pulsing);
        let late = m.handle(Event::Clock(deadline + Duration::from_millis(50)));
        assert!(stops(&late), "{travel} {feed}: no stop at the deadline");
        assert_eq!(m.state(), State::Idle);
    }
}

#[test]
fn s16_c03_the_longest_bound_of_a_hung_leg_is_reported() {
    // 500 mm at 1 mm/min: the connector waits this long for a controller that never answers.
    let mut m = idle();
    send(&mut m, leg(JogAxis::X, ProbeSign::Minus, 500.0, 1.0));
    let secs = 500.0 / (1.0 / 60.0) + 2.0 + 5.0;
    let out = m.handle(Event::Clock(Duration::from_secs_f64(secs - 1.0)));
    assert!(!stops(&out));
    let out = m.handle(Event::Clock(Duration::from_secs_f64(secs + 1.0)));
    assert!(stops(&out));
    eprintln!(
        "longest accepted leg waits {secs} s ({:.1} h)",
        secs / 3600.0
    );
}

#[test]
fn s16_c12_a_member_gets_owner_required_for_probe_and_apply_and_the_owner_is_admitted() {
    let probe = leg(JogAxis::X, ProbeSign::Minus, 10.0, 100.0);
    let apply = Message::SetPoint {
        key: PointKey::G55,
        how: PointSet::Values {
            x: Some(Millimetres(7.5)),
            y: None,
            z: None,
        },
    };
    for mode in [Mode::Configured] {
        for message in [&probe, &apply] {
            assert_eq!(
                admit(mode, Some(Role::Member), message),
                Err(ErrorCode::OwnerRequired)
            );
            assert_eq!(admit(mode, Some(Role::Owner), message), Ok(()));
        }
    }
    // (admission is the hub's: the machine itself trusts what `admit` let through)
}
