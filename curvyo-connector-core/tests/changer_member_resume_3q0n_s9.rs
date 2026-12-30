//! A member's `Resume` never releases the changer's "Tool is out of the holder" hold (`specs/3q0n`
//! S9-C7, C18): the row's press is the owner's, and a bare Resume counts as it only from an owner.
//! In configured mode the start rule is `OwnerConfirms`: a member's Resume waits for an owner. (In
//! foreground mode every paired client is a member and the terminal's operator is the authority.)
#![allow(clippy::unwrap_used, clippy::cast_possible_truncation, missing_docs)]

mod common;

use common::sha256_hex;
use curvyo_connector_core::change_guide::{
    ChangePlan, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row,
};
use curvyo_connector_core::{
    ControllerCommand, Dialect, Event, JobKind, JobMode, Machine, Message, Millimetres, Mode,
    Options, Output, Peer, Role, StartRule, State, admit,
};
use uuid::Uuid;

const TEXT: &str = "G21\nG90\nM3 S12000\nG1 X1 Y1 F600\nM5\nG4 P3\nG53 G0 Z-5\nG53 G0 X-100 Y-20\n\
G53 G0 Z-30\nM8\nG4 P1.5\n(Tool is out of the holder: T1)\nM0\nG53 G0 Z-5\nG53 G0 X-120 Y-20\n\
G53 G0 Z-30\nM9\nG4 P1.5\n(Tool is in the holder: T2)\nM0\nG53 G0 Z-5\nG53 G0 X-60 Y-10\n\
G53 G0 X-30 Y-40\nG91 G38.2 Z-55 F50\nG90\nG53 G0 Z-5\n(Set Z again)\nM0\nM3 S12000\nG4 P3\nG1 X2 Y2 F600\n";

fn mm(v: [f64; 2]) -> [Millimetres; 2] {
    v.map(Millimetres)
}

fn plan() -> ChangePlan {
    ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: vec![PlannedChange {
            tool: 2,
            reference: false,
            change_at: None,
            holds: vec![
                PlannedHold {
                    line: 13,
                    rows: vec![Row::AtPocketOut, Row::ToolOutOfHolder],
                },
                PlannedHold {
                    line: 20,
                    rows: vec![Row::AtPocketIn, Row::ToolInHolder],
                },
                PlannedHold {
                    line: 28,
                    rows: vec![Row::ProbeTouched, Row::LengthStored, Row::Release],
                },
            ],
            measure: Some(MeasurePlan {
                first: 21,
                last: 26,
                kind: MeasureKind::ChangerSensor {
                    out: mm([-100.0, -20.0]),
                    into: mm([-120.0, -20.0]),
                    sensor: mm([-30.0, -40.0]),
                },
            }),
        }],
    }
}

fn at_tool_out_hold(options: Options) -> Machine {
    let id = Uuid::from_u128(91);
    let mut m = Machine::new(options).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    m.handle(Event::Homed);
    let owner = Peer::new("Laptop", Role::Owner);
    for message in [
        Message::SubmitJob {
            job_id: id,
            name: "atc.nc".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            bytes: TEXT.len() as u64,
            sha256: sha256_hex(TEXT),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
        Message::JobChunk {
            job_id: id,
            index: 0,
            text: TEXT.to_owned(),
        },
        Message::SubmitChangePlan {
            job_id: id,
            plan: plan(),
        },
        Message::Start { job_id: id },
    ] {
        m.handle(Event::Message(message, owner.clone()));
    }
    m.handle(Event::Progress {
        line: 12,
        elapsed_ms: 10,
    });
    m.handle(Event::MachinePosition {
        machine: Some([-100.0, -20.0, -30.0].map(Millimetres)),
        offset: Some([0.0; 3].map(Millimetres)),
    });
    m.handle(Event::ChangeHeld);
    m.handle(Event::ChangeReport {
        spindle_on: None,
        probe_pin: None,
    });
    assert_eq!(m.state(), State::Paused);
    m
}

fn releases(out: &Output) -> bool {
    out.commands.iter().any(|c| {
        matches!(
            c,
            ControllerCommand::Resume
                | ControllerCommand::ResumePlanned { .. }
                | ControllerCommand::ChangeLine(_)
        )
    }) || out
        .change_log
        .iter()
        .any(|l| l.contains("tool_out_of_holder"))
}

#[test]
fn a_members_resume_never_releases_the_tool_out_hold_but_an_owners_does() {
    let mut m = at_tool_out_hold(Options {
        start_rule: StartRule::OwnerConfirms,
    });
    let message = Message::Resume { skip_addons: false };
    // the real admit path first, then the machine for what it lets through
    let out = match admit(Mode::Configured, Some(Role::Member), &message) {
        Ok(()) => m.handle(Event::Message(
            message.clone(),
            Peer::new("Phone", Role::Member),
        )),
        Err(_) => Output::default(),
    };
    assert!(!releases(&out), "{:?} {:?}", out.commands, out.change_log);
    assert_eq!(
        m.state(),
        State::AwaitingLocalStart,
        "the member's Resume waits for an owner"
    );
    // the owner's Resume releases the waiting one; it is the press of the row (OBSERVATION F2) and is logged as it
    let out = m.handle(Event::Message(message, Peer::new("Laptop", Role::Owner)));
    assert!(releases(&out), "{:?}", out.commands);
    assert!(out.change_log.iter().any(|l| l.contains("Laptop")));
}
