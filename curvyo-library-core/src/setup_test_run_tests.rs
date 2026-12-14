//! Tests of the test run's levels and state machine (`specs/3q0n` S4b-C1, C2, C4, C6 to C10).
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::machine_shape::{Answer, Axis, Drive, Kinematics, MachineShape, Rigidity};
use crate::setup_assistant::{CurrentValues, Kind, Target};
use crate::setup_classes::CLASSES;
use crate::setup_test_levels::{Level, held_above_cap, levels, levels_of};

fn golden() -> String {
    let mut out = Vec::new();
    for r in &CLASSES {
        out.push(format!("{:?}", r.class));
        let numbers = [(Axis::X, r.rate, r.accel)];
        for l in levels_of(&numbers, &CurrentValues::default()) {
            let value = |t| l.values.iter().find(|v| v.0 == t).map_or(0.0, |v| v.1);
            out.push(format!(
                "  level {}: rate {} accel {}",
                l.n,
                value(Target::MaxRate(Axis::X)),
                value(Target::Acceleration(Axis::X))
            ));
        }
    }
    out.join("\n") + "\n"
}

fn mill_shape() -> MachineShape {
    MachineShape {
        drive_x: Some(Answer::Known(Drive::LeadScrew)),
        drive_y: Some(Answer::Known(Drive::LeadScrew)),
        drive_z: Some(Answer::Known(Drive::LeadScrew)),
        rigidity: Some(Answer::Known(Rigidity::Medium)),
        kinematics: Some(Answer::Known(Kinematics::Gantry)),
        ..MachineShape::default()
    }
}

#[test]
fn s4b_c01_the_levels_of_every_class_are_a_golden_and_step_a_quarter_up_to_the_cap() {
    assert_eq!(
        golden(),
        include_str!("../tests/fixtures/setup_test_run/levels.txt")
    );
    for r in &CLASSES {
        let numbers = [(Axis::X, r.rate, r.accel)];
        let all = levels_of(&numbers, &CurrentValues::default());
        let last = all.last().unwrap();
        assert!(last.values.iter().all(|v| match v.0 {
            Target::MaxRate(_) => v.1 == r.rate.cap.0,
            _ => v.1 == r.accel.cap.0,
        }));
        assert!(
            all.iter()
                .flat_map(|l| &l.values)
                .all(|v| v.1 <= r.rate.cap.0.max(r.accel.cap.0))
        );
        assert_eq!(all[0].n, 1);
    }
}

#[test]
fn s4b_c01_a_value_above_the_cap_is_left_out_and_never_stepped_up() {
    let shape = mill_shape();
    let mut current = CurrentValues::default();
    current.insert(Target::MaxRate(Axis::X), 9000.0);
    let all = levels(Kind::Mill, shape, &current, &[Axis::X, Axis::Y]);
    assert!(held_above_cap(
        Kind::Mill,
        shape,
        &current,
        &[Axis::X, Axis::Y]
    ));
    assert!(
        all.iter()
            .all(|l| l.values.iter().all(|v| v.0 != Target::MaxRate(Axis::X)))
    );
    assert!(!held_above_cap(Kind::Mill, shape, &current, &[Axis::Z]));
}

#[test]
fn s4b_c02_a_level_covers_only_the_rows_of_the_pattern_axes_each_capped_on_its_own() {
    let shape = mill_shape();
    let xy = levels(
        Kind::Mill,
        shape,
        &CurrentValues::default(),
        &[Axis::X, Axis::Y],
    );
    let rows: Vec<Target> = xy[0].values.iter().map(|v| v.0).collect();
    assert_eq!(
        rows,
        [
            Target::MaxRate(Axis::X),
            Target::MaxRate(Axis::Y),
            Target::Acceleration(Axis::X),
            Target::Acceleration(Axis::Y)
        ]
    );
    let z = levels(Kind::Mill, shape, &CurrentValues::default(), &[Axis::Z]);
    assert_eq!(
        z[0].values.iter().map(|v| v.0).collect::<Vec<_>>(),
        [Target::MaxRate(Axis::Z), Target::Acceleration(Axis::Z)]
    );
    // Z has its own, lower cap than X and Y.
    let top = |l: &[Level]| l.last().unwrap().values[0].1;
    assert!(top(&z) < top(&xy));
}

fn run(position_known: bool, ready: bool) -> TestRun {
    let rows = |a: f64, b: f64| {
        vec![
            (Target::MaxRate(Axis::X), a),
            (Target::Acceleration(Axis::X), b),
        ]
    };
    let levels = vec![
        Level {
            n: 1,
            values: rows(500.0, 20.0),
        },
        Level {
            n: 2,
            values: rows(625.0, 25.0),
        },
        Level {
            n: 3,
            values: rows(781.0, 31.0),
        },
    ];
    TestRun::new(
        true,
        levels,
        false,
        rows(1000.0, 40.0),
        position_known,
        ready,
    )
}

fn confirmed(mut r: TestRun) -> TestRun {
    for line in r.lines() {
        step(&mut r, RunEvent::Confirm(line, true));
    }
    r
}

fn write_ok() -> RunEvent {
    RunEvent::Written(WriteResult::Ok)
}

/// Runs level 1 and the pattern, standing in the Return check.
fn at_level(n: usize) -> TestRun {
    let mut r = confirmed(run(true, true));
    assert_eq!(step(&mut r, RunEvent::RunLevel).len(), 1);
    assert_eq!(step(&mut r, write_ok()), [RunAction::Move]);
    step(&mut r, RunEvent::PathEnded);
    for _ in 1..n {
        step(&mut r, RunEvent::ReturnCheck(Return::Yes));
        step(&mut r, RunEvent::Answer(Choice::Faster));
        step(&mut r, write_ok());
        step(&mut r, RunEvent::PathEnded);
    }
    r
}

#[test]
fn s4b_c04_nothing_is_written_or_moved_before_every_line_is_confirmed_and_the_machine_is_ready() {
    let mut r = run(true, true);
    assert_eq!(r.run_refusal(), Some("Not everything confirmed"));
    assert_eq!(step(&mut r, RunEvent::RunLevel), []);
    for line in r.lines().into_iter().take(2) {
        step(&mut r, RunEvent::Confirm(line, true));
    }
    assert_eq!(step(&mut r, RunEvent::RunLevel), [], "two lines of four");
    let mut busy = confirmed(run(true, false));
    assert_eq!(busy.run_refusal(), Some("The machine is not ready"));
    assert_eq!(step(&mut busy, RunEvent::RunLevel), []);
    step(&mut busy, RunEvent::StateChanged(Fact::Ready));
    assert_eq!(step(&mut busy, RunEvent::RunLevel).len(), 1);
}

#[test]
fn s4b_c04_an_unknown_position_asks_for_the_fifth_line_and_a_mill_for_the_spindle_line() {
    let known = run(true, true);
    let unknown = run(false, true);
    assert!(!known.lines().contains(&CheckLine::Fits));
    assert!(unknown.lines().contains(&CheckLine::Fits));
    assert!(known.lines().contains(&CheckLine::SpindleOff));
    let laser = TestRun::new(false, Vec::new(), false, Vec::new(), true, true);
    assert!(!laser.lines().contains(&CheckLine::SpindleOff));
    let mut r = unknown;
    for line in [
        CheckLine::Clear,
        CheckLine::SpindleOff,
        CheckLine::HandOnStop,
        CheckLine::Marked,
    ] {
        step(&mut r, RunEvent::Confirm(line, true));
    }
    assert_eq!(
        step(&mut r, RunEvent::RunLevel),
        [],
        "the size is not confirmed"
    );
    step(&mut r, RunEvent::Confirm(CheckLine::Fits, true));
    assert_eq!(step(&mut r, RunEvent::RunLevel).len(), 1);
}

#[test]
fn s4b_c06_run_level_writes_exactly_the_levels_rows_then_moves() {
    let mut r = confirmed(run(true, true));
    let actions = step(&mut r, RunEvent::RunLevel);
    assert_eq!(
        actions,
        [RunAction::Write(vec![
            (Target::MaxRate(Axis::X), 500.0),
            (Target::Acceleration(Axis::X), 20.0)
        ])]
    );
    assert_eq!(step(&mut r, write_ok()), [RunAction::Move]);
    assert_eq!(r.phase(), Phase::Moving);
}

#[test]
fn s4b_c06_a_locked_row_stops_the_stepping_and_the_run_does_not_go_on() {
    // Locked at level 1: the run ends, nothing moves, nothing is held.
    let mut r = confirmed(run(true, true));
    step(&mut r, RunEvent::RunLevel);
    let end = step(
        &mut r,
        RunEvent::Written(WriteResult::Locked { any_written: false }),
    );
    assert_eq!(end, [RunAction::End(Ending::Locked)]);
    assert!(!r.holds());
    // Locked at level 2: back to the answers of level 1, Faster is greyed.
    let mut r = at_level(1);
    step(&mut r, RunEvent::ReturnCheck(Return::Yes));
    step(&mut r, RunEvent::Answer(Choice::Faster));
    let end = step(
        &mut r,
        RunEvent::Written(WriteResult::Locked { any_written: false }),
    );
    assert_eq!(end, [RunAction::End(Ending::Locked)]);
    assert_eq!(r.phase(), Phase::Answering);
    assert_eq!(r.faster_refusal(), Some("Locked at the connector"));
    assert_eq!(step(&mut r, RunEvent::Answer(Choice::Faster)), []);
}

#[test]
fn s4b_c07_faster_writes_the_next_level_keep_ends_and_restores_nothing_slower_goes_back_one() {
    let mut r = at_level(1);
    step(&mut r, RunEvent::ReturnCheck(Return::Yes));
    let faster = step(&mut r, RunEvent::Answer(Choice::Faster));
    assert_eq!(
        faster,
        [RunAction::Write(vec![
            (Target::MaxRate(Axis::X), 625.0),
            (Target::Acceleration(Axis::X), 25.0)
        ])]
    );
    step(&mut r, write_ok());
    step(&mut r, RunEvent::PathEnded);
    step(&mut r, RunEvent::ReturnCheck(Return::Yes));
    assert_eq!(
        step(&mut r, RunEvent::Answer(Choice::Keep)),
        [RunAction::End(Ending::Kept)]
    );
    assert!(!r.holds(), "the kept level is the machine's value now");
    assert_eq!(
        step(&mut r, RunEvent::Stop),
        [],
        "nothing restored after Keep"
    );

    let mut r = at_level(2);
    step(&mut r, RunEvent::ReturnCheck(Return::Yes));
    let slower = step(&mut r, RunEvent::Answer(Choice::Slower));
    assert_eq!(
        slower,
        [RunAction::Write(vec![
            (Target::MaxRate(Axis::X), 500.0),
            (Target::Acceleration(Axis::X), 20.0)
        ])],
        "the previous level"
    );
    assert_eq!(step(&mut r, write_ok()), [RunAction::End(Ending::Slower)]);
    assert!(!r.holds());
}

#[test]
fn s4b_c07_slower_at_level_one_writes_the_values_from_before_the_run() {
    let mut r = at_level(1);
    step(&mut r, RunEvent::ReturnCheck(Return::Yes));
    let slower = step(&mut r, RunEvent::Answer(Choice::Slower));
    assert_eq!(
        slower,
        [RunAction::Write(vec![
            (Target::MaxRate(Axis::X), 1000.0),
            (Target::Acceleration(Axis::X), 40.0)
        ])]
    );
}

#[test]
fn s4b_c08_yes_allows_faster_no_acts_as_slower_and_not_sure_never_offers_faster() {
    let mut r = at_level(2);
    assert!(r.faster_refusal().is_some(), "not answered yet");
    step(&mut r, RunEvent::ReturnCheck(Return::Yes));
    assert_eq!(r.faster_refusal(), None);
    let mut r = at_level(2);
    let back = step(&mut r, RunEvent::ReturnCheck(Return::No));
    assert!(
        matches!(back.as_slice(), [RunAction::Write(rows)] if rows[0].1 == 500.0),
        "{back:?}"
    );
    assert_eq!(step(&mut r, write_ok()), [RunAction::End(Ending::LostStep)]);
    assert_eq!(r.ladder()[1], Rung::No);
    let mut r = at_level(1);
    step(&mut r, RunEvent::ReturnCheck(Return::NotSure));
    assert_eq!(
        step(&mut r, RunEvent::Answer(Choice::Faster)),
        [],
        "never Faster"
    );
    assert_eq!(step(&mut r, RunEvent::Answer(Choice::Slower)), []);
    assert_eq!(
        step(&mut r, RunEvent::Answer(Choice::RunAgain)),
        [RunAction::Move]
    );
    step(&mut r, RunEvent::PathEnded);
    step(&mut r, RunEvent::ReturnCheck(Return::NotSure));
    assert_eq!(
        step(&mut r, RunEvent::Answer(Choice::Keep)),
        [RunAction::End(Ending::Kept)]
    );
}

#[test]
fn s4b_c01_the_top_level_offers_no_faster() {
    let mut r = at_level(3);
    step(&mut r, RunEvent::ReturnCheck(Return::Yes));
    assert_eq!(
        r.faster_refusal(),
        Some("That is the highest the assistant goes")
    );
    assert_eq!(step(&mut r, RunEvent::Answer(Choice::Faster)), []);
}

fn restore_rows() -> RunAction {
    RunAction::Write(vec![
        (Target::MaxRate(Axis::X), 1000.0),
        (Target::Acceleration(Axis::X), 40.0),
    ])
}

#[test]
fn s4b_c09_stop_hold_alarm_and_a_lost_focus_cancel_and_restore_with_exactly_one_write() {
    for event in [
        RunEvent::Stop,
        RunEvent::FocusLost,
        RunEvent::StateChanged(Fact::Hold),
        RunEvent::StateChanged(Fact::Alarm),
    ] {
        let mut r = confirmed(run(true, true));
        step(&mut r, RunEvent::RunLevel);
        step(&mut r, write_ok());
        let actions = step(&mut r, event.clone());
        assert_eq!(actions, [RunAction::Cancel, restore_rows()], "{event:?}");
        assert_eq!(step(&mut r, write_ok()), [RunAction::End(Ending::Stopped)]);
        assert!(!r.holds());
        assert_eq!(r.ladder(), [Rung::Stopped]);
        assert_eq!(
            step(&mut r, RunEvent::Stop),
            [],
            "a second Stop writes nothing"
        );
        // A new run is offered once the lines are confirmed again.
        assert!(r.run_refusal().is_some());
    }
}

#[test]
fn s4b_c09_stop_between_levels_restores_without_a_cancel_and_after_keep_nothing() {
    let mut r = at_level(2);
    assert_eq!(step(&mut r, RunEvent::Stop), [restore_rows()]);
    // A Stop while the first write is still on its way waits for it, then restores.
    let mut r = confirmed(run(true, true));
    step(&mut r, RunEvent::RunLevel);
    assert_eq!(step(&mut r, RunEvent::Stop), []);
    assert_eq!(step(&mut r, write_ok()), [restore_rows()]);
    assert_eq!(step(&mut r, write_ok()), [RunAction::End(Ending::Stopped)]);
    // A write that never went through leaves nothing to restore.
    let mut r = confirmed(run(true, true));
    step(&mut r, RunEvent::RunLevel);
    step(&mut r, RunEvent::Stop);
    let end = step(
        &mut r,
        RunEvent::Written(WriteResult::Locked { any_written: false }),
    );
    assert_eq!(end, [RunAction::End(Ending::Stopped)]);
}

#[test]
fn s4b_c10_a_lost_connection_writes_nothing_and_restore_previous_values_stays_offered() {
    let mut r = at_level(2);
    assert_eq!(step(&mut r, RunEvent::Lost), [RunAction::End(Ending::Lost)]);
    assert!(r.holds());
    assert_eq!(r.run_refusal(), Some("Restore previous values first"));
    assert_eq!(
        step(&mut r, RunEvent::StateChanged(Fact::Ready)),
        [],
        "nothing on reconnect"
    );
    assert_eq!(step(&mut r, RunEvent::Restore), [restore_rows()]);
    assert_eq!(step(&mut r, write_ok()), [RunAction::End(Ending::Restored)]);
    assert!(!r.holds());
}

#[test]
fn s4b_c10_a_failed_restore_keeps_the_level_and_the_offer() {
    let mut r = at_level(2);
    step(&mut r, RunEvent::Stop);
    let end = step(
        &mut r,
        RunEvent::Written(WriteResult::Locked { any_written: false }),
    );
    assert_eq!(end, [RunAction::End(Ending::RestoreFailed)]);
    assert!(r.holds());
    assert_eq!(step(&mut r, RunEvent::Restore), [restore_rows()]);
    step(&mut r, write_ok());
    assert!(!r.holds());
}
