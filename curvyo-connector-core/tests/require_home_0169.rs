//! `specs/0169` criterion 19 (adrs L7): with `require_home` a job's `Start` and a restart from a
//! line are refused with `HomeRequired` until the controller has been homed; Home, Jog and Go to
//! point are not; nothing reaches the controller on a refusal.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::assert_is_empty)]

mod common;

use std::fmt::Write as _;
use std::sync::Arc;

use common::{JOB_TEXT, chunk, job_id, sha256_hex, submit};
use curvyo_connector_core::{
    ControllerCommand, Entry, ErrorCode, Event, Item, JobKind, JogAxis, JogDirection, JogStep,
    Machine, Message, Millimetres, Options, Output, Peer, Role, StartRule, State, StopPoint,
};
use uuid::Uuid;

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn member() -> Peer {
    Peer::new("Phone", Role::Member)
}

fn send(machine: &mut Machine, message: Message, peer: &Peer) -> Output {
    machine.handle(Event::Message(message, peer.clone()))
}

fn start(machine: &mut Machine, peer: &Peer) -> Output {
    send(machine, Message::Start { job_id: job_id() }, peer)
}

fn home_required(out: &Output) -> bool {
    out.messages.iter().any(|m| {
        matches!(m, Message::Error { code: ErrorCode::HomeRequired, message } if message == "Home the machine first")
    })
}

fn any_error(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

/// A connected machine with a `Ready` job, `require_home` as given, not homed.
fn ready(rule: StartRule, require_home: bool, confirming: bool, sender: &Peer) -> Machine {
    let options = Options { start_rule: rule };
    let mut machine = if confirming {
        Machine::confirming(options)
    } else {
        Machine::new(options)
    };
    machine.set_require_home(require_home);
    machine.handle(Event::ControllerConnected);
    send(&mut machine, submit(JOB_TEXT, JobKind::Job), sender);
    send(&mut machine, chunk(0, JOB_TEXT), sender);
    assert_eq!(machine.state(), State::Ready);
    machine
}

#[test]
fn without_the_key_start_works_as_today() {
    for confirming in [false, true] {
        let mut m = ready(StartRule::Immediate, false, confirming, &owner());
        let out = start(&mut m, &owner());
        assert_eq!(any_error(&out), None);
        assert_eq!(m.state(), State::Running);
    }
}

#[test]
fn an_unhomed_start_is_refused_writes_nothing_and_works_after_home() {
    for rule in [
        StartRule::Immediate,
        StartRule::LocalPress,
        StartRule::OwnerConfirms,
    ] {
        for confirming in [false, true] {
            let mut m = ready(rule, true, confirming, &owner());
            let out = start(&mut m, &owner());
            assert!(home_required(&out), "{rule:?} {out:?}");
            assert!(out.commands.is_empty(), "no byte reaches the controller");
            assert_eq!(m.state(), State::Ready, "{rule:?}: the job is kept");

            // Home stays allowed; a rule that confirms a member's Home is not tested here.
            if rule != StartRule::OwnerConfirms || confirming {
                let out = send(&mut m, Message::Home, &owner());
                assert_ne!(any_error(&out), Some(ErrorCode::HomeRequired));
            }
            let mut m = ready(rule, true, confirming, &owner());
            m.handle(Event::Homed);
            let out = start(&mut m, &owner());
            let next = if rule == StartRule::LocalPress {
                State::AwaitingLocalStart
            } else {
                State::Running
            };
            assert_eq!(any_error(&out), None, "{rule:?}");
            assert_eq!(m.state(), next, "{rule:?}");
        }
    }
}

#[test]
fn a_members_start_is_refused_at_once_and_never_waits_for_an_owner() {
    let mut m = ready(StartRule::OwnerConfirms, true, true, &member());
    let out = start(&mut m, &member());
    assert!(home_required(&out), "{out:?}");
    assert_eq!(m.state(), State::Ready, "no request is queued");
    m.handle(Event::Homed);
    start(&mut m, &member());
    assert_eq!(m.state(), State::AwaitingLocalStart);
    // The owner's confirmation counts as a start too: losing the home in between refuses it.
    m.handle(Event::ControllerReset);
    let out = start(&mut m, &owner());
    assert!(home_required(&out), "{out:?}");
    assert!(out.commands.is_empty());
    assert_eq!(m.state(), State::AwaitingLocalStart, "the request waits on");
}

#[test]
fn home_jog_and_go_to_point_are_not_refused_for_a_missing_home() {
    let jog = Message::Jog {
        axis: JogAxis::X,
        direction: JogDirection::Plus,
        step: JogStep::One,
        hold: false,
    };
    let go = Message::GoToPoint {
        x: Millimetres(5.0),
        y: Millimetres(5.0),
        pulse: None,
    };
    for message in [Message::Home, jog, go] {
        // One machine each: a started move would make the next message a wrong state.
        let mut m = ready(StartRule::OwnerConfirms, true, true, &owner());
        let out = send(&mut m, message.clone(), &owner());
        assert_ne!(any_error(&out), Some(ErrorCode::HomeRequired), "{out:?}");
        if message == Message::Home {
            assert_eq!(any_error(&out), None);
            assert!(out.commands.contains(&ControllerCommand::Home));
        }
    }
}

fn restart_text() -> String {
    let mut text = "G21\nG90\nM4 S0\n".to_owned();
    for i in 0..40 {
        let _ = writeln!(text, "G1 X{i} Y5 F600 S500");
    }
    text.push_str("M5\n");
    text
}

fn interrupted_machine(require_home: bool, homed: bool) -> Machine {
    let text = restart_text();
    let mm = |v: [f64; 3]| Some(v.map(Millimetres));
    let entry = Entry {
        job_id: Uuid::from_u128(7),
        name: "sign.gcode".into(),
        lines: u32::try_from(text.lines().count()).unwrap(),
        bytes: text.len() as u64,
        sha256: sha256_hex(&text),
        sent_by: "Phone".into(),
        dialect: curvyo_connector_core::Dialect::Gcode,
        mode: Some(curvyo_connector_core::JobMode::Laser),
        run_next_by: None,
        map: None,
        change_plan: None,
        run_offset: None,
        turn: None,
        references: Default::default(),
        interrupted_at: Some(43),
        stop: Some(StopPoint {
            machine_position: mm([-100.0, -100.0, 0.0]),
            work_offset: mm([0.0; 3]),
            run_from: 1,
            exact: true,
            length: None,
        }),
        interrupt_cause: None,
    };
    let mut machine = Machine::new(Options::default());
    machine.set_require_home(require_home);
    machine.handle(Event::ControllerConnected);
    machine.restore(vec![Item {
        entry,
        text: Arc::from(text.as_str()),
    }]);
    machine.handle(Event::MachinePosition {
        machine: mm([-50.0, -50.0, 0.0]),
        offset: mm([0.0; 3]),
    });
    if homed {
        machine.handle(Event::Homed);
    }
    machine
}

fn restart(machine: &mut Machine) -> Output {
    let message = Message::RestartFromLine {
        job_id: Uuid::from_u128(7),
        line: 28,
    };
    send(machine, message, &owner())
}

#[test]
fn a_restart_from_a_line_needs_the_home_too() {
    let mut m = interrupted_machine(true, false);
    let out = restart(&mut m);
    assert!(home_required(&out), "{out:?}");
    assert!(out.commands.is_empty());
    assert!(out.list_log.is_empty(), "nothing was restarted");

    let mut m = interrupted_machine(true, true);
    let out = restart(&mut m);
    assert_eq!(any_error(&out), None, "{out:?}");
    assert!(!out.commands.is_empty());

    // The key off: the same unhomed restart is not refused for it (its own causes may be).
    let mut m = interrupted_machine(false, false);
    assert_ne!(any_error(&restart(&mut m)), Some(ErrorCode::HomeRequired));
}
