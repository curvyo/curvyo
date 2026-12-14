//! `specs/3q0n` slice 4 at the job machine and the wire: a typed jog moves like a step, a member
//! has no jog, a running job refuses it, and a malformed one is refused before anything moves
//! (S4-C3, S4-C4, S4-C5, S4-C9; the jog rules of `0118` are the tests of `jog_0118.rs`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

mod common;

use common::{JOB_TEXT, chunk, job_id, submit};
use curvyo_connector_core::{
    CodecError, ControllerCommand, ErrorCode, Event, Feed, JobKind, JogAxis, JogDirection, Machine,
    Message, Millimetres, Mode, Options, Output, Peer, Role, State, admit, decode, encode,
};

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn machine() -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m
}

fn by(axis: JogAxis, distance: f64, feed: f64, hold: bool) -> Message {
    Message::JogBy {
        axis,
        direction: JogDirection::Minus,
        distance: Millimetres(distance),
        feed: Feed(feed),
        hold,
    }
}

fn say(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn refusal(out: &Output) -> Option<(ErrorCode, String)> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, message } => Some((*code, message.clone())),
        _ => None,
    })
}

#[test]
fn s4_c05_a_typed_jog_goes_to_the_controller_with_its_own_distance_and_feed() {
    let mut m = machine();
    let out = say(&mut m, by(JogAxis::Y, 2.5, 600.0, false));
    assert_eq!(
        out.commands,
        vec![ControllerCommand::Jog {
            axis: JogAxis::Y,
            direction: JogDirection::Minus,
            distance: Millimetres(2.5),
            feed: Feed(600.0),
            homed: false,
        }]
    );
    assert_eq!(m.state(), State::Jogging);
    let mut held = machine();
    let out = say(&mut held, by(JogAxis::X, 7.0, 450.0, true));
    assert_eq!(
        out.commands,
        vec![ControllerCommand::JogHold {
            axis: JogAxis::X,
            direction: JogDirection::Minus,
            feed: Feed(450.0),
            homed: false,
        }]
    );
}

#[test]
fn s4_c03_a_member_gets_owner_required_and_nothing_moves() {
    let message = by(JogAxis::X, 1.0, 1_000.0, false);
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &message),
        Err(ErrorCode::OwnerRequired)
    );
    assert_eq!(admit(Mode::Configured, Some(Role::Owner), &message), Ok(()));
    assert_eq!(
        admit(Mode::Configured, None, &message),
        Err(ErrorCode::PairingRequired)
    );
}

#[test]
fn s4_c04_a_running_job_refuses_a_typed_jog_in_words_and_sends_nothing() {
    let mut m = machine();
    say(&mut m, submit(JOB_TEXT, JobKind::Job));
    say(&mut m, chunk(0, JOB_TEXT));
    say(&mut m, Message::Start { job_id: job_id() });
    assert_eq!(m.state(), State::Running);
    let out = say(&mut m, by(JogAxis::X, 1.0, 1_000.0, false));
    assert_eq!(
        refusal(&out),
        Some((ErrorCode::WrongState, "A job is running.".to_owned()))
    );
    assert_eq!(out.commands, Vec::new());
    assert_eq!(m.state(), State::Running);
    say(&mut m, Message::Pause);
    let out = say(&mut m, by(JogAxis::X, 1.0, 1_000.0, true));
    assert_eq!(out.commands, Vec::new());
    assert!(refusal(&out).is_some());
}

#[test]
fn s4_c05_a_typed_jog_outside_the_range_is_malformed_and_never_reaches_the_machine() {
    let line = |distance: &str, feed: &str| {
        format!(
            r#"{{"type":"JogBy","axis":"X","direction":"Plus","distance":{distance},"feed":{feed}}}"#
        )
    };
    assert!(matches!(
        decode(&line("1.5", "800")),
        Ok(Message::JogBy { .. })
    ));
    for (distance, feed) in [
        ("0", "800"),
        ("-1", "800"),
        ("10000.5", "800"),
        ("1", "0"),
        ("1", "-5"),
        ("1", "100001"),
    ] {
        assert!(
            matches!(decode(&line(distance, feed)), Err(CodecError::Malformed(_))),
            "{distance} {feed}"
        );
    }
    let text = encode(&by(JogAxis::Z, 2.5, 600.0, false)).unwrap();
    assert!(matches!(decode(&text), Ok(Message::JogBy { .. })));
}
