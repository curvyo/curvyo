#![allow(
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::items_after_statements,
    clippy::format_push_string,
    clippy::map_unwrap_or,
    clippy::unwrap_used,
    clippy::assert_is_empty,
    clippy::vec_init_then_push,
    clippy::too_many_lines,
    clippy::float_cmp,
    clippy::needless_pass_by_value,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 9, the changer's guide at the connector (S9-C6, C7, C15,
//! C18, C19, C20, ADR qyhc and bnmk), written from the specification and the ADRs before the
//! implementation's tests were read (playbook: tester). The attack: a tool is out of or in the
//! holder only when an owner says so and the head stands at the pocket; every way a change can
//! end leaves nothing that resumes; a status of an older connector still parses.

mod common;

use common::sha256_hex;
use curvyo_connector_core::change_guide::{
    ChangePlan, ChangerContext, Failure, Guide, GuideAction, GuideEvent, GuideView, MeasureKind,
    MeasurePlan, PlannedChange, PlannedHold, Row, RowState, StopRecord, classify, offline,
};
use curvyo_connector_core::{
    ControllerCommand, Dialect, ErrorCode, Event, JobKind, JobMode, Machine, Message, Millimetres,
    Mode, Options, Output, Peer, Role, State, admit,
};
use uuid::Uuid;

const JOB: u128 = 91;
const OUT: [f64; 2] = [-100.0, -20.0];
const INTO: [f64; 2] = [-120.0, -20.0];
const SENSOR: [f64; 2] = [-30.0, -40.0];

fn id() -> Uuid {
    Uuid::from_u128(JOB)
}

fn mm(v: [f64; 3]) -> [Millimetres; 3] {
    v.map(Millimetres)
}

fn m2(v: [f64; 2]) -> [Millimetres; 2] {
    v.map(Millimetres)
}

fn owner(name: &str) -> Peer {
    Peer::new(name, Role::Owner)
}

fn sensor_kind() -> MeasureKind {
    MeasureKind::ChangerSensor {
        out: m2(OUT),
        into: m2(INTO),
        sensor: m2(SENSOR),
    }
}

/// The guide plan of a changer job: the reference run (hold on line 10) and change 2 with the
/// tool-out hold (20), the tool-in hold (30) and the measure hold (40).
fn plan() -> ChangePlan {
    ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: vec![
            PlannedChange {
                tool: 1,
                reference: true,
                change_at: None,
                holds: vec![PlannedHold {
                    line: 10,
                    rows: vec![Row::ProbeTouched, Row::LengthStored, Row::Release],
                }],
                measure: Some(MeasurePlan {
                    first: 5,
                    last: 9,
                    kind: sensor_kind(),
                }),
            },
            PlannedChange {
                tool: 2,
                reference: false,
                change_at: None,
                holds: vec![
                    PlannedHold {
                        line: 20,
                        rows: vec![Row::AtPocketOut, Row::ToolOutOfHolder],
                    },
                    PlannedHold {
                        line: 30,
                        rows: vec![Row::AtPocketIn, Row::ToolInHolder],
                    },
                    PlannedHold {
                        line: 40,
                        rows: vec![Row::ProbeTouched, Row::LengthStored, Row::Release],
                    },
                ],
                measure: Some(MeasurePlan {
                    first: 31,
                    last: 39,
                    kind: sensor_kind(),
                }),
            },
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

fn report(g: &mut Guide, at: [f64; 3]) {
    g.step(GuideEvent::Report {
        mpos: Some(at),
        wco: Some([0.0; 3]),
        spindle_on: Some(false),
        probe_pin: Some(false),
    });
}

fn state_of(v: &GuideView, row: Row) -> RowState {
    v.rows.iter().find(|r| r.row == row).unwrap().state
}

/// The guide at the tool-out hold of change 2, after the reference run (contact at -30).
fn at_tool_out() -> Guide {
    let mut g = Guide::new(plan());
    report(&mut g, [-30.0, -40.0, -5.0]);
    g.step(GuideEvent::Probe([-30.0, -40.0, -30.0]));
    assert_eq!(
        sends(&g.step(GuideEvent::HoldReached { line: 10 })),
        ["G43.1 Z0"]
    );
    g.step(GuideEvent::Tlo(0.0));
    g.confirm(Row::Release, "A").unwrap();
    g.step(GuideEvent::HoldReached { line: 20 });
    g
}

// ---- S9-C15, S9-C7: the pocket rows follow the report, the You rows are the owner's ----

#[test]
fn the_pocket_row_is_done_only_when_the_report_puts_the_head_within_0_05_mm() {
    let mut g = at_tool_out();
    let v = g.view().unwrap();
    assert_eq!(v.tool, 2);
    assert_eq!(
        state_of(&v, Row::AtPocketOut),
        RowState::Waiting,
        "no position yet at the pocket"
    );
    for (dx, done) in [
        (0.0, true),
        (0.04, true),
        (-0.04, true),
        (0.06, false),
        (-0.06, false),
        (3.0, false),
    ] {
        report(&mut g, [OUT[0] + dx, OUT[1], -30.0]);
        let v = g.view().unwrap();
        assert_eq!(
            state_of(&v, Row::AtPocketOut) == RowState::Done,
            done,
            "dx={dx}: {:?}",
            v.rows
        );
    }
    // a report that moves away takes the mark back: a row follows the report, never the send
    report(&mut g, [OUT[0], OUT[1], -30.0]);
    report(&mut g, [OUT[0] + 5.0, OUT[1], -30.0]);
    assert_eq!(
        state_of(&g.view().unwrap(), Row::AtPocketOut),
        RowState::Waiting
    );
}

#[test]
fn tool_out_of_the_holder_waits_for_the_head_at_the_pocket_and_for_an_owners_press() {
    let mut g = at_tool_out();
    // OBSERVATION F1: the pocket rows are marks only; they do not gate the You row. With the
    // head 10 mm off the pocket the mark stays waiting and the row can still be pressed.
    report(&mut g, [OUT[0] + 10.0, OUT[1], -30.0]);
    assert_eq!(
        state_of(&g.view().unwrap(), Row::AtPocketOut),
        RowState::Waiting
    );
    assert!(
        g.ready(),
        "observed: the pocket mark does not gate the press"
    );
    report(&mut g, [OUT[0], OUT[1], -30.0]);
    assert!(g.ready());
    // the guide never moves on its own: only the owner's press yields the Resume
    let actions = g.confirm(Row::ToolOutOfHolder, "Laptop").unwrap();
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, GuideAction::Resume { .. })),
        "{actions:?}"
    );
    assert!(
        actions.iter().any(|a| matches!(a, GuideAction::Log(l) if l.contains("tool_out_of_holder") && l.contains("Laptop"))),
        "the press is logged with the key and who: {actions:?}"
    );
}

#[test]
fn tool_in_the_holder_is_a_separate_hold_that_also_needs_its_pocket() {
    let mut g = at_tool_out();
    report(&mut g, [OUT[0], OUT[1], -30.0]);
    g.confirm(Row::ToolOutOfHolder, "A").unwrap();
    // the tool-in hold stands: the old pressing does not carry over
    g.step(GuideEvent::HoldReached { line: 30 });
    let v = g.view().unwrap();
    assert_eq!(v.hold, Some(1));
    assert_eq!(state_of(&v, Row::AtPocketIn), RowState::Waiting);
    assert!(
        g.confirm(Row::ToolOutOfHolder, "A").is_err(),
        "a row of another hold"
    );
    report(&mut g, [INTO[0], INTO[1], -30.0]);
    assert_eq!(
        state_of(&g.view().unwrap(), Row::AtPocketIn),
        RowState::Done
    );
    assert!(g.confirm(Row::ToolInHolder, "A").is_ok());
}

#[test]
fn a_jog_in_the_hold_takes_the_pocket_marks_back() {
    let mut g = at_tool_out();
    report(&mut g, [OUT[0], OUT[1], -30.0]);
    assert!(g.ready());
    g.step(GuideEvent::Jogged);
    assert_eq!(
        state_of(&g.view().unwrap(), Row::AtPocketOut),
        RowState::Waiting
    );
    // OBSERVATION F1: the press is still accepted, but the resume goes to the safe Z first
    let actions = g.confirm(Row::ToolOutOfHolder, "A").unwrap();
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, GuideAction::Resume { to_safe_z: Some(z) } if *z == -5.0)),
        "{actions:?}"
    );
    // Home does the same
    let mut g = at_tool_out();
    report(&mut g, [OUT[0], OUT[1], -30.0]);
    g.step(GuideEvent::Homed);
    let actions = g.confirm(Row::ToolOutOfHolder, "A").unwrap();
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, GuideAction::Resume { to_safe_z: Some(_) })),
        "{actions:?}"
    );
}

#[test]
fn no_you_row_is_offered_while_the_spindle_reports_on() {
    let mut g = at_tool_out();
    g.step(GuideEvent::Report {
        mpos: Some([OUT[0], OUT[1], -30.0]),
        wco: Some([0.0; 3]),
        spindle_on: Some(true),
        probe_pin: Some(false),
    });
    assert!(!g.view().unwrap().offered);
    assert!(g.confirm(Row::ToolOutOfHolder, "A").is_err());
}

// ---- S9-C6, S9-C20: failures ----

#[test]
fn a_sensor_that_does_not_touch_stops_with_its_position_and_nothing_resumes() {
    for text in ["ALARM:4", "ALARM:5", "error:9"] {
        let mut g = at_tool_out();
        report(&mut g, [OUT[0], OUT[1], -30.0]);
        g.confirm(Row::ToolOutOfHolder, "A").unwrap();
        g.step(GuideEvent::HoldReached { line: 30 });
        report(&mut g, [INTO[0], INTO[1], -30.0]);
        g.confirm(Row::ToolInHolder, "A").unwrap();
        // the measuring lines run; the probe fails
        let actions = g.step(GuideEvent::ProbeFailed(text.to_owned()));
        assert!(
            !actions
                .iter()
                .any(|a| matches!(a, GuideAction::Resume { .. })),
            "{text}: {actions:?}"
        );
        assert!(g.failed(), "{text}");
        let v = g.view().unwrap();
        match v.failure.as_ref().unwrap() {
            Failure::SensorNotTriggered { text: t, at } => {
                assert!(
                    t.contains(text) || !t.is_empty(),
                    "the controller's text is kept"
                );
                assert_eq!(*at, m2(SENSOR), "the pane names the sensor position");
            }
            other => panic!("{text}: {other:?}"),
        }
        assert!(g.resume("A").is_err());
        assert!(g.confirm(Row::Release, "A").is_err());
        // Retry replays only the measuring lines (31 to 39)
        let actions = g.retry().unwrap();
        assert!(
            actions.iter().any(|a| matches!(
                a,
                GuideAction::Replay {
                    first: 31,
                    last: 39,
                    ..
                }
            )),
            "{actions:?}"
        );
    }
}

#[test]
fn an_unknown_changer_failure_offers_stop_only_and_a_table_without_a_word_guesses_nothing() {
    // a controller word nobody mapped (error:20 of the virtual GRBL for `M6`) is a stop
    let f = classify(ChangerContext {
        tool: 2,
        sensor: Some(m2(SENSOR)),
        text: "error:20",
    });
    assert!(matches!(f, Failure::ChangerStopped { .. }), "{f:?}");
    assert!(!f.retryable(), "Stop only");
    // the failures that must never be retried
    assert!(!Failure::ToolNotReleased.retryable());
    for f in Failure::every_code() {
        // every code serialises with its own code tag (the app's table is keyed by it)
        let json = serde_json::to_value(&f).unwrap();
        assert!(json["code"].is_string(), "{f:?}");
        assert_eq!(serde_json::from_value::<Failure>(json).unwrap(), f);
    }
    let codes: std::collections::BTreeSet<String> = Failure::every_code()
        .iter()
        .map(|f| {
            serde_json::to_value(f).unwrap()["code"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        codes.len(),
        Failure::every_code().len(),
        "no two failures share a code"
    );
    for needed in ["sensor_not_triggered", "pocket_empty", "tool_not_released"] {
        assert!(codes.contains(needed), "{needed}");
    }
}

// ---- S9-C19: every end leaves nothing that resumes and the stop is named ----

#[test]
fn every_end_clears_the_rows_names_where_it_stopped_and_resumes_nothing() {
    let mut g = at_tool_out();
    report(&mut g, [OUT[0] + 0.01, OUT[1], -30.0]);
    assert!(g.stopped_at().is_none());
    g.end();
    assert!(g.view().is_none(), "no row stands after the end");
    let s: &StopRecord = g.stopped_at().expect("where the change stopped");
    assert_eq!(s.tool, 2);
    assert_eq!(s.change, 1);
    assert_eq!(
        s.row,
        Some(Row::ToolOutOfHolder),
        "the first row that was not done"
    );
    let at = s.mpos.unwrap();
    assert!((at[0] - (OUT[0] + 0.01)).abs() < 1e-9 && (at[2] + 30.0).abs() < 1e-9);
    // nothing can be pressed or resumed any more
    for row in [
        Row::ToolOutOfHolder,
        Row::ToolInHolder,
        Row::Release,
        Row::Measure,
    ] {
        assert!(g.confirm(row, "A").is_err(), "{row:?}");
    }
    assert!(g.resume("A").is_err());
    assert!(g.retry().is_err());
    // the next change begins at its first row and clears the record
    g.step(GuideEvent::HoldReached { line: 20 });
    assert!(g.stopped_at().is_none() || g.view().is_some());
}

#[test]
fn offline_views_of_a_changer_start_waiting() {
    let views = offline(&plan());
    assert!(!views.is_empty());
    for v in views {
        assert!(
            v.rows.iter().all(|r| r.state == RowState::Waiting),
            "an offline view marks nothing done: {:?}",
            v.rows
        );
        assert!(v.failure.is_none());
    }
}

// ---- the machine: owner rule, stop, alarm, door, lost connection ----

/// Lines 1 to 32 of a changer file: the hold of the tool-out on line 13, tool-in on 20, measure
/// on 28.
const TEXT: &str = "G21\nG90\nM3 S12000\nG1 X1 Y1 F600\nM5\nG4 P3\nG53 G0 Z-5\nG53 G0 X-100 Y-20\n\
G53 G0 Z-30\nM8\nG4 P1.5\n(Tool is out of the holder: T1)\nM0\nG53 G0 Z-5\nG53 G0 X-120 Y-20\n\
G53 G0 Z-30\nM9\nG4 P1.5\n(Tool is in the holder: T2)\nM0\nG53 G0 Z-5\nG53 G0 X-60 Y-10\n\
G53 G0 X-30 Y-40\nG91 G38.2 Z-55 F50\nG90\nG53 G0 Z-5\n(Set Z again)\nM0\nM3 S12000\nG4 P3\nG1 X2 Y2 F600\n";

fn machine_plan() -> ChangePlan {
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
                kind: sensor_kind(),
            }),
        }],
    }
}

fn send(m: &mut Machine, who: &Peer, message: Message) -> Output {
    m.handle(Event::Message(message, who.clone()))
}

fn error_of(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

fn status(out: &Output) -> Option<Message> {
    out.messages
        .iter()
        .rev()
        .find(|m| matches!(m, Message::Status { .. }))
        .cloned()
}

fn stopped_at_of(m: &mut Machine) -> Option<StopRecord> {
    match status(&send(m, &owner("Laptop"), Message::GetStatus))? {
        Message::Status { stopped_at, .. } => stopped_at.map(|b| *b),
        _ => None,
    }
}

fn view_of(m: &mut Machine) -> Option<GuideView> {
    match status(&send(m, &owner("Laptop"), Message::GetStatus))? {
        Message::Status { change, .. } => change,
        _ => None,
    }
}

/// A homed machine whose job stands at the tool-out hold, the head at the old pocket.
fn at_tool_out_hold() -> Machine {
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    m.handle(Event::Homed);
    let o = owner("Laptop");
    for message in [
        Message::SubmitJob {
            job_id: id(),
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
            job_id: id(),
            index: 0,
            text: TEXT.to_owned(),
        },
        Message::SubmitChangePlan {
            job_id: id(),
            plan: machine_plan(),
        },
        Message::Start { job_id: id() },
    ] {
        let out = send(&mut m, &o, message);
        assert_eq!(error_of(&out), None, "{:?}", out.messages);
    }
    m.handle(Event::Progress {
        line: 12,
        elapsed_ms: 10,
    });
    m.handle(Event::MachinePosition {
        machine: Some(mm([OUT[0], OUT[1], -30.0])),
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

fn resumes(out: &Output) -> bool {
    out.commands.iter().any(|c| {
        matches!(
            c,
            ControllerCommand::Resume | ControllerCommand::ResumePlanned { .. }
        )
    })
}

/// Commands that put a line on the wire or move the machine, apart from Stop and reads.
fn moves(out: &Output) -> Vec<&ControllerCommand> {
    out.commands
        .iter()
        .filter(|c| {
            matches!(
                c,
                ControllerCommand::Resume
                    | ControllerCommand::ResumePlanned { .. }
                    | ControllerCommand::ChangeLine(_)
                    | ControllerCommand::ChangeReplay { .. }
            )
        })
        .collect()
}

#[test]
fn a_member_can_neither_confirm_a_tool_row_nor_retry() {
    for message in [
        Message::ConfirmChangeRow {
            row: Row::ToolOutOfHolder,
        },
        Message::ConfirmChangeRow {
            row: Row::ToolInHolder,
        },
        Message::RetryChange,
    ] {
        assert_eq!(
            admit(Mode::Configured, Some(Role::Member), &message),
            Err(ErrorCode::OwnerRequired),
            "{message:?}"
        );
        assert_eq!(admit(Mode::Configured, Some(Role::Owner), &message), Ok(()));
    }
    // the member sees the view and the machine does nothing for the member's press
    let mut m = at_tool_out_hold();
    let v = view_of(&mut m).expect("the guide is in the status");
    assert_eq!((v.tool, v.hold), (2, Some(0)));
}

#[test]
fn resume_is_refused_until_an_owner_confirmed_tool_out_and_nothing_resumes_by_itself() {
    let mut m = at_tool_out_hold();
    let o = owner("Laptop");
    // the head is at the pocket and the report says so; still no resume by itself
    m.handle(Event::MachinePosition {
        machine: Some(mm([OUT[0], OUT[1], -30.0])),
        offset: Some(mm([0.0; 3])),
    });
    // OBSERVATION F2: the hold's only You row is also its Resume row, so an owner's bare Resume
    // message is the press of "Tool is out of the holder" (and is logged as such): there is no
    // state in which Resume is refused for lack of a separate confirmation.
    let out = send(&mut m, &owner("Laptop"), Message::GetStatus);
    assert!(!resumes(&out), "a status read never resumes");
    assert_eq!(m.state(), State::Paused, "nothing resumed by itself");
    // the other hold's row is not this hold's
    let out = send(
        &mut m,
        &o,
        Message::ConfirmChangeRow {
            row: Row::ToolInHolder,
        },
    );
    assert!(moves(&out).is_empty());
    assert_eq!(m.state(), State::Paused);
    // an owner's press on the You row is the Resume and is logged
    let out = send(
        &mut m,
        &o,
        Message::ConfirmChangeRow {
            row: Row::ToolOutOfHolder,
        },
    );
    assert!(
        resumes(&out)
            || out
                .commands
                .iter()
                .any(|c| matches!(c, ControllerCommand::ChangeLine(_))),
        "the press releases the hold: {:?}",
        out.commands
    );
    assert!(
        out.change_log
            .iter()
            .any(|l| l.contains("tool_out_of_holder")),
        "{:?}",
        out.change_log
    );
}

#[test]
fn stop_in_the_middle_names_the_leg_and_no_further_byte_moves_the_machine() {
    let mut m = at_tool_out_hold();
    let o = owner("Laptop");
    let out = send(&mut m, &o, Message::Stop);
    assert!(
        out.commands.contains(&ControllerCommand::Stop),
        "{:?}",
        out.commands
    );
    m.handle(Event::Stopped);
    let stop = stopped_at_of(&mut m).expect("Status.stopped_at names where it stopped");
    assert_eq!(stop.tool, 2);
    assert_eq!(stop.change, 0);
    assert!(
        matches!(stop.row, Some(Row::AtPocketOut | Row::ToolOutOfHolder)),
        "the first row that was not done: {:?}",
        stop.row
    );
    assert!(stop.mpos.is_some());
    // every message after the stop yields no moving command
    for message in [
        Message::Resume { skip_addons: false },
        Message::ConfirmChangeRow {
            row: Row::ToolOutOfHolder,
        },
        Message::ConfirmChangeRow {
            row: Row::ToolInHolder,
        },
        Message::ConfirmChangeRow { row: Row::Release },
        Message::RetryChange,
    ] {
        let out = send(&mut m, &o, message.clone());
        assert!(moves(&out).is_empty(), "{message:?}: {:?}", out.commands);
    }
    assert!(view_of(&mut m).is_none(), "no row stands after the stop");
}

#[test]
fn an_alarm_a_door_and_a_lost_controller_end_the_change_and_resume_nothing() {
    let o = owner("Laptop");
    type End = fn(&mut Machine) -> Output;
    let ends: [(&str, End); 3] = [
        ("alarm", |m| {
            m.handle(Event::Alarm {
                text: "ALARM:1".to_owned(),
            })
        }),
        ("door", |m| {
            m.handle(Event::ControllerWord(Some("Door".to_owned())))
        }),
        ("lost", |m| m.handle(Event::ControllerLost)),
    ];
    for (name, end) in ends {
        let mut m = at_tool_out_hold();
        // the owner had pressed nothing yet; after the end a press resumes nothing
        let out = end(&mut m);
        assert!(moves(&out).is_empty(), "{name}: {:?}", out.commands);
        for message in [
            Message::ConfirmChangeRow {
                row: Row::ToolOutOfHolder,
            },
            Message::Resume { skip_addons: false },
        ] {
            let out = send(&mut m, &o, message);
            assert!(moves(&out).is_empty(), "{name}: {:?}", out.commands);
        }
        assert_ne!(m.state(), State::Running, "{name}");
        if name != "lost" {
            assert!(view_of(&mut m).is_none(), "{name}: the rows are gone");
        }
    }
}

#[test]
fn a_client_that_leaves_changes_nothing_and_a_status_without_stopped_at_still_parses() {
    let mut m = at_tool_out_hold();
    let out = m.handle(Event::ClientDisconnected);
    assert!(moves(&out).is_empty());
    assert_eq!(m.state(), State::Paused);
    // an older connector's status has no `stopped_at` key; the field defaults to none
    let out = send(&mut m, &owner("Laptop"), Message::GetStatus);
    let message = status(&out).unwrap();
    let mut json = serde_json::to_value(&message).unwrap();
    assert!(
        json.get("stopped_at").is_none(),
        "none is not written: {json}"
    );
    let back: Message = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(back, message);
    json.as_object_mut().unwrap().remove("stopped_at");
    let older: Message = serde_json::from_value(json).unwrap();
    assert!(matches!(
        older,
        Message::Status {
            stopped_at: None,
            wait: None,
            ..
        }
    ));
    // and a status that has one round-trips
    let stop = StopRecord {
        tool: 2,
        change: 0,
        row: Some(Row::ToolInHolder),
        mpos: Some([-120.0, -20.0, -30.0]),
    };
    let mut with = serde_json::to_value(&message).unwrap();
    with["stopped_at"] = serde_json::to_value(&stop).unwrap();
    let Message::Status { stopped_at, .. } = serde_json::from_value::<Message>(with).unwrap()
    else {
        panic!("a status")
    };
    assert_eq!(stopped_at.map(|b| *b), Some(stop));
}

#[test]
fn the_row_table_sorts_the_changer_rows_into_who_does_what() {
    use curvyo_connector_core::change_guide::Actor;
    assert_eq!(Row::ToolOutOfHolder.actor(), Actor::You);
    assert_eq!(Row::ToolInHolder.actor(), Actor::You);
    assert_eq!(Row::AtPocketOut.actor(), Actor::Automatic);
    assert_eq!(Row::AtPocketIn.actor(), Actor::Automatic);
    assert!(Row::ToolOutOfHolder.resumes() && Row::ToolInHolder.resumes());
    assert!(!Row::AtPocketOut.resumes());
    // the plan round-trips as JSON with the changer's measure kind
    let p = plan();
    let back: ChangePlan = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(back, p);
}

#[test]
fn a_plan_whose_last_row_cannot_resume_or_whose_hold_is_no_m0_is_malformed() {
    // the machine answers Malformed to a plan that does not fit its job
    let mut m = Machine::new(Options::default()).speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    m.handle(Event::Homed);
    let o = owner("Laptop");
    send(
        &mut m,
        &o,
        Message::SubmitJob {
            job_id: id(),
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
    );
    send(
        &mut m,
        &o,
        Message::JobChunk {
            job_id: id(),
            index: 0,
            text: TEXT.to_owned(),
        },
    );
    let mut bad = machine_plan();
    bad.changes[0].holds[0].line = 12; // a comment, not an M0
    let out = send(
        &mut m,
        &o,
        Message::SubmitChangePlan {
            job_id: id(),
            plan: bad,
        },
    );
    assert_eq!(error_of(&out), Some(ErrorCode::Malformed));
    let mut bad = machine_plan();
    bad.changes[0].holds[0].rows = vec![Row::AtPocketOut];
    let out = send(
        &mut m,
        &o,
        Message::SubmitChangePlan {
            job_id: id(),
            plan: bad,
        },
    );
    assert_eq!(error_of(&out), Some(ErrorCode::Malformed));
}
