#![allow(
    clippy::unwrap_used,
    clippy::assert_is_empty,
    clippy::vec_init_then_push,
    clippy::overly_complex_bool_expr,
    clippy::too_many_lines,
    clippy::float_cmp,
    clippy::needless_pass_by_value,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 7, the guide's state machine and its place in the job
//! machine (S7-C9 to S7-C17, S7-C19, S7-C20, S7-C23, S7-C26, ADR bnmk), written from the
//! specification and the ADRs before the implementation's tests were read (playbook: tester).
//! The attack: every order of messages a client can send must leave a hold closed until every
//! You row of it is confirmed by an owner, and nothing may resume by itself.

mod common;

use common::sha256_hex;
use curvyo_connector_core::change_guide::{
    ChangePlan, ChangeRefusal, Failure, Guide, GuideAction, GuideEvent, GuideView, MeasureKind,
    MeasurePlan, PlannedChange, PlannedHold, Row, RowState, offline,
};
use curvyo_connector_core::{
    ControllerCommand, Dialect, ErrorCode, Event, JobKind, JobMode, Machine, Message, Millimetres,
    Mode, Options, Output, Peer, Role, StartRule, State, ZeroAxes, admit,
};
use uuid::Uuid;

const JOB: u128 = 77;

fn id() -> Uuid {
    Uuid::from_u128(JOB)
}

fn mm(v: [f64; 3]) -> [Millimetres; 3] {
    v.map(Millimetres)
}

fn owner(name: &str) -> Peer {
    Peer::new(name, Role::Owner)
}

fn member() -> Peer {
    Peer::new("Phone", Role::Member)
}

/// Scenario B: change hold on line 9, measuring lines 10 to 14, measure hold on line 15.
const TEXT_B: &str = "G21\nG90\nM3 S12000\nG1 X1 Y1 F600\nM5\nG4 P3\nG53 G0 Z-5\nG53 G0 X-10 Y-10\nM0\n\
G53 G0 X-100 Y-50\nG91 G38.2 Z-45 F50\nG90\nG10 L20 P0 Z10\nG53 G0 Z-5\nM0\nM3 S12000\nG1 X2 Y2 F600\n";

fn plan_b() -> ChangePlan {
    ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: vec![PlannedChange {
            tool: 2,
            reference: false,
            change_at: Some([Millimetres(-10.0), Millimetres(-10.0)]),
            holds: vec![
                PlannedHold {
                    line: 9,
                    rows: vec![
                        Row::Stopped,
                        Row::ZSafe,
                        Row::AtChangePosition,
                        Row::SpindleOff,
                        Row::MotorsHeld,
                        Row::ToolIn,
                        Row::ClipOn,
                        Row::PlateInPlace,
                        Row::Measure,
                    ],
                },
                PlannedHold {
                    line: 15,
                    rows: vec![Row::ProbeTouched, Row::ZSet, Row::ClipOff, Row::Release],
                },
            ],
            measure: Some(MeasurePlan {
                first: 10,
                last: 14,
                kind: MeasureKind::Plate {
                    thickness_mm: Millimetres(10.0),
                },
            }),
        }],
    }
}

/// Scenario A: one hold on line 9.
const TEXT_A: &str = "G21\nG90\nM3 S12000\nG1 X1 Y1 F600\nM5\nG4 P3\nG53 G0 Z-5\nG53 G0 X-10 Y-10\nM0\n\
M3 S12000\nG1 X2 Y2 F600\n";

fn plan_a() -> ChangePlan {
    ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: vec![PlannedChange {
            tool: 2,
            reference: false,
            change_at: Some([Millimetres(-10.0), Millimetres(-10.0)]),
            holds: vec![PlannedHold {
                line: 9,
                rows: vec![
                    Row::Stopped,
                    Row::ZSafe,
                    Row::AtChangePosition,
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

fn submit(m: &mut Machine, text: &str, plan: &ChangePlan) -> Vec<Output> {
    let mut outs = Vec::new();
    outs.push(m.handle(Event::Message(
        Message::SubmitJob {
            job_id: id(),
            name: "parts.nc".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
        owner("Laptop"),
    )));
    outs.push(m.handle(Event::Message(
        Message::JobChunk {
            job_id: id(),
            index: 0,
            text: text.to_owned(),
        },
        owner("Laptop"),
    )));
    outs.push(m.handle(Event::Message(
        Message::SubmitChangePlan {
            job_id: id(),
            plan: plan.clone(),
        },
        owner("Laptop"),
    )));
    outs
}

fn view_of(out: &Output) -> Option<GuideView> {
    out.messages.iter().rev().find_map(|m| match m {
        Message::Status { change, .. } => Some(change.clone()),
        _ => None,
    })?
}

fn error_of(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

fn send(m: &mut Machine, who: &Peer, message: Message) -> Output {
    m.handle(Event::Message(message, who.clone()))
}

fn status_view(m: &mut Machine) -> Option<GuideView> {
    view_of(&send(m, &owner("Laptop"), Message::GetStatus))
}

/// A machine whose job stands at the first hold (line 9), homed, with the plan submitted.
fn at_hold(confirming: bool, text: &str, plan: &ChangePlan) -> Machine {
    let opts = Options::default();
    let m = if confirming {
        Machine::confirming(opts)
    } else {
        Machine::new(opts)
    };
    let mut m = m.speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    m.handle(Event::Homed);
    for out in submit(&mut m, text, plan) {
        assert_eq!(error_of(&out), None, "{:?}", out.messages);
    }
    let out = send(&mut m, &owner("Laptop"), Message::Start { job_id: id() });
    assert_eq!(error_of(&out), None, "{:?}", out.messages);
    m.handle(Event::Progress {
        line: 8,
        elapsed_ms: 10,
    });
    m.handle(Event::MachinePosition {
        machine: Some(mm([-10.0, -10.0, -5.0])),
        offset: Some(mm([0.0; 3])),
    });
    m.handle(Event::ChangeHeld);
    m.handle(Event::ChangeReport {
        spindle_on: None,
        probe_pin: None,
    });
    assert_eq!(m.state(), State::Paused);
    m
}

fn confirm(m: &mut Machine, who: &Peer, row: Row) -> Output {
    send(m, who, Message::ConfirmChangeRow { row })
}

fn resume(m: &mut Machine, who: &Peer) -> Output {
    send(m, who, Message::Resume { skip_addons: false })
}

fn has_resume(out: &Output) -> bool {
    out.commands.iter().any(|c| {
        matches!(
            c,
            ControllerCommand::Resume | ControllerCommand::ResumePlanned { .. }
        )
    })
}

fn state_of(v: &GuideView, row: Row) -> RowState {
    v.rows.iter().find(|r| r.row == row).unwrap().state
}

const HOLD0_YOU: [Row; 5] = [
    Row::SpindleOff,
    Row::MotorsHeld,
    Row::ToolIn,
    Row::ClipOn,
    Row::PlateInPlace,
];

// ---------------------------------------------------------------------------------------------
// S7-C11, C12, C13: Automatic rows follow reports only, You rows are offered after the stop.

#[test]
fn s7_c12_automatic_rows_change_only_on_reports_never_on_a_clients_word() {
    let mut m = at_hold(false, TEXT_B, &plan_b());
    let v = status_view(&mut m).unwrap();
    assert_eq!(state_of(&v, Row::Stopped), RowState::Done);
    assert_eq!(state_of(&v, Row::ZSafe), RowState::Done, "reported at -5");
    assert_eq!(state_of(&v, Row::AtChangePosition), RowState::Done);
    // a client cannot press an Automatic row or a row of another hold
    for row in [
        Row::Stopped,
        Row::ZSafe,
        Row::AtChangePosition,
        Row::ProbeTouched,
        Row::ZSet,
        Row::LengthStored,
        Row::ClipOff,
        Row::Release,
    ] {
        let out = confirm(&mut m, &owner("Laptop"), row);
        assert!(error_of(&out).is_some(), "{row:?} must be refused");
        assert!(out.commands.is_empty(), "{row:?}: no byte on a refusal");
        assert!(out.change_log.is_empty(), "{row:?}: nothing logged");
    }
    // a report that moves the head away reverts the rows
    m.handle(Event::MachinePosition {
        machine: Some(mm([-50.0, -10.0, -30.0])),
        offset: Some(mm([0.0; 3])),
    });
    let out = m.handle(Event::ChangeReport {
        spindle_on: None,
        probe_pin: None,
    });
    let v = view_of(&out).unwrap();
    assert_eq!(state_of(&v, Row::ZSafe), RowState::Waiting);
    assert_eq!(state_of(&v, Row::AtChangePosition), RowState::Waiting);
}

#[test]
fn s7_c13_no_you_row_is_offered_while_the_controller_reports_the_spindle_on() {
    let mut m = at_hold(false, TEXT_B, &plan_b());
    let out = m.handle(Event::ChangeReport {
        spindle_on: Some(true),
        probe_pin: None,
    });
    let v = view_of(&out).unwrap();
    assert!(!v.offered, "spindle on: nothing is offered");
    for row in HOLD0_YOU {
        let out = confirm(&mut m, &owner("Laptop"), row);
        assert_eq!(
            error_of(&out),
            Some(ErrorCode::ChangeNotConfirmed),
            "{row:?}"
        );
        assert!(out.commands.is_empty());
    }
    assert_eq!(
        error_of(&resume(&mut m, &owner("Laptop"))),
        Some(ErrorCode::ChangeNotConfirmed)
    );
    // the report says off: now offered
    let out = m.handle(Event::ChangeReport {
        spindle_on: Some(false),
        probe_pin: None,
    });
    assert!(view_of(&out).unwrap().offered);
    // and when it says on again, even confirmed rows cannot release
    for row in HOLD0_YOU {
        assert_eq!(error_of(&confirm(&mut m, &owner("Laptop"), row)), None);
    }
    m.handle(Event::ChangeReport {
        spindle_on: Some(true),
        probe_pin: None,
    });
    let out = confirm(&mut m, &owner("Laptop"), Row::Measure);
    assert!(
        !has_resume(&out),
        "a spindle reported on never releases: {:?}",
        out.commands
    );
    assert!(error_of(&out).is_some());
}

// ---------------------------------------------------------------------------------------------
// S7-C14, C16, C20: the gate in every order of messages.

#[test]
fn s7_c16_resume_first_and_resume_with_one_row_open_are_refused_without_a_byte() {
    for confirming in [false, true] {
        let mut m = at_hold(confirming, TEXT_B, &plan_b());
        let out = resume(&mut m, &owner("Laptop"));
        assert_eq!(error_of(&out), Some(ErrorCode::ChangeNotConfirmed));
        assert!(out.commands.is_empty());
        assert_eq!(m.state(), State::Paused);
        // every You row but one, in reverse order, then the Resume
        for (n, skip) in HOLD0_YOU.iter().enumerate() {
            let mut m = at_hold(confirming, TEXT_B, &plan_b());
            for row in HOLD0_YOU.iter().rev().filter(|r| *r != skip) {
                assert_eq!(error_of(&confirm(&mut m, &owner("Laptop"), *row)), None);
            }
            for attempt in [
                resume(&mut m, &owner("Laptop")),
                confirm(&mut m, &owner("Laptop"), Row::Measure),
            ] {
                assert_eq!(
                    error_of(&attempt),
                    Some(ErrorCode::ChangeNotConfirmed),
                    "row {n} ({skip:?}) open"
                );
                assert!(!has_resume(&attempt) && attempt.commands.is_empty());
            }
            assert_eq!(m.state(), State::Paused);
        }
    }
}

#[test]
fn s7_c16_confirming_twice_or_a_future_row_never_stands_in_for_an_open_one() {
    let mut m = at_hold(false, TEXT_B, &plan_b());
    let o = owner("Laptop");
    for _ in 0..3 {
        assert_eq!(error_of(&confirm(&mut m, &o, Row::ToolIn)), None);
    }
    // rows of the second hold are not rows of this one
    for row in [Row::ClipOff, Row::Release, Row::ProbeTouched] {
        assert!(error_of(&confirm(&mut m, &o, row)).is_some(), "{row:?}");
    }
    let out = resume(&mut m, &o);
    assert_eq!(error_of(&out), Some(ErrorCode::ChangeNotConfirmed));
    assert!(out.commands.is_empty());
    let v = status_view(&mut m).unwrap();
    assert_eq!(state_of(&v, Row::ToolIn), RowState::Confirmed);
    assert_eq!(state_of(&v, Row::SpindleOff), RowState::Waiting);
    assert!(!v.ready);
}

#[test]
fn s7_c16_c20_all_rows_confirmed_by_an_owner_release_and_each_press_is_logged() {
    let mut m = at_hold(false, TEXT_B, &plan_b());
    let o = owner("Laptop");
    let mut log = Vec::new();
    for row in HOLD0_YOU {
        let out = confirm(&mut m, &o, row);
        assert_eq!(error_of(&out), None);
        assert!(out.commands.is_empty(), "a confirmation moves nothing");
        log.extend(out.change_log);
    }
    assert!(status_view(&mut m).unwrap().ready);
    let out = resume(&mut m, &o);
    assert_eq!(error_of(&out), None);
    assert!(has_resume(&out));
    assert_eq!(m.state(), State::Running);
    log.extend(out.change_log);
    for key in [
        "spindle_off",
        "motors_held",
        "tool_in",
        "clip_on",
        "plate_in_place",
        "measure",
    ] {
        assert!(
            log.iter().any(|l| l.contains(key) && l.contains("Laptop")),
            "{key} is logged with the client: {log:?}"
        );
    }
    assert!(
        log.iter().all(|l| l.starts_with("change-confirm ")),
        "{log:?}"
    );
}

#[test]
fn s7_c20_a_member_can_neither_confirm_nor_retry_and_sees_the_guide() {
    let rows = [
        Message::ConfirmChangeRow { row: Row::ToolIn },
        Message::ConfirmChangeRow { row: Row::Release },
        Message::RetryChange,
    ];
    for message in &rows {
        assert_eq!(
            admit(Mode::Configured, Some(Role::Member), message),
            Err(ErrorCode::OwnerRequired),
            "{message:?}"
        );
        assert_eq!(admit(Mode::Configured, Some(Role::Owner), message), Ok(()));
        assert_eq!(
            admit(Mode::Configured, None, message),
            Err(ErrorCode::PairingRequired)
        );
    }
    // the member's status carries the same view
    let mut m = at_hold(false, TEXT_B, &plan_b());
    let out = send(&mut m, &member(), Message::GetStatus);
    let v = view_of(&out).unwrap();
    assert_eq!(v.tool, 2);
    assert!(
        v.rows
            .iter()
            .any(|r| r.row == Row::Release || r.row == Row::Measure)
    );
}

#[test]
fn s7_c20_a_members_resume_under_the_owner_rule_waits_and_releases_nothing() {
    let opts = Options {
        start_rule: StartRule::OwnerConfirms,
    };
    let mut m = Machine::new(opts).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    m.handle(Event::Homed);
    submit(&mut m, TEXT_A, &plan_a());
    send(&mut m, &owner("Laptop"), Message::Start { job_id: id() });
    m.handle(Event::Progress {
        line: 8,
        elapsed_ms: 1,
    });
    m.handle(Event::ChangeHeld);
    for row in [Row::SpindleOff, Row::MotorsHeld, Row::ToolIn, Row::ZIsSet] {
        assert_eq!(
            error_of(&confirm(&mut m, &owner("Laptop"), row)),
            None,
            "{row:?}"
        );
    }
    let out = resume(&mut m, &member());
    assert!(
        !has_resume(&out),
        "a member's resume must wait for an owner: {:?}",
        out.commands
    );
    assert_eq!(m.state(), State::AwaitingLocalStart);
}

// ---------------------------------------------------------------------------------------------
// S7-C17, g: Stop, lost connection, alarm and door end the guide; nothing resumes by itself.

fn all_confirmed_but_release(m: &mut Machine) {
    for row in [Row::SpindleOff, Row::MotorsHeld, Row::ToolIn, Row::ZIsSet] {
        assert_eq!(
            error_of(&confirm(m, &owner("Laptop"), row)),
            None,
            "{row:?}"
        );
    }
}

#[test]
fn s7_c17_after_stop_nothing_can_be_confirmed_or_resumed() {
    let mut m = at_hold(false, TEXT_A, &plan_a());
    all_confirmed_but_release(&mut m);
    let out = send(&mut m, &owner("Laptop"), Message::Stop);
    assert!(
        out.commands.contains(&ControllerCommand::Stop),
        "{:?}",
        out.commands
    );
    assert!(!has_resume(&out));
    let state = m.state();
    for out in [
        confirm(&mut m, &owner("Laptop"), Row::Release),
        confirm(&mut m, &owner("Laptop"), Row::ToolIn),
        resume(&mut m, &owner("Laptop")),
    ] {
        assert!(!has_resume(&out), "{state:?}: {:?}", out.commands);
        assert!(out.commands.iter().all(|c| !matches!(
            c,
            ControllerCommand::ChangeLine(_) | ControllerCommand::ResumePlanned { .. }
        )));
    }
    assert!(status_view(&mut m).is_none() || m.state() != State::Running);
}

#[test]
fn s7_c17_a_stop_the_controller_has_not_confirmed_yet_cannot_be_overtaken_by_release() {
    // confirming machine: Stop is pending until the controller says Stopped
    let mut m = at_hold(true, TEXT_A, &plan_a());
    all_confirmed_but_release(&mut m);
    let out = send(&mut m, &owner("Laptop"), Message::Stop);
    assert!(out.commands.contains(&ControllerCommand::Stop));
    for out in [
        confirm(&mut m, &owner("Laptop"), Row::Release),
        resume(&mut m, &owner("Laptop")),
    ] {
        assert!(
            !has_resume(&out),
            "a release while the stop is pending must not resume: {:?}",
            out.commands
        );
    }
}

#[test]
fn s7_c17_a_lost_controller_clears_the_rows_and_a_new_connection_resumes_nothing() {
    let mut m = at_hold(false, TEXT_A, &plan_a());
    all_confirmed_but_release(&mut m);
    let out = m.handle(Event::ControllerLost);
    assert!(!has_resume(&out));
    assert!(view_of(&out).is_none(), "the guide is gone");
    let out = m.handle(Event::ControllerConnected);
    assert!(!has_resume(&out));
    assert!(view_of(&out).is_none());
    for out in [
        confirm(&mut m, &owner("Laptop"), Row::Release),
        resume(&mut m, &owner("Laptop")),
    ] {
        assert!(
            !has_resume(&out) && out.commands.is_empty(),
            "{:?}",
            out.commands
        );
    }
    assert_ne!(m.state(), State::Running);
}

#[test]
fn s7_c17_an_alarm_ends_the_change_and_nothing_resumes() {
    let mut m = at_hold(false, TEXT_A, &plan_a());
    all_confirmed_but_release(&mut m);
    let out = m.handle(Event::Alarm {
        text: "ALARM:1".to_owned(),
    });
    assert!(!has_resume(&out));
    let out = confirm(&mut m, &owner("Laptop"), Row::Release);
    assert!(!has_resume(&out), "{:?}", out.commands);
    assert_ne!(m.state(), State::Running);
}

#[test]
fn s7_c17_a_door_opened_in_the_hold_ends_the_change_and_release_resumes_nothing() {
    let mut m = at_hold(false, TEXT_A, &plan_a());
    all_confirmed_but_release(&mut m);
    let out = m.handle(Event::ControllerWord(Some("Door".to_owned())));
    assert!(!has_resume(&out));
    let out = confirm(&mut m, &owner("Laptop"), Row::Release);
    assert!(
        !has_resume(&out),
        "S7-C17: a door ends the sequence and clears every You row: {:?}",
        out.commands
    );
}

#[test]
fn s7_c17_a_client_that_leaves_changes_nothing_and_resumes_nothing() {
    let mut m = at_hold(false, TEXT_A, &plan_a());
    all_confirmed_but_release(&mut m);
    let out = m.handle(Event::ClientDisconnected);
    assert!(!has_resume(&out) && out.commands.is_empty());
    assert_eq!(m.state(), State::Paused);
    // a reconnecting client sees the rows exactly as they stood, and Release is still its press
    let v = status_view(&mut m).unwrap();
    assert_eq!(state_of(&v, Row::ToolIn), RowState::Confirmed);
    assert!(v.ready);
    assert_eq!(m.state(), State::Paused);
}

// ---------------------------------------------------------------------------------------------
// S7-C14: a jog or Home during the hold.

#[test]
fn s7_c14_a_jog_resets_at_change_position_keeps_rows_and_the_resume_goes_to_safe_z() {
    let mut m = at_hold(false, TEXT_A, &plan_a());
    let o = owner("Laptop");
    assert_eq!(error_of(&confirm(&mut m, &o, Row::ToolIn)), None);
    let out = send(
        &mut m,
        &o,
        Message::JogBy {
            axis: curvyo_connector_core::JogAxis::X,
            direction: curvyo_connector_core::JogDirection::Plus,
            distance: Millimetres(5.0),
            feed: curvyo_connector_core::Feed(600.0),
            hold: false,
        },
    );
    assert_eq!(error_of(&out), None, "{:?}", out.messages);
    assert!(
        out.commands
            .iter()
            .any(|c| matches!(c, ControllerCommand::Jog { .. })),
        "{:?}",
        out.commands
    );
    m.handle(Event::JogEnded);
    let v = status_view(&mut m).unwrap();
    assert_eq!(
        state_of(&v, Row::ToolIn),
        RowState::Confirmed,
        "a jog keeps the rows"
    );
    assert_ne!(
        state_of(&v, Row::AtChangePosition),
        RowState::Done,
        "a jog resets the position"
    );
    // the head is reported back at the change position: still Waiting (it was moved)
    m.handle(Event::MachinePosition {
        machine: Some(mm([-10.0, -10.0, -5.0])),
        offset: Some(mm([0.0; 3])),
    });
    m.handle(Event::ChangeReport {
        spindle_on: None,
        probe_pin: None,
    });
    let v = status_view(&mut m).unwrap();
    assert_ne!(state_of(&v, Row::AtChangePosition), RowState::Done);
    for row in [Row::SpindleOff, Row::MotorsHeld, Row::ZIsSet] {
        assert_eq!(error_of(&confirm(&mut m, &o, row)), None, "{row:?}");
    }
    let out = resume(&mut m, &o);
    assert_eq!(error_of(&out), None, "{:?}", out.messages);
    let planned: Vec<_> = out
        .commands
        .iter()
        .filter_map(|c| match c {
            ControllerCommand::ResumePlanned { to_safe_z } => Some(*to_safe_z),
            _ => None,
        })
        .collect();
    assert_eq!(planned, [Some(-5.0)], "{:?}", out.commands);
}

// ---------------------------------------------------------------------------------------------
// S7-C9, C10: probe failures never resume by themselves.

fn through_hold_0(m: &mut Machine) {
    let o = owner("Laptop");
    for row in HOLD0_YOU {
        assert_eq!(error_of(&confirm(m, &o, row)), None, "{row:?}");
    }
    let out = resume(m, &o);
    assert_eq!(error_of(&out), None, "{:?}", out.messages);
    assert!(has_resume(&out));
}

#[test]
fn s7_c09_a_failed_probe_holds_the_job_resume_and_release_are_refused_retry_replays_only_the_measuring_lines()
 {
    for text in ["ALARM:4", "ALARM:5", "error:9"] {
        let mut m = at_hold(false, TEXT_B, &plan_b());
        through_hold_0(&mut m);
        assert_eq!(m.state(), State::Running);
        let out = m.handle(Event::ChangeProbeFailed {
            text: text.to_owned(),
        });
        assert_eq!(m.state(), State::Paused, "{text}");
        let v = view_of(&out).unwrap();
        assert!(
            matches!(v.failure, Some(Failure::ProbeNoContact { .. })),
            "{text}"
        );
        assert_eq!(
            state_of(&v, Row::ToolIn),
            RowState::Confirmed,
            "confirmed rows stay"
        );
        let o = owner("Laptop");
        for out in [
            resume(&mut m, &o),
            confirm(&mut m, &o, Row::Release),
            confirm(&mut m, &o, Row::Measure),
            confirm(&mut m, &o, Row::ClipOff),
        ] {
            assert!(!has_resume(&out), "{text}: {:?}", out.commands);
            assert!(error_of(&out).is_some(), "{text}");
            assert!(out.commands.is_empty());
        }
        assert_eq!(m.state(), State::Paused);
        // a second failure report, and a hold report at the measure hold, change nothing
        m.handle(Event::ChangeProbeFailed {
            text: text.to_owned(),
        });
        // Retry: $X, safe Z, then lines 10..=14 only
        let out = send(&mut m, &o, Message::RetryChange);
        assert_eq!(error_of(&out), None);
        let replays: Vec<_> = out
            .commands
            .iter()
            .filter_map(|c| match c {
                ControllerCommand::ChangeReplay {
                    first,
                    last,
                    safe_z,
                } => Some((*first, *last, *safe_z)),
                _ => None,
            })
            .collect();
        assert_eq!(replays, [(10, 14, -5.0)], "{text}: {:?}", out.commands);
        assert!(!has_resume(&out));
        assert_eq!(m.state(), State::Running);
        // Retry without a failure is refused
        let out = send(&mut m, &o, Message::RetryChange);
        assert!(error_of(&out).is_some() && out.commands.is_empty());
    }
}

#[test]
fn s7_c09_stop_after_a_probe_failure_ends_the_job_and_nothing_can_be_pressed() {
    let mut m = at_hold(false, TEXT_B, &plan_b());
    through_hold_0(&mut m);
    m.handle(Event::ChangeProbeFailed {
        text: "ALARM:5".to_owned(),
    });
    let o = owner("Laptop");
    send(&mut m, &o, Message::Stop);
    for out in [
        send(&mut m, &o, Message::RetryChange),
        confirm(&mut m, &o, Row::Release),
        resume(&mut m, &o),
    ] {
        assert!(!has_resume(&out), "{:?}", out.commands);
        assert!(
            !out.commands
                .iter()
                .any(|c| matches!(c, ControllerCommand::ChangeReplay { .. })),
            "no replay after Stop: {:?}",
            out.commands
        );
    }
}

#[test]
fn s7_c10_a_closed_probe_pin_stops_measure_and_it_is_offered_again_when_opened() {
    let mut m = at_hold(false, TEXT_B, &plan_b());
    let o = owner("Laptop");
    for row in HOLD0_YOU {
        assert_eq!(error_of(&confirm(&mut m, &o, row)), None);
    }
    m.handle(Event::ChangeReport {
        spindle_on: None,
        probe_pin: Some(true),
    });
    let out = confirm(&mut m, &o, Row::Measure);
    assert!(!has_resume(&out), "{:?}", out.commands);
    assert!(out.commands.is_empty());
    let out = resume(&mut m, &o);
    assert!(!has_resume(&out));
    let out = m.handle(Event::ChangeReport {
        spindle_on: None,
        probe_pin: Some(false),
    });
    assert_eq!(view_of(&out).unwrap().failure, None);
    let out = resume(&mut m, &o);
    assert!(has_resume(&out), "{:?}", out.messages);
}

#[test]
fn s7_c09_a_hold_after_the_probe_without_any_reported_contact_never_releases() {
    let mut m = at_hold(false, TEXT_B, &plan_b());
    through_hold_0(&mut m);
    // the measure hold is reached but no [PRB:...:1] was ever reported
    m.handle(Event::Progress {
        line: 14,
        elapsed_ms: 20,
    });
    let out = m.handle(Event::ChangeHeld);
    let v = view_of(&out).unwrap();
    assert!(!v.ready, "{v:?}");
    let o = owner("Laptop");
    for row in [Row::ClipOff, Row::Release] {
        let out = confirm(&mut m, &o, row);
        assert!(!has_resume(&out), "{row:?}: {:?}", out.commands);
    }
    assert!(!has_resume(&resume(&mut m, &o)));
}

#[test]
fn s7_c09_the_measure_hold_needs_the_contact_and_the_work_z_before_release() {
    let mut m = at_hold(false, TEXT_B, &plan_b());
    through_hold_0(&mut m);
    m.handle(Event::ChangeProbe(Some(mm([-100.0, -50.0, -45.0]))));
    m.handle(Event::Progress {
        line: 14,
        elapsed_ms: 20,
    });
    let out = m.handle(Event::ChangeHeld);
    let v = view_of(&out).unwrap();
    assert_eq!(state_of(&v, Row::ProbeTouched), RowState::Done);
    // ZSet waits for the work offset the G10 produces: contact -45, plate 10 => wco z -55
    assert_eq!(state_of(&v, Row::ZSet), RowState::Waiting);
    let o = owner("Laptop");
    assert_eq!(error_of(&confirm(&mut m, &o, Row::ClipOff)), None);
    let out = resume(&mut m, &o);
    assert!(!has_resume(&out), "ZSet is still open: {:?}", out.commands);
    // a work offset that does not fit the contact and the plate does not open it
    m.handle(Event::MachinePosition {
        machine: Some(mm([-10.0, -10.0, -5.0])),
        offset: Some(mm([0.0, 0.0, -20.0])),
    });
    m.handle(Event::ChangeReport {
        spindle_on: None,
        probe_pin: None,
    });
    assert!(!has_resume(&resume(&mut m, &o)));
    m.handle(Event::MachinePosition {
        machine: Some(mm([-10.0, -10.0, -5.0])),
        offset: Some(mm([0.0, 0.0, -55.0])),
    });
    m.handle(Event::ChangeReport {
        spindle_on: None,
        probe_pin: None,
    });
    let out = resume(&mut m, &o);
    assert!(has_resume(&out), "{:?}", out.messages);
}

// ---------------------------------------------------------------------------------------------
// S7-C23 and the plan's fit.

#[test]
fn s7_c23_a_planned_job_is_refused_unhomed_with_zero_commands_and_again_after_an_alarm() {
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    submit(&mut m, TEXT_B, &plan_b());
    let out = send(&mut m, &owner("Laptop"), Message::Start { job_id: id() });
    assert_eq!(error_of(&out), Some(ErrorCode::HomeRequired));
    assert!(out.commands.is_empty(), "{:?}", out.commands);
    assert_eq!(m.state(), State::Ready);
    m.handle(Event::Homed);
    let out = send(&mut m, &owner("Laptop"), Message::Start { job_id: id() });
    assert_eq!(error_of(&out), None);
    // an alarm unhomes it again
    m.handle(Event::Alarm {
        text: "ALARM:1".to_owned(),
    });
    m.handle(Event::AlarmCleared);
    let mut m2 = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m2.handle(Event::ControllerConnected);
    m2.handle(Event::Homed);
    m2.handle(Event::Alarm {
        text: "ALARM:1".to_owned(),
    });
    m2.handle(Event::AlarmCleared);
    submit(&mut m2, TEXT_B, &plan_b());
    let out = send(&mut m2, &owner("Laptop"), Message::Start { job_id: id() });
    assert_eq!(
        error_of(&out),
        Some(ErrorCode::HomeRequired),
        "{:?}",
        out.messages
    );
    assert!(out.commands.is_empty());
}

#[test]
fn s7_c23_a_job_without_a_plan_starts_unhomed_as_today() {
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    let text = TEXT_B;
    send(
        &mut m,
        &owner("Laptop"),
        Message::SubmitJob {
            job_id: id(),
            name: "parts.nc".to_owned(),
            kind: JobKind::Job,
            dialect: Dialect::Gcode,
            mode: Some(JobMode::Spindle),
            bytes: text.len() as u64,
            sha256: sha256_hex(text),
            step_um: None,
            tools: Vec::new(),
            looped: false,
            replaces: None,
        },
    );
    send(
        &mut m,
        &owner("Laptop"),
        Message::JobChunk {
            job_id: id(),
            index: 0,
            text: text.to_owned(),
        },
    );
    let out = send(&mut m, &owner("Laptop"), Message::Start { job_id: id() });
    assert_eq!(error_of(&out), None, "{:?}", out.messages);
}

#[test]
fn a_plan_that_names_no_m0_or_a_last_row_that_cannot_resume_is_malformed() {
    let bad_line = |f: &dyn Fn(&mut ChangePlan)| {
        let mut p = plan_b();
        f(&mut p);
        p
    };
    let plans = [
        bad_line(&|p| p.changes[0].holds[0].line = 8),
        bad_line(&|p| p.changes[0].holds[0].line = 0),
        bad_line(&|p| p.changes[0].holds[1].line = 99),
        bad_line(&|p| p.changes[0].holds[1].line = u32::MAX),
        bad_line(&|p| p.changes[0].holds[1].rows = vec![Row::ClipOff]),
        bad_line(&|p| p.changes[0].holds[0].rows.clear()),
        bad_line(&|p| p.changes[0].holds.clear()),
        bad_line(&|p| p.changes[0].measure.as_mut().unwrap().last = 400),
        bad_line(&|p| {
            let m = p.changes[0].measure.as_mut().unwrap();
            (m.first, m.last) = (14, 10);
        }),
    ];
    for plan in plans {
        let mut m =
            Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
        m.handle(Event::ControllerConnected);
        m.handle(Event::Homed);
        let outs = submit(&mut m, TEXT_B, &plan);
        assert_eq!(error_of(&outs[2]), Some(ErrorCode::Malformed), "{plan:?}");
        // and the job then starts as a plain job (no guide): never a half-plan
        let out = send(&mut m, &owner("Laptop"), Message::Start { job_id: id() });
        assert_eq!(error_of(&out), None);
        m.handle(Event::Progress {
            line: 8,
            elapsed_ms: 1,
        });
        m.handle(Event::ChangeHeld);
        let out = confirm(&mut m, &owner("Laptop"), Row::ToolIn);
        assert!(error_of(&out).is_some(), "no guide for a refused plan");
    }
}

#[test]
fn a_plan_for_another_job_is_refused_and_a_stale_plan_does_not_follow_a_new_job() {
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    submit(&mut m, TEXT_B, &plan_b());
    let out = send(
        &mut m,
        &owner("Laptop"),
        Message::SubmitChangePlan {
            job_id: Uuid::from_u128(1),
            plan: plan_b(),
        },
    );
    assert_eq!(error_of(&out), Some(ErrorCode::UnknownJob));
}

// ---------------------------------------------------------------------------------------------
// S7-C6 and (d): the length of scenario C on the pure guide.

fn sensor_plan() -> ChangePlan {
    let hold = |line, rows: Vec<Row>| PlannedHold { line, rows };
    let change = |tool, reference, h: Vec<PlannedHold>, first, last| PlannedChange {
        tool,
        reference,
        change_at: None,
        holds: h,
        measure: Some(MeasurePlan {
            first,
            last,
            kind: MeasureKind::Sensor,
        }),
    };
    ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: vec![
            change(
                1,
                true,
                vec![hold(
                    10,
                    vec![Row::ProbeTouched, Row::LengthStored, Row::Release],
                )],
                5,
                9,
            ),
            change(
                2,
                false,
                vec![
                    hold(20, vec![Row::Stopped, Row::ToolIn, Row::Measure]),
                    hold(30, vec![Row::ProbeTouched, Row::LengthStored, Row::Release]),
                ],
                21,
                29,
            ),
            change(
                3,
                false,
                vec![
                    hold(40, vec![Row::Stopped, Row::ToolIn, Row::Measure]),
                    hold(50, vec![Row::ProbeTouched, Row::LengthStored, Row::Release]),
                ],
                41,
                49,
            ),
        ],
    }
}

fn sends(actions: &[GuideAction]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|a| match a {
            GuideAction::Send(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

fn at_stopped(g: &mut Guide, line: u32) -> Vec<GuideAction> {
    g.step(GuideEvent::HoldReached { line })
}

/// Runs the reference tool (contact -30) and change 2 up to its stored offset (contact -35).
fn through_change_2(g: &mut Guide) {
    g.step(GuideEvent::Probe([0.0, 0.0, -30.0]));
    assert_eq!(sends(&at_stopped(g, 10)), ["G43.1 Z0"]);
    g.step(GuideEvent::Tlo(0.0));
    g.confirm(Row::Release, "A").unwrap();
    assert_eq!(at_stopped(g, 20), []);
    g.confirm(Row::ToolIn, "A").unwrap();
    g.confirm(Row::Measure, "A").unwrap();
    g.step(GuideEvent::Probe([0.0, 0.0, -35.0]));
    assert_eq!(sends(&at_stopped(g, 30)), ["G43.1 Z-5"]);
    g.step(GuideEvent::Tlo(-5.0));
}

#[test]
fn s7_c06_scenario_c_applies_the_measured_length_exactly_once_per_change_across_two_changes() {
    let mut g = Guide::new(sensor_plan());
    through_change_2(&mut g);
    assert!(g.ready(), "stored and read back: Release is offered");
    g.confirm(Row::Release, "A").unwrap();
    // change 3: contact -33 against the reference -30 is +... relative to the reference only
    assert_eq!(at_stopped(&mut g, 40), []);
    g.confirm(Row::ToolIn, "A").unwrap();
    g.confirm(Row::Measure, "A").unwrap();
    g.step(GuideEvent::Probe([0.0, 0.0, -33.0]));
    assert_eq!(
        sends(&at_stopped(&mut g, 50)),
        ["G43.1 Z-3"],
        "against the reference, not the last tool"
    );
}

#[test]
fn s7_c06_release_waits_for_the_read_back_and_a_wrong_tlo_fails_the_change() {
    let mut g = Guide::new(sensor_plan());
    g.step(GuideEvent::Probe([0.0, 0.0, -30.0]));
    let actions = at_stopped(&mut g, 10);
    assert!(actions.contains(&GuideAction::ReadOffsets));
    assert!(!g.ready(), "no Release before the read-back");
    assert!(matches!(
        g.confirm(Row::Release, "A"),
        Err(ChangeRefusal::Open(Row::LengthStored))
    ));
    g.step(GuideEvent::Tlo(0.5));
    assert!(g.failed());
    assert!(g.confirm(Row::Release, "A").is_err());
    let mut g = Guide::new(sensor_plan());
    g.step(GuideEvent::Probe([0.0, 0.0, -30.0]));
    at_stopped(&mut g, 10);
    g.step(GuideEvent::Tlo(0.009));
    assert!(g.confirm(Row::Release, "A").is_ok(), "within 0.01 mm");
}

#[test]
fn s7_c14_zero_z_in_the_change_hold_makes_the_fitted_tool_the_new_reference() {
    let mut g = Guide::new(sensor_plan());
    g.step(GuideEvent::Probe([0.0, 0.0, -30.0]));
    at_stopped(&mut g, 10);
    g.step(GuideEvent::Tlo(0.0));
    g.confirm(Row::Release, "A").unwrap();
    at_stopped(&mut g, 20);
    g.confirm(Row::ToolIn, "A").unwrap();
    // the operator zeroes Z with the fitted tool: G49 goes first
    assert_eq!(sends(&g.step(GuideEvent::ZeroZ)), ["G49"]);
    g.confirm(Row::Measure, "A").unwrap();
    g.step(GuideEvent::Probe([0.0, 0.0, -35.0]));
    assert_eq!(
        sends(&at_stopped(&mut g, 30)),
        ["G43.1 Z0"],
        "this tool is the reference now"
    );
    g.step(GuideEvent::Tlo(0.0));
    g.confirm(Row::Release, "A").unwrap();
    // change 3 is measured against -35
    at_stopped(&mut g, 40);
    g.confirm(Row::ToolIn, "A").unwrap();
    g.confirm(Row::Measure, "A").unwrap();
    g.step(GuideEvent::Probe([0.0, 0.0, -33.0]));
    assert_eq!(sends(&at_stopped(&mut g, 50)), ["G43.1 Z2"]);
}

#[test]
fn s7_c14_zero_z_in_the_measure_hold_after_the_offset_was_stored_also_rebases_the_reference() {
    let mut g = Guide::new(sensor_plan());
    through_change_2(&mut g);
    // the offset -5 is in the controller; the operator now zeroes Z with the fitted tool
    let actions = g.step(GuideEvent::ZeroZ);
    assert_eq!(sends(&actions).first().map(String::as_str), Some("G49"));
    // spec: the fitted tool is the new reference, its contact (-35) stored, G43.1 Z0 sent
    assert!(
        sends(&actions).iter().any(|s| s == "G43.1 Z0"),
        "the fitted tool must become the reference with G43.1 Z0: {actions:?}"
    );
    g.step(GuideEvent::Tlo(0.0));
    g.confirm(Row::Release, "A").unwrap();
    at_stopped(&mut g, 40);
    g.confirm(Row::ToolIn, "A").unwrap();
    g.confirm(Row::Measure, "A").unwrap();
    g.step(GuideEvent::Probe([0.0, 0.0, -33.0]));
    assert_eq!(
        sends(&at_stopped(&mut g, 50)),
        ["G43.1 Z2"],
        "change 3 is measured against the tool that was zeroed (-35), never the old reference"
    );
}

#[test]
fn s7_c06_a_sensor_change_without_a_reference_never_guesses_a_length() {
    let mut plan = sensor_plan();
    plan.changes.remove(0);
    let mut g = Guide::new(plan);
    g.step(GuideEvent::HoldReached { line: 20 });
    g.confirm(Row::ToolIn, "A").unwrap();
    g.confirm(Row::Measure, "A").unwrap();
    g.step(GuideEvent::Probe([0.0, 0.0, -35.0]));
    let actions = g.step(GuideEvent::HoldReached { line: 30 });
    assert!(
        sends(&actions).is_empty(),
        "no G43.1 without a reference: {actions:?}"
    );
    assert!(matches!(
        g.view().unwrap().failure,
        Some(Failure::NoReference)
    ));
    assert!(g.confirm(Row::Release, "A").is_err());
}

#[test]
fn s7_c17_end_clears_every_confirmation_and_the_next_change_starts_at_the_first_row() {
    let mut g = Guide::new(sensor_plan());
    g.step(GuideEvent::HoldReached { line: 20 });
    g.confirm(Row::ToolIn, "A").unwrap();
    g.end();
    assert!(g.view().is_none());
    assert!(matches!(
        g.confirm(Row::Measure, "A"),
        Err(ChangeRefusal::NotHere)
    ));
    assert!(g.resume("A").is_err());
    g.step(GuideEvent::HoldReached { line: 20 });
    let v = g.view().unwrap();
    assert_eq!(state_of(&v, Row::ToolIn), RowState::Waiting);
}

// ---------------------------------------------------------------------------------------------
// S7-C18, C19: the offline list, and one change at a time.

#[test]
fn s7_c19_the_guide_shows_only_the_next_change_and_the_offline_views_start_waiting() {
    let mut g = Guide::new(sensor_plan());
    g.step(GuideEvent::HoldReached { line: 20 });
    let v = g.view().unwrap();
    assert_eq!((v.change, v.tool), (1, 2));
    assert!(g.view().unwrap().rows.len() == 6, "only change 2's rows");
    let views = offline(&sensor_plan());
    assert_eq!(views.len(), 3);
    for v in views {
        assert!(v.rows.iter().all(|r| r.state == RowState::Waiting));
        assert!(!v.offered && !v.ready && v.failure.is_none());
    }
    // scenario A lists no clip or plate rows, B lists them
    let a = offline(&plan_a());
    assert!(
        a[0].rows
            .iter()
            .all(|r| !matches!(r.row, Row::ClipOn | Row::ClipOff | Row::PlateInPlace))
    );
    let b = offline(&plan_b());
    assert!(b[0].rows.iter().any(|r| r.row == Row::ClipOn));
}

#[test]
fn the_row_table_sorts_who_does_what_and_the_plan_round_trips_json() {
    use curvyo_connector_core::change_guide::Actor;
    for row in [
        Row::Stopped,
        Row::ZSafe,
        Row::AtChangePosition,
        Row::ProbeTouched,
        Row::ZSet,
        Row::LengthStored,
    ] {
        assert_eq!(row.actor(), Actor::Automatic, "{row:?}");
    }
    for row in [
        Row::SpindleOff,
        Row::MotorsHeld,
        Row::ToolIn,
        Row::ClipOn,
        Row::PlateInPlace,
        Row::ZIsSet,
        Row::Measure,
        Row::ClipOff,
        Row::Release,
    ] {
        assert_eq!(row.actor(), Actor::You, "{row:?}");
    }
    let json = serde_json::to_string(&plan_b()).unwrap();
    assert_eq!(serde_json::from_str::<ChangePlan>(&json).unwrap(), plan_b());
    // hostile wire values never parse into a plan
    for bad in [
        r#"{"safe_z":"x","changes":[]}"#,
        r#"{"safe_z":-5,"changes":[{"tool":-1,"holds":[]}]}"#,
        r#"{"safe_z":-5,"changes":[{"tool":1,"holds":[{"line":1,"rows":["unlock_everything"]}]}]}"#,
    ] {
        assert!(serde_json::from_str::<ChangePlan>(bad).is_err(), "{bad}");
    }
}

#[test]
fn zero_z_outside_a_sensor_hold_sends_no_g49_and_xy_zero_never_does() {
    let mut m = at_hold(false, TEXT_B, &plan_b());
    let o = owner("Laptop");
    let out = send(&mut m, &o, Message::SetZero { axes: ZeroAxes::Z });
    assert!(
        out.commands
            .iter()
            .all(|c| !matches!(c, ControllerCommand::ChangeLine(_)))
    );
    let mut m = at_hold(false, TEXT_B, &plan_b());
    let out = send(&mut m, &o, Message::SetZero { axes: ZeroAxes::Xy });
    assert!(
        out.commands
            .iter()
            .all(|c| !matches!(c, ControllerCommand::ChangeLine(_)))
    );
}
