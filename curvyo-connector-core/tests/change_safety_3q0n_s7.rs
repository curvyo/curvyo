//! `specs/3q0n` slice 7 (S7-C14, S7-C16, S7-C17, S7-C20, ADR bnmk), the safety rework of the job
//! machine's guide: a door, check mode or sleep ends a change like an alarm, also during a jog
//! of its hold; a reset from outside never resumes; a Stop that waits for the controller takes
//! no row and no retry; under the owner rule a member's Resume releases a hold only through the
//! guide; and Zero Z in a sensor's measure hold makes the fitted tool the reference. A recording
//! controller is the list of `commands`.
#![allow(clippy::unwrap_used, clippy::assert_is_empty)]

mod common;

use common::{chunk, job_id, sha256_hex};
use curvyo_connector_core::change_guide::{
    ChangePlan, GuideView, MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row,
};
use curvyo_connector_core::{
    ControllerCommand, Dialect, ErrorCode, Event, Feed, JobKind, JobMode, JogAxis, JogDirection,
    Machine, Message, Millimetres, Options, Output, Peer, Role, StartRule, State, ZeroAxes,
};

/// Scenario A: the hold is the `M0` on line 7.
const JOB_A: &str =
    "G21\nG0 Z5\nM5\nG4 P3\nG53 G0 Z-5\n(Tool change: T2 Drill 3 mm)\nM0\nM3 S12000\nG0 X1\n";

const YOU_A: [Row; 4] = [Row::SpindleOff, Row::MotorsHeld, Row::ToolIn, Row::ZIsSet];

fn plan_a() -> ChangePlan {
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

/// Scenario C: the reference run probes on lines 2 to 3 and holds on line 4; tool 2 holds on
/// line 6, measures on lines 7 to 8 and holds again on line 9.
const JOB_C: &str = "G21\nG38.2 Z-60 F50\nG90\nM0\nG0 Z5\nM0\nG38.2 Z-60 F50\nG90\nM0\nG0 X1\n";

fn plan_c() -> ChangePlan {
    let sensor = |first, last| {
        Some(MeasurePlan {
            first,
            last,
            kind: MeasureKind::Sensor,
        })
    };
    let rest = vec![Row::ProbeTouched, Row::LengthStored, Row::Release];
    ChangePlan {
        safe_z: Millimetres(-5.0),
        changes: vec![
            PlannedChange {
                tool: 1,
                reference: true,
                change_at: None,
                holds: vec![PlannedHold {
                    line: 4,
                    rows: rest.clone(),
                }],
                measure: sensor(2, 3),
            },
            PlannedChange {
                tool: 2,
                reference: false,
                change_at: None,
                holds: vec![
                    PlannedHold {
                        line: 6,
                        rows: vec![Row::Stopped, Row::ToolIn, Row::Measure],
                    },
                    PlannedHold {
                        line: 9,
                        rows: rest,
                    },
                ],
                measure: sensor(7, 8),
            },
        ],
    }
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn member() -> Peer {
    Peer::new("Phone", Role::Member)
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

fn view(m: &Machine) -> Option<GuideView> {
    match m.status() {
        Message::Status { change, .. } => change,
        _ => unreachable!(),
    }
}

fn resumes(out: &Output) -> bool {
    out.commands.iter().any(|c| {
        matches!(
            c,
            ControllerCommand::Resume | ControllerCommand::ResumePlanned { .. }
        )
    })
}

/// A homed machine under `rule` (confirming when `confirm`) with `text` and `plan` started.
fn started(rule: StartRule, confirm: bool, text: &str, plan: ChangePlan) -> Machine {
    let options = Options { start_rule: rule };
    let m = if confirm {
        Machine::confirming(options)
    } else {
        Machine::new(options)
    };
    let mut m = m.speaking(Dialect::Gcode, Some(JobMode::Spindle));
    m.handle(Event::ControllerConnected);
    m.handle(Event::Homed);
    let submit = Message::SubmitJob {
        job_id: job_id(),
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
    };
    send(&mut m, &owner(), submit);
    send(&mut m, &owner(), chunk(0, text));
    let out = send(
        &mut m,
        &owner(),
        Message::SubmitChangePlan {
            job_id: job_id(),
            plan,
        },
    );
    assert_eq!(error_of(&out), None);
    let out = send(&mut m, &owner(), Message::Start { job_id: job_id() });
    assert_eq!(error_of(&out), None);
    assert_eq!(m.state(), State::Running);
    m
}

/// Holds the job at the `M0` after `answered` lines.
fn hold_at(m: &mut Machine, answered: u32) -> Output {
    m.handle(Event::Progress {
        line: answered,
        elapsed_ms: 10,
    });
    m.handle(Event::ChangeHeld)
}

/// Scenario A held at its `M0` with every You row but Release confirmed by an owner.
fn a_ready(confirm: bool) -> Machine {
    let mut m = started(StartRule::Immediate, confirm, JOB_A, plan_a());
    hold_at(&mut m, 6);
    for row in YOU_A {
        let out = send(&mut m, &owner(), Message::ConfirmChangeRow { row });
        assert_eq!(error_of(&out), None, "{row:?}");
    }
    assert!(view(&m).unwrap().ready);
    m
}

/// After the change ended: neither Release, a row nor Resume passes anything.
fn nothing_resumes(m: &mut Machine) {
    for message in [
        Message::ConfirmChangeRow { row: Row::Release },
        Message::ConfirmChangeRow { row: Row::ToolIn },
        Message::Resume { skip_addons: false },
        Message::RetryChange,
    ] {
        let out = send(m, &owner(), message.clone());
        assert!(!resumes(&out), "{message:?}: {:?}", out.commands);
        assert!(
            out.commands.iter().all(|c| !matches!(
                c,
                ControllerCommand::ChangeLine(_)
                    | ControllerCommand::ChangeOffsets
                    | ControllerCommand::ChangeReplay { .. }
            )),
            "{message:?}: {:?}",
            out.commands
        );
        assert!(out.change_log.is_empty(), "{message:?}: nothing logged");
    }
    assert_ne!(m.state(), State::Running);
}

#[test]
fn s7_c17_a_door_check_or_sleep_in_the_hold_ends_the_change_and_stops_the_job() {
    for word in ["Door", "Check", "Sleep"] {
        for confirm in [false, true] {
            let mut m = a_ready(confirm);
            let out = m.handle(Event::ControllerWord(Some(word.to_owned())));
            assert!(!resumes(&out), "{word}");
            assert!(
                out.commands.contains(&ControllerCommand::Stop),
                "{word}: the job stops as for Stop: {:?}",
                out.commands
            );
            assert!(view(&m).is_none(), "{word}: every You row is cleared");
            nothing_resumes(&mut m);
            // the word goes away: still nothing resumes by itself
            let out = m.handle(Event::ControllerWord(None));
            assert!(!resumes(&out));
            if confirm {
                m.handle(Event::Stopped);
            }
            assert!(
                matches!(m.state(), State::Done { .. }),
                "{word}: {:?}",
                m.state()
            );
            nothing_resumes(&mut m);
        }
    }
}

#[test]
fn s7_c17_a_door_while_the_measuring_lines_run_ends_the_change() {
    let mut m = started(StartRule::Immediate, false, JOB_C, plan_c());
    m.handle(Event::ChangeProbe(Some([Millimetres(-30.0); 3])));
    hold_at(&mut m, 3);
    m.handle(Event::ChangeTlo(0.0));
    let out = send(&mut m, &owner(), Message::Resume { skip_addons: false });
    assert!(resumes(&out));
    hold_at(&mut m, 5);
    send(
        &mut m,
        &owner(),
        Message::ConfirmChangeRow { row: Row::ToolIn },
    );
    let out = send(&mut m, &owner(), Message::Resume { skip_addons: false });
    assert!(resumes(&out), "Measure runs the measuring lines");
    assert_eq!(m.state(), State::Running);
    let out = m.handle(Event::ControllerWord(Some("Door".to_owned())));
    assert!(out.commands.contains(&ControllerCommand::Stop));
    assert!(view(&m).is_none());
    nothing_resumes(&mut m);
}

#[test]
fn s7_c17_a_reset_from_outside_in_the_hold_ends_the_change() {
    let mut m = a_ready(true);
    let out = m.handle(Event::JobFailedWith {
        elapsed_ms: 10,
        detail: "Reset at line 6".to_owned(),
    });
    assert!(!resumes(&out));
    assert!(view(&m).is_none());
    nothing_resumes(&mut m);
}

#[test]
fn s7_c17_a_door_during_a_jog_in_the_hold_ends_the_change_for_good() {
    for word in ["Door", "Check", "Sleep"] {
        let mut m = a_ready(true);
        let out = send(
            &mut m,
            &owner(),
            Message::JogBy {
                axis: JogAxis::Z,
                direction: JogDirection::Plus,
                distance: Millimetres(1.0),
                feed: Feed(600.0),
                hold: false,
            },
        );
        assert_eq!(error_of(&out), None, "{:?}", out.messages);
        assert_eq!(m.state(), State::Jogging);
        m.handle(Event::ControllerWord(Some(word.to_owned())));
        assert!(
            view(&m).is_none(),
            "{word}: the change ended during the jog"
        );
        m.handle(Event::JogEnded);
        m.handle(Event::ControllerWord(None));
        assert!(view(&m).is_none(), "{word}");
        nothing_resumes(&mut m);
        assert!(view(&m).is_none(), "{word}: no row comes back");
    }
}

#[test]
fn s7_c17_a_retry_while_a_stop_waits_for_the_controller_sends_nothing() {
    let mut m = started(StartRule::Immediate, true, JOB_C, plan_c());
    // the reference run's probe never touches
    m.handle(Event::Progress {
        line: 1,
        elapsed_ms: 1,
    });
    m.handle(Event::ChangeProbeFailed {
        text: "ALARM:5".to_owned(),
    });
    assert_eq!(m.state(), State::Paused);
    let out = send(&mut m, &owner(), Message::Stop);
    assert!(out.commands.contains(&ControllerCommand::Stop));
    let out = send(&mut m, &owner(), Message::RetryChange);
    assert!(
        out.commands.is_empty(),
        "no replay behind a pending Stop: {:?}",
        out.commands
    );
    nothing_resumes(&mut m);
}

#[test]
fn s7_c16_c20_under_the_owner_rule_a_members_resume_releases_only_through_the_guide() {
    // one row open: the owner's confirmation of the member's Resume is refused, nothing moves
    let mut m = started(StartRule::OwnerConfirms, false, JOB_A, plan_a());
    hold_at(&mut m, 6);
    for row in &YOU_A[..3] {
        send(&mut m, &owner(), Message::ConfirmChangeRow { row: *row });
    }
    let out = send(&mut m, &member(), Message::Resume { skip_addons: false });
    assert!(!resumes(&out));
    assert_eq!(m.state(), State::AwaitingLocalStart);
    let out = send(&mut m, &owner(), Message::Resume { skip_addons: false });
    assert_eq!(error_of(&out), Some(ErrorCode::ChangeNotConfirmed));
    assert!(!resumes(&out), "{:?}", out.commands);
    assert!(out.commands.is_empty());
    assert!(out.confirmed.is_none(), "a refused resume confirms nothing");
    assert!(out.change_log.is_empty());
    assert_eq!(m.state(), State::Paused);
    // every row confirmed by an owner: the owner's confirmation is the Release
    send(
        &mut m,
        &owner(),
        Message::ConfirmChangeRow { row: Row::ZIsSet },
    );
    send(&mut m, &member(), Message::Resume { skip_addons: false });
    assert_eq!(m.state(), State::AwaitingLocalStart);
    let out = send(&mut m, &owner(), Message::Resume { skip_addons: false });
    assert_eq!(error_of(&out), None);
    assert_eq!(
        out.commands,
        [ControllerCommand::ResumePlanned { to_safe_z: None }]
    );
    assert_eq!(out.change_log, ["change-confirm 1 2 release Laptop"]);
    assert!(out.confirmed.is_some());
    assert_eq!(m.state(), State::Running);
}

#[test]
fn s7_c14_zero_z_in_the_measure_hold_sends_g49_the_zero_then_g43_1_z0_and_the_read_back() {
    let mut m = started(StartRule::Immediate, false, JOB_C, plan_c());
    m.handle(Event::ChangeProbe(Some([Millimetres(-30.0); 3])));
    hold_at(&mut m, 3);
    m.handle(Event::ChangeTlo(0.0));
    send(&mut m, &owner(), Message::Resume { skip_addons: false });
    hold_at(&mut m, 5);
    send(
        &mut m,
        &owner(),
        Message::ConfirmChangeRow { row: Row::ToolIn },
    );
    send(&mut m, &owner(), Message::Resume { skip_addons: false });
    m.handle(Event::ChangeProbe(Some([Millimetres(-35.0); 3])));
    let out = hold_at(&mut m, 8);
    assert!(
        out.commands
            .contains(&ControllerCommand::ChangeLine("G43.1 Z-5".to_owned()))
    );
    m.handle(Event::ChangeTlo(-5.0));
    let out = send(&mut m, &owner(), Message::SetZero { axes: ZeroAxes::Z });
    assert_eq!(
        out.commands,
        [
            ControllerCommand::ChangeLine("G49".to_owned()),
            ControllerCommand::SetZero { axes: ZeroAxes::Z },
            ControllerCommand::ChangeLine("G43.1 Z0".to_owned()),
            ControllerCommand::ChangeOffsets,
        ]
    );
    // Release waits for the read-back of the new offset
    let out = send(&mut m, &owner(), Message::Resume { skip_addons: false });
    assert_eq!(error_of(&out), Some(ErrorCode::ChangeNotConfirmed));
    m.handle(Event::ChangeTlo(0.0));
    let out = send(&mut m, &owner(), Message::Resume { skip_addons: false });
    assert!(resumes(&out));
}
