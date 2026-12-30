//! `specs/3q0n` slice 7 (S7-C16, C17, C20, C23, C26, ADR bnmk), the job machine: the plan of a job,
//! the Resume gated by the guide, who may press a row, the log, the homed machine and what ends a
//! change. A recording controller is the list of `commands`.
#![allow(clippy::unwrap_used)]

mod common;

use common::{chunk, fixture, job_id, sha256_hex};
use curvyo_connector_core::change_guide::{
    ChangePlan, GuideView, PlannedChange, PlannedHold, Row, RowState,
};
use curvyo_connector_core::{
    ControllerCommand, Dialect, ErrorCode, Event, JobKind, JobMode, Machine, Message, Millimetres,
    Mode, Options, Output, Peer, Role, State, admit, decode, encode,
};

const JOB: &str =
    "G21\nG0 Z5\nM5\nG4 P3\nG53 G0 Z-5\n(Tool change: T2 Drill 3 mm)\nM0\nM3 S12000\nG0 X1\n";

fn plan() -> ChangePlan {
    ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: vec![PlannedChange {
            tool: 2,
            reference: false,
            change_at: None,
            holds: vec![PlannedHold {
                line: 7,
                rows: vec![
                    Row::Stopped,
                    Row::ZSafe,
                    Row::SpindleOff,
                    Row::MotorsHeld,
                    Row::ToolIn,
                    Row::ZIsSet,
                    Row::Release,
                ],
            }],
            measure: None,
        }],
    }
}

fn app(m: &mut Machine, message: Message) -> Output {
    m.handle(Event::Message(message, Peer::host()))
}

fn error_of(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

fn view(m: &Machine) -> Option<GuideView> {
    match m.status() {
        Message::Status { change, .. } => change,
        _ => unreachable!(),
    }
}

/// A started job with the plan, held at its `M0` (line 7) after six answered lines.
fn held(homed: bool) -> (Machine, Output) {
    let mut m =
        Machine::confirming(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    if homed {
        m.handle(Event::Homed);
    }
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
    let out = app(
        &mut m,
        Message::SubmitChangePlan {
            job_id: job_id(),
            plan: plan(),
        },
    );
    assert_eq!(error_of(&out), None);
    let out = app(&mut m, Message::Start { job_id: job_id() });
    (m, out)
}

fn reach(m: &mut Machine) {
    m.handle(Event::Progress {
        line: 6,
        elapsed_ms: 10,
    });
    m.handle(Event::ChangeHeld);
}

fn press(m: &mut Machine, row: Row) -> Output {
    app(m, Message::ConfirmChangeRow { row })
}

#[test]
fn s7_c23_a_job_with_a_plan_is_refused_start_while_not_homed() {
    let (m, out) = held(false);
    assert_eq!(error_of(&out), Some(ErrorCode::HomeRequired));
    assert_eq!(m.state(), State::Ready);
    assert!(
        !out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::Start { .. }))
    );
    let (m, out) = held(true);
    assert_eq!(m.state(), State::Running);
    assert!(matches!(
        out.commands[0],
        ControllerCommand::ChangeRanges(_)
    ));
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::Start { .. }))
    );
}

#[test]
fn s7_c16_resume_at_a_planned_hold_waits_for_every_row_and_is_the_release() {
    let (mut m, _) = held(true);
    reach(&mut m);
    assert_eq!(m.state(), State::Paused);
    let v = view(&m).unwrap();
    assert_eq!(v.tool, 2);
    assert!(v.offered);
    let out = app(&mut m, Message::Resume { skip_addons: false });
    assert_eq!(error_of(&out), Some(ErrorCode::ChangeNotConfirmed));
    assert!(out.commands.is_empty(), "nothing is resumed");
    for row in [Row::SpindleOff, Row::MotorsHeld, Row::ToolIn] {
        assert_eq!(error_of(&press(&mut m, row)), None);
    }
    let out = app(&mut m, Message::Resume { skip_addons: false });
    assert_eq!(
        error_of(&out),
        Some(ErrorCode::ChangeNotConfirmed),
        "Z is set is open"
    );
    press(&mut m, Row::ZIsSet);
    let out = press(&mut m, Row::Release);
    assert_eq!(
        out.commands,
        [ControllerCommand::ResumePlanned { to_safe_z: None }],
        "the toolbar's Resume and the Release are one command"
    );
    assert_eq!(out.change_log, ["change-confirm 1 2 release "]);
    m.handle(Event::Resumed);
    assert_eq!(m.state(), State::Running);
    assert!(view(&m).is_none());
}

#[test]
fn s7_c20_a_member_cannot_press_a_row_and_every_client_sees_the_guide() {
    let message = Message::ConfirmChangeRow { row: Row::ToolIn };
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &message),
        Err(ErrorCode::OwnerRequired)
    );
    assert_eq!(admit(Mode::Configured, Some(Role::Owner), &message), Ok(()));
    assert_eq!(
        admit(Mode::Configured, Some(Role::Member), &Message::RetryChange),
        Err(ErrorCode::OwnerRequired)
    );
    let (mut m, _) = held(true);
    reach(&mut m);
    let out = m.handle(Event::Message(
        Message::ConfirmChangeRow {
            row: Row::SpindleOff,
        },
        Peer::new("workshop", Role::Owner),
    ));
    assert_eq!(out.change_log, ["change-confirm 1 2 spindle_off workshop"]);
    let v = view(&m).unwrap();
    assert!(
        v.rows
            .iter()
            .any(|r| r.row == Row::SpindleOff && r.state == RowState::Confirmed)
    );
}

#[test]
fn s7_c17_stop_ends_the_change_and_clears_the_rows() {
    let (mut m, _) = held(true);
    reach(&mut m);
    press(&mut m, Row::SpindleOff);
    app(&mut m, Message::Stop);
    m.handle(Event::Stopped);
    assert!(view(&m).is_none());
    let (mut again, _) = held(true);
    reach(&mut again);
    let v = view(&again).unwrap();
    assert!(
        v.rows
            .iter()
            .all(|r| r.row == Row::Stopped || r.state == RowState::Waiting)
    );
}

#[test]
fn s7_c26_a_plan_for_another_job_or_not_ready_is_refused_and_a_misfit_is_malformed() {
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    let out = app(
        &mut m,
        Message::SubmitChangePlan {
            job_id: job_id(),
            plan: plan(),
        },
    );
    assert_eq!(error_of(&out), Some(ErrorCode::WrongState));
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
    let mut bad = plan();
    bad.changes[0].holds[0].line = 8;
    let out = app(
        &mut m,
        Message::SubmitChangePlan {
            job_id: job_id(),
            plan: bad,
        },
    );
    assert_eq!(error_of(&out), Some(ErrorCode::Malformed));
    let other = "67e55044-10b1-426f-9247-bb680e5fe0c9".parse().unwrap();
    let out = app(
        &mut m,
        Message::SubmitChangePlan {
            job_id: other,
            plan: plan(),
        },
    );
    assert_eq!(error_of(&out), Some(ErrorCode::UnknownJob));
}

#[test]
fn s7_goldens_the_new_messages_and_the_status_with_a_guide() {
    let (mut m, _) = held(true);
    reach(&mut m);
    let cases = [
        (
            "submit_change_plan",
            Message::SubmitChangePlan {
                job_id: job_id(),
                plan: plan(),
            },
        ),
        (
            "confirm_change_row",
            Message::ConfirmChangeRow { row: Row::ToolIn },
        ),
        ("retry_change", Message::RetryChange),
    ];
    for (name, message) in cases {
        let path = format!(
            "{}/tests/fixtures/messages/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        if std::env::var_os("CURVYO_BLESS").is_some() {
            std::fs::write(&path, encode(&message).unwrap()).unwrap();
        }
        let golden = fixture(&format!("messages/{name}.json"));
        assert_eq!(encode(&message).unwrap(), golden, "encoding of {name}");
        assert_eq!(decode(&golden).unwrap(), message, "decoding of {name}");
    }
    let status = encode(&m.status()).unwrap();
    assert!(status.contains("\"change\""));
    assert_eq!(decode(&status).unwrap(), m.status());
}
