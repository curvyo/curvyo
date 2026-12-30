//! `specs/0161-cnc-output` slice 8, core (criteria 96, 97, 99, 103; adrs CN40, CN41): `SetZero`
//! taken and refused per state, Z jogs, and the hold at a tool change through which a jog, Zero
//! and Home are taken and after which the job resumes.
#![allow(clippy::unwrap_used)]

mod common;

use common::{chunk, fixture, job_id, sha256_hex};
use curvyo_connector_core::{
    ControllerCommand, Dialect, ErrorCode, Event, JobKind, JobMode, JogAxis, JogDirection, JogStep,
    Machine, Message, Options, Output, Peer, State, ZeroAxes, decode, encode,
};

const JOB: &str = "G21 G90\nG0 Z30\n(Tool change: T2 Drill 3 mm)\nM0\nM3 S12000\nG1 Z-1 F300\n";

fn app(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, Peer::host()))
}

fn machines() -> [Machine; 2] {
    let speak = |m: Machine| m.speaking(Dialect::Gcode, Some(JobMode::Spindle));
    [
        speak(Machine::new(Options::default())),
        speak(Machine::confirming(Options::default())),
    ]
}

fn idle(mut m: Machine) -> Machine {
    m.handle(Event::ControllerConnected);
    m
}

/// A spindle job, started, held at its `M0` after its three lines before it.
fn held(m: Machine) -> Machine {
    let mut m = idle(m);
    app(
        &mut m,
        Message::SubmitJob {
            job_id: job_id(),
            name: "parts.nc".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            bytes: JOB.len() as u64,
            sha256: sha256_hex(JOB),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
    );
    app(&mut m, chunk(0, JOB));
    assert_eq!(m.state(), State::Ready);
    app(&mut m, Message::Start { job_id: job_id() });
    assert_eq!(m.state(), State::Running);
    m.handle(Event::Progress {
        line: 3,
        elapsed_ms: 10,
    });
    m.handle(Event::ChangeHeld);
    m
}

fn zero(axes: ZeroAxes) -> Message {
    Message::SetZero { axes }
}

fn jog_z(direction: JogDirection) -> Message {
    Message::Jog {
        axis: JogAxis::Z,
        direction,
        step: JogStep::One,
        hold: false,
    }
}

fn refusal(out: &Output) -> Option<&str> {
    out.messages.iter().find_map(|m| match m {
        Message::Error {
            code: ErrorCode::WrongState,
            message,
        } => Some(message.as_str()),
        _ => None,
    })
}

fn tool_change(m: &Machine) -> Option<String> {
    match m.status() {
        Message::Status { tool_change, .. } => tool_change,
        _ => unreachable!(),
    }
}

#[test]
fn c97_set_zero_is_written_in_idle_and_refused_while_a_job_runs() {
    for m in machines() {
        let mut m = idle(m);
        let out = app(&mut m, zero(ZeroAxes::Xy));
        assert_eq!(
            out.commands,
            [ControllerCommand::SetZero { axes: ZeroAxes::Xy }]
        );
        assert_eq!(m.state(), State::Idle, "nothing moves, the state stays");
        let mut running = held(m.clone());
        app(&mut running, Message::Resume { skip_addons: false });
        running.handle(Event::Resumed);
        assert_eq!(running.state(), State::Running);
        let out = app(&mut running, zero(ZeroAxes::Z));
        assert_eq!(out.commands, []);
        assert_eq!(refusal(&out), Some("A job is running."));
        let mut alarm = idle(m.clone());
        alarm.handle(Event::Alarm {
            text: "Hard limit".into(),
        });
        assert_eq!(refusal(&app(&mut alarm, zero(ZeroAxes::Z))), Some("Alarm."));
        let mut jogging = idle(m);
        app(&mut jogging, jog_z(JogDirection::Minus));
        assert_eq!(jogging.state(), State::Jogging);
        assert_eq!(
            refusal(&app(&mut jogging, zero(ZeroAxes::Z))),
            Some("Jogging.")
        );
    }
}

#[test]
fn c99_the_hold_is_paused_with_its_comment_and_takes_jog_zero_and_home() {
    for m in machines() {
        let mut m = held(m);
        assert_eq!(m.state(), State::Paused);
        assert_eq!(
            tool_change(&m).as_deref(),
            Some("Tool change: T2 Drill 3 mm")
        );
        let out = app(&mut m, jog_z(JogDirection::Minus));
        assert!(matches!(
            out.commands.as_slice(),
            [ControllerCommand::Jog {
                axis: JogAxis::Z,
                direction: JogDirection::Minus,
                ..
            }]
        ));
        assert_eq!(m.state(), State::Jogging);
        assert!(tool_change(&m).is_some(), "the hold stays through its jog");
        m.handle(Event::JogEnded);
        assert_eq!(m.state(), State::Paused, "back to the hold, not Idle");
        assert!(m.held_job().is_some());
        let out = app(&mut m, zero(ZeroAxes::Z));
        assert_eq!(
            out.commands,
            [ControllerCommand::SetZero { axes: ZeroAxes::Z }]
        );
        app(&mut m, Message::Home);
        assert_eq!(m.state(), State::Homing);
        m.handle(Event::Homed);
        assert_eq!(m.state(), State::Paused, "back to the hold after Home");
        let out = app(&mut m, Message::Resume { skip_addons: false });
        assert_eq!(out.commands, [ControllerCommand::Resume]);
        m.handle(Event::Resumed);
        assert_eq!(m.state(), State::Running);
        assert_eq!(tool_change(&m), None, "the hold ends with the resume");
        m.handle(Event::LineAdded {
            line: "G90 G0 Z30".into(),
        });
        assert_eq!(m.state(), State::Running, "the added line changes nothing");
    }
}

#[test]
fn c99_a_plain_pause_takes_no_jog_and_an_alarm_in_the_hold_interrupts_the_job() {
    for m in machines() {
        let mut m = held(m.clone());
        app(&mut m, Message::Resume { skip_addons: false });
        m.handle(Event::Resumed);
        app(&mut m, Message::Pause);
        m.handle(Event::Held);
        assert_eq!(m.state(), State::Paused);
        assert_eq!(tool_change(&m), None);
        assert_eq!(
            refusal(&app(&mut m, jog_z(JogDirection::Plus))),
            Some("A job is running.")
        );
    }
    for m in machines() {
        let mut m = held(m);
        app(&mut m, jog_z(JogDirection::Plus));
        let out = m.handle(Event::Alarm {
            text: "Hard limit".into(),
        });
        assert_eq!(m.state(), State::Alarm);
        assert!(
            out.messages
                .iter()
                .any(|m| matches!(m, Message::JobList { waiting, .. } if waiting.iter().any(|e| e.interrupted_at == Some(3)))),
            "the held job is listed as interrupted at its line"
        );
    }
}

#[test]
fn c97_c99_goldens_of_set_zero_and_the_hold_status() {
    for (file, message) in [
        ("messages/command_set_zero_xy.json", zero(ZeroAxes::Xy)),
        ("messages/command_set_zero_z.json", zero(ZeroAxes::Z)),
        (
            "messages/command_jog_z.json",
            Message::Jog {
                axis: JogAxis::Z,
                direction: JogDirection::Minus,
                step: JogStep::Hundredth,
                hold: false,
            },
        ),
    ] {
        let golden = fixture(file);
        assert_eq!(encode(&message).unwrap(), golden.trim_end(), "{file}");
        assert_eq!(decode(golden.trim_end()).unwrap(), message);
    }
    let [m, _] = machines();
    let status = held(m).status();
    let golden = fixture("messages/status_tool_change.json");
    assert_eq!(encode(&status).unwrap(), golden.trim_end());
}
