//! `specs/3q0n` slice 4, criterion S4-C7 at the job machine: a held jog belongs to the client
//! that started it (only its keep-alives and its release count, Stop from any owner still ends
//! it), and a controller state outside the jog ends any jog at once with the cancel.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use curvyo_connector_core::{
    ControllerCommand, ErrorCode, Event, Feed, JogAxis, JogDirection, Machine, Message,
    Millimetres, Options, Output, Peer, Role, State,
};

fn holder() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn other() -> Peer {
    Peer::new("Phone", Role::Owner)
}

fn machine(confirming: bool) -> Machine {
    let mut m = if confirming {
        Machine::confirming(Options::default())
    } else {
        Machine::new(Options::default())
    };
    m.handle(Event::ControllerConnected);
    m
}

fn press(hold: bool) -> Message {
    Message::JogBy {
        axis: JogAxis::X,
        direction: JogDirection::Plus,
        distance: Millimetres(5.0),
        feed: Feed(1_000.0),
        hold,
    }
}

fn as_peer(m: &mut Machine, message: Message, peer: &Peer) -> Output {
    m.handle(Event::Message(message, peer.clone()))
}

fn at(m: &mut Machine, ms: u64) -> Output {
    m.handle(Event::Clock(Duration::from_millis(ms)))
}

fn refusal(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

fn detail(m: &Machine) -> Option<String> {
    match m.status() {
        Message::Status { detail, .. } => detail,
        _ => None,
    }
}

/// A hold started by `holder()` at 0 ms.
fn held(confirming: bool) -> Machine {
    let mut m = machine(confirming);
    at(&mut m, 0);
    let out = as_peer(&mut m, press(true), &holder());
    assert!(matches!(
        out.commands.as_slice(),
        [ControllerCommand::JogHold { .. }]
    ));
    assert_eq!(m.state(), State::Jogging);
    m
}

#[test]
fn s4_c7_another_clients_keep_alive_is_refused_and_does_not_extend_the_hold() {
    let mut m = held(false);
    for ms in [100, 200, 280] {
        at(&mut m, ms);
        let out = as_peer(&mut m, Message::JogKeep, &other());
        assert_eq!(refusal(&out), Some(ErrorCode::WrongState));
        assert_eq!(out.commands, Vec::new());
    }
    let out = at(&mut m, 300);
    assert_eq!(out.commands, vec![ControllerCommand::JogCancel]);
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn s4_c7_the_holders_keep_alive_still_extends_the_hold() {
    let mut m = held(false);
    at(&mut m, 200);
    let out = as_peer(&mut m, Message::JogKeep, &holder());
    assert_eq!(refusal(&out), None);
    assert_eq!(at(&mut m, 450).commands, Vec::new());
    assert_eq!(m.state(), State::Jogging);
    assert_eq!(at(&mut m, 500).commands, vec![ControllerCommand::JogCancel]);
}

#[test]
fn s4_c7_another_clients_press_or_release_during_a_hold_is_refused_and_changes_nothing() {
    let mut m = held(true);
    for message in [press(true), press(false), Message::JogStop] {
        let out = as_peer(&mut m, message.clone(), &other());
        assert_eq!(refusal(&out), Some(ErrorCode::WrongState), "{message:?}");
        assert!(out.commands.is_empty(), "{message:?}");
        assert_eq!(m.state(), State::Jogging);
    }
    let out = as_peer(&mut m, Message::JogStop, &holder());
    assert_eq!(out.commands, vec![ControllerCommand::JogCancel]);
}

#[test]
fn s4_c7_stop_from_any_owner_still_cancels_a_hold() {
    let mut m = held(false);
    let out = as_peer(&mut m, Message::Stop, &other());
    assert_eq!(out.commands, vec![ControllerCommand::JogCancel]);
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn s4_c7_a_release_after_the_hold_ended_changes_nothing_for_anyone() {
    let mut m = held(false);
    as_peer(&mut m, Message::JogStop, &holder());
    for peer in [holder(), other()] {
        let out = as_peer(&mut m, Message::JogStop, &peer);
        assert!(out.commands.is_empty() && refusal(&out).is_none());
        let out = as_peer(&mut m, Message::JogKeep, &peer);
        assert!(out.commands.is_empty() && refusal(&out).is_none());
    }
}

#[test]
fn s4_c7_a_foreign_controller_state_ends_a_hold_at_once_with_the_cancel_and_its_words() {
    for word in ["Door:0", "Check", "Sleep", "Home"] {
        let mut m = held(true);
        let out = m.handle(Event::ControllerWord(Some(word.to_owned())));
        assert_eq!(out.commands, vec![ControllerCommand::JogCancel], "{word}");
        assert_ne!(m.state(), State::Jogging, "{word}");
        let words = detail(&m).unwrap_or_default();
        assert!(words.contains(word), "{word}: {words:?}");
        // The holder's late keep-alive and release change nothing.
        let out = as_peer(&mut m, Message::JogKeep, &holder());
        assert_eq!(out.commands, Vec::new());
        at(&mut m, 1_000);
        assert_ne!(m.state(), State::Jogging);
    }
}

#[test]
fn s4_c7_a_foreign_controller_state_ends_a_closed_step_too() {
    let mut m = machine(true);
    as_peer(&mut m, press(false), &holder());
    assert_eq!(m.state(), State::Jogging);
    let out = m.handle(Event::ControllerWord(Some("Door:0".to_owned())));
    assert_eq!(out.commands, vec![ControllerCommand::JogCancel]);
    assert_ne!(m.state(), State::Jogging);
}

#[test]
fn s4_c7_a_word_that_leaves_changes_nothing_after_the_jog() {
    let mut m = held(true);
    m.handle(Event::ControllerWord(Some("Door:0".to_owned())));
    let out = m.handle(Event::ControllerWord(None));
    assert_eq!(out.commands, Vec::new());
}
