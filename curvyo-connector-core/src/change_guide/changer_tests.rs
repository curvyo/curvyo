//! Table tests of the changer's part of the guide (`specs/3q0n` slice 9, S9-C6, S9-C7, S9-C15,
//! S9-C19, S9-C20): three holds per change, rows that follow the reported position, the
//! sensor's failure and the record of where a change stopped.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::{
    ChangePlan, ChangeRefusal, ChangerContext, Failure, Guide, GuideAction, GuideEvent,
    MeasureKind, MeasurePlan, PlannedChange, PlannedHold, Row, RowState, classify,
};
use crate::millimetres::Millimetres as Mm;

const OUT: [f64; 2] = [-100.0, -20.0];
const INTO: [f64; 2] = [-120.0, -20.0];
const SENSOR: [f64; 2] = [-30.0, -40.0];

fn mm(p: [f64; 2]) -> [Mm; 2] {
    [Mm(p[0]), Mm(p[1])]
}

fn hold(line: u32, rows: &[Row]) -> PlannedHold {
    PlannedHold {
        line,
        rows: rows.to_vec(),
    }
}

/// The reference run of T1 (hold at line 14) and the change to T2 (holds at 30, 40 and 50).
fn plan() -> Guide {
    let kind = MeasureKind::ChangerSensor {
        out: mm(OUT),
        into: mm(INTO),
        sensor: mm(SENSOR),
    };
    Guide::new(ChangePlan {
        safe_z: Mm(-5.0),
        changes: vec![
            PlannedChange {
                tool: 1,
                reference: true,
                change_at: None,
                holds: vec![hold(
                    14,
                    &[Row::ProbeTouched, Row::LengthStored, Row::Release],
                )],
                measure: Some(MeasurePlan {
                    first: 5,
                    last: 13,
                    kind: MeasureKind::Sensor,
                }),
            },
            PlannedChange {
                tool: 2,
                reference: false,
                change_at: None,
                holds: vec![
                    hold(30, &[Row::Stopped, Row::AtPocketOut, Row::ToolOutOfHolder]),
                    hold(40, &[Row::AtPocketIn, Row::ToolInHolder]),
                    hold(50, &[Row::ProbeTouched, Row::LengthStored, Row::Release]),
                ],
                measure: Some(MeasurePlan {
                    first: 41,
                    last: 48,
                    kind,
                }),
            },
        ],
    })
}

fn at(g: &mut Guide, mpos: [f64; 3]) {
    g.step(GuideEvent::Report {
        mpos: Some(mpos),
        wco: None,
        spindle_on: Some(false),
        probe_pin: None,
    });
}

fn state(g: &Guide, row: Row) -> RowState {
    g.view()
        .unwrap()
        .rows
        .iter()
        .find(|r| r.row == row)
        .unwrap()
        .state
}

/// The reference run measured, so the change to T2 has something to subtract.
fn referenced() -> Guide {
    let mut g = plan();
    g.step(GuideEvent::Probe([0.0, 0.0, -30.0]));
    g.step(GuideEvent::HoldReached { line: 14 });
    g.step(GuideEvent::Tlo(0.0));
    g.confirm(Row::Release, "o").unwrap();
    g
}

#[test]
fn s9_c15_the_pocket_rows_follow_the_reported_position_within_0_05_mm() {
    let mut g = referenced();
    g.step(GuideEvent::HoldReached { line: 30 });
    assert_eq!(state(&g, Row::Stopped), RowState::Done);
    assert_eq!(state(&g, Row::AtPocketOut), RowState::Waiting);
    at(&mut g, [OUT[0] + 0.06, OUT[1], -40.0]);
    assert_eq!(
        state(&g, Row::AtPocketOut),
        RowState::Waiting,
        "0.06 mm off"
    );
    at(&mut g, [OUT[0] + 0.04, OUT[1], -40.0]);
    assert_eq!(state(&g, Row::AtPocketOut), RowState::Done);
    // A jog during the hold opens the row again; the confirmation stays a confirmation.
    g.step(GuideEvent::Jogged);
    assert_eq!(state(&g, Row::AtPocketOut), RowState::Waiting);
}

#[test]
fn s9_c07_the_tool_rows_are_always_you_rows_and_resume_their_hold() {
    let mut g = referenced();
    g.step(GuideEvent::HoldReached { line: 30 });
    assert!(g.offered());
    let actions = g.confirm(Row::ToolOutOfHolder, "owner").unwrap();
    assert!(actions.contains(&GuideAction::Resume { to_safe_z: None }));
    assert!(matches!(&actions[0], GuideAction::Log(l) if l.contains("tool_out_of_holder")));
    // The second hold's tool row resumes too, and the measure hold is not measured before the probe.
    let actions = g.step(GuideEvent::HoldReached { line: 40 });
    assert!(
        actions.is_empty(),
        "no length is stored at the tool-in hold"
    );
    assert_eq!(g.view().unwrap().failure, None);
    g.confirm(Row::ToolInHolder, "owner").unwrap();
    assert!(g.measuring());
}

#[test]
fn s9_c07_a_closed_sensor_is_refused_before_the_probe() {
    let mut g = referenced();
    g.step(GuideEvent::HoldReached { line: 30 });
    g.confirm(Row::ToolOutOfHolder, "o").unwrap();
    g.step(GuideEvent::HoldReached { line: 40 });
    at(&mut g, [INTO[0], INTO[1], -40.0]);
    g.step(GuideEvent::Report {
        mpos: None,
        wco: None,
        spindle_on: Some(false),
        probe_pin: Some(true),
    });
    assert_eq!(
        g.confirm(Row::ToolInHolder, "o"),
        Err(ChangeRefusal::Failed(Failure::ProbeClosed))
    );
}

#[test]
fn s9_c06_a_sensor_that_does_not_touch_names_the_sensor_and_offers_retry() {
    let mut g = referenced();
    g.step(GuideEvent::HoldReached { line: 30 });
    g.confirm(Row::ToolOutOfHolder, "o").unwrap();
    g.step(GuideEvent::HoldReached { line: 40 });
    g.confirm(Row::ToolInHolder, "o").unwrap();
    g.step(GuideEvent::ProbeFailed("ALARM:5".into()));
    let want = Failure::SensorNotTriggered {
        text: "ALARM:5".into(),
        at: mm(SENSOR),
    };
    assert_eq!(g.view().unwrap().failure, Some(want.clone()));
    assert!(g.failed(), "nothing resumes by itself");
    assert_eq!(
        g.resume("o"),
        Err(ChangeRefusal::Failed(want)),
        "the job does not resume"
    );
    let actions = g.retry().unwrap();
    assert_eq!(
        actions,
        [GuideAction::Replay {
            first: 41,
            last: 48,
            safe_z: -5.0
        }]
    );
    // The measure hold arrives with the contact and stores the length against the reference.
    g.step(GuideEvent::Probe([0.0, 0.0, -28.0]));
    let actions = g.step(GuideEvent::HoldReached { line: 50 });
    assert_eq!(actions[0], GuideAction::Send("G43.1 Z2".into()));
}

#[test]
fn s9_c19_the_end_clears_the_confirmations_and_keeps_where_it_stopped() {
    let mut g = referenced();
    g.step(GuideEvent::HoldReached { line: 30 });
    at(&mut g, [OUT[0], OUT[1], -40.0]);
    g.end();
    assert!(g.view().is_none(), "every confirmation is gone");
    let stop = g.stopped_at().unwrap();
    assert_eq!((stop.tool, stop.row), (2, Some(Row::ToolOutOfHolder)));
    assert_eq!(stop.mpos, Some([OUT[0], OUT[1], -40.0]));
    assert_eq!(g.resume("o"), Err(ChangeRefusal::NotHere));
    g.step(GuideEvent::HoldReached { line: 30 });
    assert!(g.stopped_at().is_none() || g.view().is_some());
    assert_eq!(state(&g, Row::ToolOutOfHolder), RowState::Waiting);
}

#[test]
fn s9_c10_c11_c20_the_failures_of_the_controller_become_codes_with_the_right_retry() {
    let ctx = |text| ChangerContext {
        tool: 2,
        sensor: Some(mm(SENSOR)),
        text,
    };
    assert!(matches!(
        classify(ctx("ALARM:5")),
        Failure::SensorNotTriggered { .. }
    ));
    assert_eq!(
        classify(ctx("error: pocket 2 is empty")),
        Failure::PocketEmpty { tool: 2 }
    );
    assert_eq!(
        classify(ctx("tool not released from spindle")),
        Failure::ToolNotReleased
    );
    assert!(matches!(
        classify(ctx("error:20")),
        Failure::ChangerStopped { .. }
    ));
    assert!(classify(ctx("ALARM:5")).retryable());
    assert!(classify(ctx("error: pocket 2 is empty")).retryable());
    assert!(!classify(ctx("tool not released from spindle")).retryable());
    assert!(!classify(ctx("error:20")).retryable(), "Stop only");
    assert_eq!(Failure::every_code().len(), 8);
}
