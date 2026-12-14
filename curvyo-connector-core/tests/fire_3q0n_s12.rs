//! `specs/3q0n` slice 12 (S12-C5 to C8, C12, C14): the fire step in the job machine, in both
//! machines, by the injected clock; no wall time.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Duration;

use common::{JOB_TEXT, chunk, submit};
use curvyo_connector_core::{
    ControllerCommand, ErrorCode, Event, FireOutcome, JobKind, Machine, Message, Mode, Options,
    Output, Peer, Role, State, admit,
};

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn idle(confirming: bool) -> Machine {
    let mut m = if confirming {
        Machine::confirming(Options::default())
    } else {
        Machine::new(Options::default())
    };
    m.handle(Event::ControllerConnected);
    m
}

fn fire(m: &mut Machine, s: u32, dwell_ms: u32) -> Output {
    m.handle(Event::Message(Message::FireTest { s, dwell_ms }, owner()))
}

fn ended(out: &Output) -> Vec<FireOutcome> {
    out.messages
        .iter()
        .filter_map(|m| match m {
            Message::FireEnded { outcome } => Some(outcome.clone()),
            _ => None,
        })
        .collect()
}

fn refused(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

fn fired(out: &Output) -> bool {
    out.commands
        .iter()
        .any(|c| matches!(c, ControllerCommand::Fire { .. }))
}

#[test]
fn s12_c5_a_step_from_idle_gives_one_fire_command_and_pulsing() {
    let mut m = idle(false);
    let out = fire(&mut m, 500, 2_000);
    assert!(matches!(
        out.commands.as_slice(),
        [ControllerCommand::Fire {
            s: 500,
            dwell_ms: 2_000
        }]
    ));
    assert_eq!(m.state(), State::Pulsing);
}

#[test]
fn s12_c5_the_block_ending_answers_done_and_the_machine_is_idle() {
    let mut m = idle(false);
    fire(&mut m, 500, 2_000);
    let out = m.handle(Event::PulseEnded);
    assert_eq!(ended(&out), [FireOutcome::Done]);
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn s12_c5_bounds_outside_the_limits_are_refused_without_a_command() {
    for (s, ms) in [(0, 1_000), (10, 49), (10, 3_001)] {
        let mut m = idle(false);
        let out = fire(&mut m, s, ms);
        assert!(!fired(&out));
        assert_eq!(refused(&out), Some(ErrorCode::WrongState));
        assert_eq!(m.state(), State::Idle);
    }
}

#[test]
fn s12_c7_a_door_word_laser_off_or_a_held_job_refuse() {
    let mut m = idle(false);
    m.handle(Event::ControllerWord(Some("Door".to_owned())));
    assert!(!fired(&fire(&mut m, 10, 1_000)));

    let mut m = idle(false);
    m.handle(Event::LaserModeOff(true));
    assert!(!fired(&fire(&mut m, 10, 1_000)));

    let mut m = idle(false);
    m.handle(Event::LaserModeUnknown(true));
    assert!(!fired(&fire(&mut m, 10, 1_000)));

    let mut m = idle(false);
    m.handle(Event::Message(submit(JOB_TEXT, JobKind::Job), owner()));
    m.handle(Event::Message(chunk(0, JOB_TEXT), owner()));
    assert_eq!(m.state(), State::Ready);
    let out = fire(&mut m, 10, 1_000);
    assert!(!fired(&out));
    assert_eq!(refused(&out), Some(ErrorCode::WrongState));
}

#[test]
fn s12_c8_a_second_step_while_one_fires_is_refused() {
    let mut m = idle(false);
    fire(&mut m, 10, 1_000);
    let out = fire(&mut m, 10, 1_000);
    assert!(!fired(&out));
    assert_eq!(refused(&out), Some(ErrorCode::WrongState));
}

#[test]
fn s12_c8_stop_ends_the_step_with_the_stop_command_and_answers_stopped() {
    for confirming in [false, true] {
        let mut m = idle(confirming);
        fire(&mut m, 10, 1_000);
        let out = m.handle(Event::Message(Message::Stop, owner()));
        assert!(
            out.commands
                .iter()
                .any(|c| matches!(c, ControllerCommand::Stop))
        );
        let mut all = ended(&out);
        if confirming {
            assert!(all.is_empty(), "waits for the controller's stop");
            all = ended(&m.handle(Event::Stopped));
        }
        assert_eq!(all, [FireOutcome::Stopped]);
        assert_eq!(m.state(), State::Idle);
    }
}

#[test]
fn s12_c6_a_step_that_does_not_end_in_time_is_stopped_with_its_cause() {
    let mut m = idle(true);
    fire(&mut m, 10, 1_000);
    m.handle(Event::Clock(Duration::from_millis(1_900)));
    let out = m.handle(Event::Clock(Duration::from_millis(2_100)));
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::Stop))
    );
    let out = m.handle(Event::Stopped);
    assert_eq!(
        ended(&out),
        [FireOutcome::Failed {
            detail: "The pulse did not end".to_owned()
        }]
    );
}

#[test]
fn s12_c6_a_door_word_during_the_step_stops_it() {
    let mut m = idle(true);
    fire(&mut m, 10, 1_000);
    let out = m.handle(Event::ControllerWord(Some("Door".to_owned())));
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::Stop))
    );
}

#[test]
fn s12_c6_the_controller_refusing_alarm_reset_and_loss_each_answer_once() {
    let mut m = idle(false);
    fire(&mut m, 10, 1_000);
    let out = m.handle(Event::FireRefused {
        detail: "No recent status.".to_owned(),
    });
    assert_eq!(
        ended(&out),
        [FireOutcome::Refused {
            detail: "No recent status.".to_owned()
        }]
    );

    let mut m = idle(false);
    fire(&mut m, 10, 1_000);
    let out = m.handle(Event::PulseFailed {
        detail: "Bad line".to_owned(),
    });
    assert_eq!(
        ended(&out),
        [FireOutcome::Failed {
            detail: "Bad line".to_owned()
        }]
    );

    let mut m = idle(false);
    fire(&mut m, 10, 1_000);
    let out = m.handle(Event::ControllerReset);
    assert_eq!(ended(&out).len(), 1);
    assert!(matches!(ended(&out)[0], FireOutcome::Failed { .. }));

    let mut m = idle(false);
    fire(&mut m, 10, 1_000);
    let out = m.handle(Event::Alarm {
        text: "Hard limit".to_owned(),
    });
    assert!(matches!(
        ended(&out).as_slice(),
        [FireOutcome::Failed { .. }]
    ));
    assert_eq!(m.state(), State::Alarm);

    let mut m = idle(false);
    fire(&mut m, 10, 1_000);
    let out = m.handle(Event::ControllerLost);
    assert_eq!(ended(&out), [FireOutcome::Lost]);
}

#[test]
fn s12_c12_a_member_is_owner_required_and_nothing_is_taken() {
    let mode = Mode::Configured;
    let message = Message::FireTest {
        s: 10,
        dwell_ms: 1_000,
    };
    assert_eq!(
        admit(mode, Some(Role::Member), &message),
        Err(ErrorCode::OwnerRequired)
    );
    assert_eq!(admit(mode, Some(Role::Owner), &message), Ok(()));
}
