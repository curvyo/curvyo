//! Table tests of the guide's state machine (`specs/3q0n` S7-C9 to S7-C17, S7-C19, ADR bnmk).
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::{
    ChangePlan, ChangeRefusal, Failure, Guide, GuideAction, GuideEvent, MeasureKind, MeasurePlan,
    PlannedChange, PlannedHold, Row, RowState, offline,
};
use crate::millimetres::Millimetres as Mm;

const SAFE: f64 = -5.0;

fn hold(line: u32, rows: &[Row]) -> PlannedHold {
    PlannedHold {
        line,
        rows: rows.to_vec(),
    }
}

const FIRST: [Row; 9] = [
    Row::Stopped,
    Row::ZSafe,
    Row::AtChangePosition,
    Row::SpindleOff,
    Row::MotorsHeld,
    Row::ToolIn,
    Row::ClipOn,
    Row::PlateInPlace,
    Row::Measure,
];

fn plate() -> PlannedChange {
    PlannedChange {
        tool: 2,
        reference: false,
        change_at: Some([Mm(-10.0), Mm(-10.0)]),
        holds: vec![
            hold(10, &[FIRST.as_slice(), &[]].concat()),
            hold(
                20,
                &[Row::ProbeTouched, Row::ZSet, Row::ClipOff, Row::Release],
            ),
        ],
        measure: Some(MeasurePlan {
            first: 11,
            last: 18,
            kind: MeasureKind::Plate {
                thickness_mm: Mm(10.0),
            },
        }),
    }
}

fn manual() -> PlannedChange {
    PlannedChange {
        tool: 2,
        reference: false,
        change_at: None,
        holds: vec![hold(
            30,
            &[
                Row::Stopped,
                Row::ZSafe,
                Row::SpindleOff,
                Row::MotorsHeld,
                Row::ToolIn,
                Row::ZIsSet,
                Row::Release,
            ],
        )],
        measure: None,
    }
}

fn sensor(tool: u32, reference: bool, line: u32) -> PlannedChange {
    let rows: &[Row] = &[Row::ProbeTouched, Row::LengthStored, Row::Release];
    let mut holds = Vec::new();
    if !reference {
        holds.push(hold(
            line,
            &[
                Row::Stopped,
                Row::ZSafe,
                Row::SpindleOff,
                Row::ToolIn,
                Row::Measure,
            ],
        ));
    }
    holds.push(hold(line + 10, rows));
    PlannedChange {
        tool,
        reference,
        change_at: None,
        holds,
        measure: Some(MeasurePlan {
            first: line + 1,
            last: line + 8,
            kind: MeasureKind::Sensor,
        }),
    }
}

fn guide(changes: Vec<PlannedChange>) -> Guide {
    Guide::new(ChangePlan {
        safe_z: Mm(SAFE),
        changes,
    })
}

fn report(g: &mut Guide, mpos: [f64; 3], spindle: Option<bool>, pin: Option<bool>) {
    g.step(GuideEvent::Report {
        mpos: Some(mpos),
        wco: None,
        spindle_on: spindle,
        probe_pin: pin,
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

fn confirm_all(g: &mut Guide, rows: &[Row]) {
    for row in rows {
        g.confirm(*row, "owner").unwrap();
    }
}

#[test]
fn s7_c12_an_automatic_row_changes_only_on_the_controllers_report() {
    let mut g = guide(vec![plate()]);
    g.step(GuideEvent::HoldReached { line: 10 });
    assert_eq!(state(&g, Row::Stopped), RowState::Done);
    assert_eq!(
        state(&g, Row::ZSafe),
        RowState::Waiting,
        "no report yet: Waiting"
    );
    report(&mut g, [-10.0, -10.0, 0.0], None, None);
    assert_eq!(state(&g, Row::ZSafe), RowState::Waiting);
    report(&mut g, [-10.0, -10.0, -5.04], None, None);
    assert_eq!(state(&g, Row::ZSafe), RowState::Done);
    assert_eq!(state(&g, Row::AtChangePosition), RowState::Done);
    report(&mut g, [-10.2, -10.0, -5.0], None, None);
    assert_eq!(
        state(&g, Row::AtChangePosition),
        RowState::Waiting,
        "0.2 mm off"
    );
}

#[test]
fn s7_c13_no_you_row_is_offered_before_stopped_and_while_the_spindle_is_reported_on() {
    let mut g = guide(vec![plate()]);
    assert!(!g.offered());
    assert_eq!(g.confirm(Row::ToolIn, "o"), Err(ChangeRefusal::NotHere));
    g.step(GuideEvent::HoldReached { line: 10 });
    report(&mut g, [-10.0, -10.0, -5.0], Some(true), None);
    assert!(!g.offered(), "A: shows the spindle on");
    assert_eq!(
        g.confirm(Row::SpindleOff, "o"),
        Err(ChangeRefusal::NotOffered)
    );
    report(&mut g, [-10.0, -10.0, -5.0], Some(false), None);
    assert!(g.offered());
    assert!(g.confirm(Row::SpindleOff, "o").is_ok());
    // A controller that sends no `A:` never claims the spindle is off, and never blocks.
    let mut g = guide(vec![plate()]);
    g.step(GuideEvent::HoldReached { line: 10 });
    assert!(g.offered());
}

#[test]
fn s7_c14_the_last_row_waits_for_every_row_before_it_and_a_jog_changes_no_confirmation() {
    let mut g = guide(vec![plate()]);
    g.step(GuideEvent::HoldReached { line: 10 });
    report(&mut g, [-10.0, -10.0, -5.0], None, None);
    assert_eq!(
        g.confirm(Row::Measure, "o"),
        Err(ChangeRefusal::Open(Row::SpindleOff))
    );
    confirm_all(&mut g, &[Row::SpindleOff, Row::MotorsHeld]);
    g.step(GuideEvent::Jogged);
    assert_eq!(state(&g, Row::AtChangePosition), RowState::Waiting);
    assert_eq!(state(&g, Row::SpindleOff), RowState::Confirmed);
    assert_eq!(
        g.confirm(Row::Measure, "o"),
        Err(ChangeRefusal::Open(Row::ToolIn))
    );
    confirm_all(&mut g, &[Row::ToolIn, Row::ClipOn, Row::PlateInPlace]);
    let actions = g.confirm(Row::Measure, "o").unwrap();
    assert!(
        actions.contains(&GuideAction::Resume {
            to_safe_z: Some(SAFE)
        }),
        "the resume after a jog goes to G53 G0 Z<safe>: {actions:?}"
    );
}

#[test]
fn s7_c16_scenario_a_ends_only_with_z_is_set_and_release() {
    let mut g = guide(vec![manual()]);
    g.step(GuideEvent::HoldReached { line: 30 });
    confirm_all(&mut g, &[Row::SpindleOff, Row::MotorsHeld, Row::ToolIn]);
    assert_eq!(
        g.confirm(Row::Release, "o"),
        Err(ChangeRefusal::Open(Row::ZIsSet))
    );
    g.confirm(Row::ZIsSet, "o").unwrap();
    let a = g.confirm(Row::Release, "o").unwrap();
    assert_eq!(a.last(), Some(&GuideAction::Resume { to_safe_z: None }));
    assert!(g.view().is_none(), "the change is over after the last hold");
}

#[test]
fn s7_c9_a_probe_that_does_not_touch_keeps_the_job_held_and_offers_retry() {
    let mut g = guide(vec![plate()]);
    g.step(GuideEvent::HoldReached { line: 10 });
    confirm_all(
        &mut g,
        &[
            Row::SpindleOff,
            Row::MotorsHeld,
            Row::ToolIn,
            Row::ClipOn,
            Row::PlateInPlace,
        ],
    );
    g.confirm(Row::Measure, "o").unwrap();
    assert!(g.measuring());
    g.step(GuideEvent::ProbeFailed("ALARM:5 Probe fail".into()));
    let v = g.view().unwrap();
    assert_eq!(
        v.failure,
        Some(Failure::ProbeNoContact {
            text: "ALARM:5 Probe fail".into()
        })
    );
    assert_eq!(state(&g, Row::ProbeTouched), RowState::Failed);
    assert_eq!(
        state(&g, Row::PlateInPlace),
        RowState::Confirmed,
        "rows stay confirmed"
    );
    let actions = g.retry().unwrap();
    assert_eq!(
        actions,
        [GuideAction::Replay {
            first: 11,
            last: 18,
            safe_z: SAFE
        }]
    );
    assert!(g.view().unwrap().failure.is_none());
    // a second retry without a failure is refused
    assert_eq!(g.retry(), Err(ChangeRefusal::NotHere));
}

#[test]
fn s7_c10_a_closed_probe_stops_the_measure_and_opening_it_offers_it_again() {
    let mut g = guide(vec![plate()]);
    g.step(GuideEvent::HoldReached { line: 10 });
    report(&mut g, [-10.0, -10.0, -5.0], None, Some(true));
    confirm_all(
        &mut g,
        &[
            Row::SpindleOff,
            Row::MotorsHeld,
            Row::ToolIn,
            Row::ClipOn,
            Row::PlateInPlace,
        ],
    );
    assert_eq!(
        g.confirm(Row::Measure, "o"),
        Err(ChangeRefusal::Failed(Failure::ProbeClosed))
    );
    assert!(g.at_hold(), "nothing resumed");
    report(&mut g, [-10.0, -10.0, -5.0], None, Some(false));
    assert!(g.view().unwrap().failure.is_none());
    assert!(g.confirm(Row::Measure, "o").is_ok());
}

fn measured_plate(g: &mut Guide) {
    g.step(GuideEvent::HoldReached { line: 10 });
    confirm_all(
        g,
        &[
            Row::SpindleOff,
            Row::MotorsHeld,
            Row::ToolIn,
            Row::ClipOn,
            Row::PlateInPlace,
        ],
    );
    g.confirm(Row::Measure, "o").unwrap();
}

#[test]
fn s7_c11_release_waits_for_the_probe_and_the_work_z_reports() {
    let mut g = guide(vec![plate()]);
    measured_plate(&mut g);
    g.step(GuideEvent::Probe([-10.0, -50.0, -42.0]));
    assert_eq!(state(&g, Row::ProbeTouched), RowState::Done);
    g.step(GuideEvent::HoldReached { line: 20 });
    g.confirm(Row::ClipOff, "o").unwrap();
    assert_eq!(
        g.confirm(Row::Release, "o"),
        Err(ChangeRefusal::Open(Row::ZSet))
    );
    // WCO z = contact - thickness = -52
    g.step(GuideEvent::Report {
        mpos: Some([-10.0, -50.0, -5.0]),
        wco: Some([0.0, 0.0, -52.0]),
        spindle_on: None,
        probe_pin: None,
    });
    assert_eq!(state(&g, Row::ZSet), RowState::Done);
    assert!(g.ready());
    assert!(g.confirm(Row::Release, "o").is_ok());
}

#[test]
fn s7_c6_the_connector_stores_the_length_of_a_sensor_change_from_the_contact() {
    let mut g = guide(vec![sensor(1, true, 4), sensor(2, false, 40)]);
    // The reference run probes before its only hold.
    g.step(GuideEvent::Probe([0.0, 0.0, -30.0]));
    let actions = g.step(GuideEvent::HoldReached { line: 14 });
    assert_eq!(
        actions,
        [
            GuideAction::Send("G43.1 Z0".into()),
            GuideAction::ReadOffsets
        ]
    );
    assert_eq!(state(&g, Row::ProbeTouched), RowState::Done);
    assert_eq!(
        state(&g, Row::LengthStored),
        RowState::Waiting,
        "not on the send"
    );
    assert!(
        g.confirm(Row::Release, "o").is_err(),
        "not before the read-back"
    );
    g.step(GuideEvent::Tlo(0.0));
    assert_eq!(state(&g, Row::LengthStored), RowState::Done);
    g.confirm(Row::Release, "o").unwrap();
    // The next tool is 2.5 mm longer: its contact is 2.5 mm higher.
    g.step(GuideEvent::HoldReached { line: 40 });
    confirm_all(&mut g, &[Row::SpindleOff, Row::ToolIn]);
    g.confirm(Row::Measure, "o").unwrap();
    g.step(GuideEvent::Probe([0.0, 0.0, -27.5]));
    let actions = g.step(GuideEvent::HoldReached { line: 50 });
    assert_eq!(
        actions,
        [
            GuideAction::Send("G43.1 Z2.5".into()),
            GuideAction::ReadOffsets
        ]
    );
    g.step(GuideEvent::Tlo(2.4));
    assert_eq!(
        g.view().unwrap().failure,
        Some(Failure::LengthNotStored),
        "a read-back that differs by more than 0.01 mm is not stored"
    );
    assert_eq!(
        g.confirm(Row::Release, "o"),
        Err(ChangeRefusal::Failed(Failure::LengthNotStored))
    );
}

#[test]
fn x0k2_a_continued_guide_measures_a_later_change_against_the_stored_reference() {
    // The run before the stop measured against -30 and left a length of 0; the continued job
    // has no reference run of its own (`specs/x0k2-continue-job` adrs X7).
    let plan = ChangePlan {
        safe_z: Mm(SAFE),
        changes: vec![sensor(2, false, 40)],
    };
    let mut g = Guide::with_length(plan, tl(-30.0, 0.0));
    assert_eq!(g.length(), Some(tl(-30.0, 0.0)));
    g.step(GuideEvent::HoldReached { line: 40 });
    confirm_all(&mut g, &[Row::SpindleOff, Row::ToolIn]);
    g.confirm(Row::Measure, "o").unwrap();
    g.step(GuideEvent::Probe([0.0, 0.0, -27.5]));
    let actions = g.step(GuideEvent::HoldReached { line: 50 });
    assert_eq!(
        actions,
        [
            GuideAction::Send("G43.1 Z2.5".into()),
            GuideAction::ReadOffsets
        ]
    );
    assert_eq!(
        g.length(),
        Some(tl(-30.0, 2.5)),
        "kept after the change ends"
    );
    g.end();
    assert_eq!(g.length(), Some(tl(-30.0, 2.5)));
}

#[test]
fn s7_c6_a_sensor_change_without_a_measured_reference_is_refused() {
    let mut g = guide(vec![sensor(2, false, 40)]);
    g.step(GuideEvent::HoldReached { line: 40 });
    confirm_all(&mut g, &[Row::SpindleOff, Row::ToolIn]);
    g.confirm(Row::Measure, "o").unwrap();
    g.step(GuideEvent::Probe([0.0, 0.0, -27.5]));
    let actions = g.step(GuideEvent::HoldReached { line: 50 });
    assert!(actions.is_empty(), "no offset is guessed");
    assert_eq!(g.view().unwrap().failure, Some(Failure::NoReference));
}

#[test]
fn s7_c14_zero_z_in_a_sensor_hold_makes_the_fitted_tool_the_reference() {
    let mut g = guide(vec![sensor(1, true, 4), sensor(2, false, 40)]);
    g.step(GuideEvent::Probe([0.0, 0.0, -30.0]));
    g.step(GuideEvent::HoldReached { line: 14 });
    g.step(GuideEvent::Tlo(0.0));
    g.confirm(Row::Release, "o").unwrap();
    g.step(GuideEvent::HoldReached { line: 40 });
    confirm_all(&mut g, &[Row::SpindleOff, Row::ToolIn]);
    assert_eq!(
        g.step(GuideEvent::ZeroZ),
        [GuideAction::Send("G49".into())],
        "G49 goes before the G10 L20"
    );
    g.confirm(Row::Measure, "o").unwrap();
    g.step(GuideEvent::Probe([0.0, 0.0, -20.0]));
    let actions = g.step(GuideEvent::HoldReached { line: 50 });
    assert_eq!(
        actions[0],
        GuideAction::Send("G43.1 Z0".into()),
        "never applied twice"
    );
}

#[test]
fn s7_c17_the_end_clears_every_row_and_the_next_change_starts_at_the_first_row() {
    let mut g = guide(vec![plate()]);
    g.step(GuideEvent::HoldReached { line: 10 });
    confirm_all(&mut g, &[Row::SpindleOff, Row::MotorsHeld]);
    g.end();
    assert!(g.view().is_none() && !g.offered());
    g.step(GuideEvent::HoldReached { line: 10 });
    assert_eq!(state(&g, Row::SpindleOff), RowState::Waiting);
    assert_eq!(state(&g, Row::Stopped), RowState::Done);
}

#[test]
fn s7_c19_the_view_shows_one_change_and_offline_lists_every_one_waiting() {
    let mut g = guide(vec![plate(), manual()]);
    g.step(GuideEvent::HoldReached { line: 10 });
    assert_eq!(g.view().unwrap().change, 0);
    let offline = offline(g.plan());
    assert_eq!(offline.len(), 2);
    assert!(
        offline
            .iter()
            .flat_map(|v| &v.rows)
            .all(|r| r.state == RowState::Waiting)
    );
    assert_eq!(offline[0].rows.len(), 13);
}

#[test]
fn s7_c20_a_plan_fits_only_when_every_hold_is_an_m0_line() {
    let plan = ChangePlan {
        safe_z: Mm(SAFE),
        changes: vec![manual()],
    };
    let mut text = "G0 X0\n".repeat(29);
    text.push_str("M0\nG0 X1\n");
    assert!(plan.fits(&text));
    assert!(!plan.fits("G0 X0\n"));
}

fn tl(reference: f64, offset: f64) -> crate::job_list::ToolLength {
    crate::job_list::ToolLength {
        reference_z: Mm(reference),
        offset: Mm(offset),
    }
}
