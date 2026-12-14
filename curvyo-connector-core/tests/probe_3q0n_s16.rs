//! `specs/3q0n` slice 16 (S16-C2 to C5, C11, C12): the probing leg in the job machine, by the
//! injected clock; no wall time. Each refusal gives one `Error` and no command.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use curvyo_connector_core::{
    ControllerCommand, ErrorCode, Event, Feed, JogAxis, Machine, Message, Millimetres, Mode,
    Options, Output, Peer, ProbeResult, ProbeSign, Role, State, TravelBox, admit,
};

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn idle() -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m
}

fn leg(axis: JogAxis, direction: ProbeSign, travel: f64) -> Message {
    Message::Probe {
        axis,
        direction,
        max_travel: Millimetres(travel),
        feed: Feed(100.0),
    }
}

fn probe(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, owner()))
}

fn error_of(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

fn probed(out: &Output) -> Vec<Message> {
    out.messages
        .iter()
        .filter(|m| matches!(m, Message::Probed { .. }))
        .cloned()
        .collect()
}

fn started(out: &Output) -> bool {
    out.commands
        .iter()
        .any(|c| matches!(c, ControllerCommand::Probe { .. }))
}

#[test]
fn s16_c03_a_leg_from_idle_gives_one_command_and_pulsing_then_one_probed() {
    let mut m = idle();
    let out = probe(&mut m, leg(JogAxis::X, ProbeSign::Minus, 20.0));
    assert!(matches!(
        out.commands.as_slice(),
        [ControllerCommand::Probe {
            axis: JogAxis::X,
            direction: ProbeSign::Minus,
            ..
        }]
    ));
    assert_eq!(m.state(), State::Pulsing);
    let at = [Millimetres(-12.5), Millimetres(0.0), Millimetres(-3.0)];
    let out = m.handle(Event::ProbeEnded(ProbeResult::Contact(at)));
    assert_eq!(
        probed(&out),
        [Message::Probed {
            contact: Some(at),
            text: None
        }]
    );
    assert_eq!(m.state(), State::Idle);
    // said once
    assert_eq!(probed(&m.handle(Event::Stopped)), Vec::<Message>::new());
}

#[test]
fn s16_c04_every_end_answers_once_with_the_words_and_leaves_pulsing() {
    let ends = [
        Event::ProbeEnded(ProbeResult::NoContact {
            text: "Probe fail (alarm 5)".to_owned(),
        }),
        Event::ProbeEnded(ProbeResult::Failed {
            detail: "Controller state: Hold.".to_owned(),
        }),
        Event::ProbeEnded(ProbeResult::Refused {
            detail: "No recent status.".to_owned(),
        }),
        Event::Stopped,
        Event::ControllerReset,
        Event::Alarm {
            text: "Hard limit".to_owned(),
        },
        Event::ControllerLost,
    ];
    for end in ends {
        let mut m = idle();
        probe(&mut m, leg(JogAxis::Y, ProbeSign::Plus, 5.0));
        let out = m.handle(end.clone());
        let answers = probed(&out);
        assert_eq!(answers.len(), 1, "{end:?}: {out:?}");
        let Message::Probed { contact, text } = &answers[0] else {
            unreachable!()
        };
        assert!(contact.is_none() && text.is_some(), "{end:?}");
        assert_ne!(m.state(), State::Pulsing, "{end:?}");
    }
}

#[test]
fn s16_c05_a_closed_probe_answers_probe_closed_and_the_machine_is_idle_again() {
    let mut m = idle();
    probe(&mut m, leg(JogAxis::X, ProbeSign::Minus, 20.0));
    let out = m.handle(Event::ProbeEnded(ProbeResult::Closed));
    assert_eq!(error_of(&out), Some(ErrorCode::ProbeClosed));
    assert_eq!(probed(&out), Vec::<Message>::new());
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn s16_c11_stop_during_a_leg_sends_the_stop_and_ends_it_with_nothing_pending() {
    let mut m = idle();
    probe(&mut m, leg(JogAxis::X, ProbeSign::Minus, 20.0));
    let out = m.handle(Event::Message(Message::Stop, owner()));
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::Stop))
    );
    assert_eq!(probed(&out).len(), 1);
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn s16_c02_the_clock_ends_a_leg_that_never_answers() {
    let mut m = idle();
    probe(&mut m, leg(JogAxis::X, ProbeSign::Minus, 20.0));
    // 20 mm at 100 mm/min is 12 s; plus the fresh status and the grace
    let out = m.handle(Event::Clock(Duration::from_secs(12 + 2 + 5)));
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::Stop))
    );
    assert_eq!(probed(&out).len(), 1);
    assert_eq!(m.state(), State::Idle);
}

#[test]
fn s16_c02_a_leg_is_taken_only_when_idle_and_a_second_is_refused() {
    let mut m = idle();
    probe(&mut m, leg(JogAxis::X, ProbeSign::Minus, 20.0));
    let out = probe(&mut m, leg(JogAxis::X, ProbeSign::Minus, 20.0));
    assert_eq!(error_of(&out), Some(ErrorCode::WrongState));
    assert!(!started(&out));
    // no controller
    let mut none = Machine::new(Options::default());
    let out = probe(&mut none, leg(JogAxis::X, ProbeSign::Minus, 20.0));
    assert_eq!(error_of(&out), Some(ErrorCode::WrongState));
    // a busy state word
    let mut m = idle();
    m.handle(Event::ControllerWord(Some("Hold".to_owned())));
    let out = probe(&mut m, leg(JogAxis::X, ProbeSign::Minus, 20.0));
    assert_eq!(error_of(&out), Some(ErrorCode::WrongState));
    assert!(!started(&out));
}

#[test]
fn s16_c02_homing_on_and_not_homed_refuses_even_with_a_known_travel() {
    let mut m = idle();
    // `$22=1` read, not homed
    m.handle(Event::HomingEnabled(Some(true)));
    let out = probe(&mut m, leg(JogAxis::X, ProbeSign::Minus, 20.0));
    assert_eq!(error_of(&out), Some(ErrorCode::HomeRequired));
    assert!(!started(&out));
}

#[test]
fn s16_c02_bounds_and_the_travel_limit_refuse_before_a_byte() {
    for (travel, code) in [
        (0.9, ErrorCode::Malformed),
        (501.0, ErrorCode::Malformed),
        (f64::NAN, ErrorCode::Malformed),
    ] {
        let mut m = idle();
        let out = probe(&mut m, leg(JogAxis::X, ProbeSign::Minus, travel));
        assert_eq!(error_of(&out), Some(code), "{travel}");
        assert!(!started(&out));
    }
    // homed, X at -30 of a [-200, 0] travel: towards plus 29 mm is allowed, 29.5 mm is not
    let mut m = idle();
    m.handle(Event::Homed);
    m.handle(Event::Travel(Some(TravelBox::new(
        [200.0, 200.0],
        [false, false],
    ))));
    m.handle(Event::MachinePosition {
        machine: Some([Millimetres(-30.0), Millimetres(-100.0), Millimetres(0.0)]),
        offset: None,
    });
    let out = probe(&mut m, leg(JogAxis::X, ProbeSign::Plus, 29.5));
    assert_eq!(error_of(&out), Some(ErrorCode::OutsideTravel));
    assert!(!started(&out));
    let out = probe(&mut m, leg(JogAxis::X, ProbeSign::Plus, 29.0));
    assert!(started(&out));
}

#[test]
fn s16_c12_a_member_is_owner_required_and_nothing_is_taken() {
    let message = leg(JogAxis::X, ProbeSign::Minus, 20.0);
    let mode = Mode::Configured;
    assert_eq!(
        admit(mode, Some(Role::Member), &message),
        Err(ErrorCode::OwnerRequired)
    );
    assert_eq!(admit(mode, Some(Role::Owner), &message), Ok(()));
}
