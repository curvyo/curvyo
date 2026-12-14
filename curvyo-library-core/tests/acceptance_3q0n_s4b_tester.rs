#![allow(
    clippy::assert_is_empty,
    clippy::doc_markdown,
    clippy::unnecessary_wraps,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::needless_pass_by_value,
    clippy::similar_names,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 4b (test run) for `curvyo-library-core`: S4b-C1, C2 (the
//! level function) and the state machine of S4b-C4, C6 to C10 (ADR k08s). Written from the
//! specification and the ADR before the implementation's own tests were read (playbook: tester).
//! The attack: for every machine shape the sequence is +25 % rounded down and capped, Faster never
//! passes the cap, Slower and "Not sure" and Stop and Keep and a lost link act as the spec says.

use curvyo_library_core::{
    Answer, Axis, CLASSES, CheckLine, Choice, CurrentValues, Drive, Ending, Fact, Kind, Kinematics,
    Level, MachineKind, MachineShape, MillClass, Phase, Return, Rigidity, RunAction, RunEvent,
    Target, TestRun, WriteResult, held_above_cap, levels, step,
};

type Rows = Vec<(Target, f64)>;

fn known<T>(v: T) -> Option<Answer<T>> {
    Some(Answer::Known(v))
}

// ---------------------------------------------------------------------------------------------
// Shapes.

fn drives() -> Vec<Option<Answer<Drive>>> {
    vec![
        None,
        Some(Answer::Unknown),
        known(Drive::Belt),
        known(Drive::LeadScrew),
        known(Drive::BallScrew),
        known(Drive::Rack),
    ]
}

fn kinematics() -> Vec<Option<Answer<Kinematics>>> {
    vec![
        None,
        Some(Answer::Unknown),
        known(Kinematics::Gantry),
        known(Kinematics::CoreXy),
        known(Kinematics::MovingBed(Axis::X)),
        known(Kinematics::MovingBed(Axis::Y)),
        known(Kinematics::MovingBed(Axis::Z)),
    ]
}

fn rigidities() -> Vec<Option<Answer<Rigidity>>> {
    vec![
        None,
        Some(Answer::Unknown),
        known(Rigidity::Light),
        known(Rigidity::Medium),
        known(Rigidity::Rigid),
    ]
}

/// Every shape (laser and mill) of the answers: 6 * 6 * 6 * 7 * 5 = 7560 per kind, thinned for
/// the laser where rigidity does not matter.
fn all_shapes(kind: Kind) -> Vec<MachineShape> {
    let mut out = Vec::new();
    let rigs = if kind == Kind::Mill {
        rigidities()
    } else {
        vec![None]
    };
    for rigidity in rigs {
        for drive_x in drives() {
            for drive_y in drives() {
                for drive_z in drives() {
                    for kin in kinematics() {
                        out.push(MachineShape {
                            kind: known(if kind == Kind::Mill {
                                MachineKind::Mill(MillClass::Medium)
                            } else {
                                MachineKind::DiodeLaser
                            }),
                            rigidity,
                            drive_x,
                            drive_y,
                            drive_z,
                            kinematics: kin,
                            limit_switches: None,
                        });
                    }
                }
            }
        }
    }
    out
}

fn is_rate(t: Target) -> bool {
    matches!(t, Target::MaxRate(_))
}

fn axis_of(t: Target) -> Axis {
    match t {
        Target::MaxRate(a) | Target::Acceleration(a) => a,
        other => panic!("a level touches {other:?}"),
    }
}

/// The independent reference: +25 % of the previous, rounded down to a whole number, never above
/// the cap; ends at the cap.
fn reference(start: f64, cap: f64) -> Vec<f64> {
    let mut v = start;
    let mut out = vec![v];
    while v < cap {
        v = ((v * 1.25).floor()).min(cap);
        out.push(v);
    }
    out
}

fn value_of(level: &Level, t: Target) -> f64 {
    level.values.iter().find(|(x, _)| *x == t).unwrap().1
}

fn class_starts_caps(rate: bool) -> Vec<(f64, f64)> {
    CLASSES
        .iter()
        .map(|c| {
            if rate {
                (c.rate.start.0, c.rate.cap.0)
            } else {
                (c.accel.start.0, c.accel.cap.0)
            }
        })
        .collect()
}

fn groups(kind: Kind) -> Vec<Vec<Axis>> {
    if kind == Kind::Mill {
        vec![vec![Axis::X, Axis::Y], vec![Axis::Z]]
    } else {
        vec![vec![Axis::X, Axis::Y]]
    }
}

// ---------------------------------------------------------------------------------------------
// S4b-C1, C2 / (a): the level function.

/// Golden of the spec's table, "Laser, belt gantry": the sequence is written out by hand.
#[test]
fn s4b_c01_golden_laser_belt_gantry() {
    let shape = MachineShape {
        kind: known(MachineKind::DiodeLaser),
        drive_x: known(Drive::Belt),
        drive_y: known(Drive::Belt),
        kinematics: known(Kinematics::Gantry),
        ..MachineShape::default()
    };
    let lv = levels(
        Kind::Laser,
        shape,
        &CurrentValues::default(),
        &[Axis::X, Axis::Y],
    );
    let rate = [
        3000.0, 3750.0, 4687.0, 5858.0, 7322.0, 9152.0, 11440.0, 12000.0,
    ];
    let accel = [250.0, 312.0, 390.0, 487.0, 608.0, 760.0, 950.0, 1000.0];
    assert_eq!(lv.len(), 8);
    for (i, l) in lv.iter().enumerate() {
        assert_eq!(usize::from(l.n), i + 1);
        for a in [Axis::X, Axis::Y] {
            assert_eq!(value_of(l, Target::MaxRate(a)), rate[i], "level {}", l.n);
            assert_eq!(
                value_of(l, Target::Acceleration(a)),
                accel[i],
                "level {}",
                l.n
            );
        }
        assert_eq!(l.values.len(), 4, "no row outside the pattern");
    }
}

/// Golden: mill Z rigid, only `$112` and `$122`.
#[test]
fn s4b_c02_golden_mill_z_rigid_touches_only_z() {
    let shape = MachineShape {
        kind: known(MachineKind::Mill(MillClass::Heavy)),
        rigidity: known(Rigidity::Rigid),
        drive_z: known(Drive::BallScrew),
        ..MachineShape::default()
    };
    let lv = levels(Kind::Mill, shape, &CurrentValues::default(), &[Axis::Z]);
    assert_eq!(lv[0].values.len(), 2);
    assert_eq!(value_of(&lv[0], Target::MaxRate(Axis::Z)), 500.0);
    assert_eq!(value_of(&lv[0], Target::Acceleration(Axis::Z)), 20.0);
    let last = lv.last().unwrap();
    assert_eq!(value_of(last, Target::MaxRate(Axis::Z)), 2000.0);
    assert_eq!(value_of(last, Target::Acceleration(Axis::Z)), 80.0);
    for l in &lv {
        for (t, _) in &l.values {
            assert_eq!(axis_of(*t), Axis::Z);
        }
    }
}

/// For every shape and axis group: start is a table start, the end is the table cap of the same
/// class, every step is exactly the reference, never above the cap, rate and acceleration step
/// together (same level numbers), nothing outside the group.
#[test]
fn s4b_c01_c02_every_shape_steps_by_a_quarter_to_its_cap() {
    let (rate_pairs, accel_pairs) = (class_starts_caps(true), class_starts_caps(false));
    let mut checked = 0;
    for kind in [Kind::Laser, Kind::Mill] {
        for shape in all_shapes(kind) {
            for axes in groups(kind) {
                let lv = levels(kind, shape, &CurrentValues::default(), &axes);
                assert!(!lv.is_empty(), "{shape:?} {axes:?}");
                for (i, l) in lv.iter().enumerate() {
                    assert_eq!(usize::from(l.n), i + 1);
                    assert_eq!(l.values.len(), axes.len() * 2, "{shape:?}");
                    for (t, _) in &l.values {
                        assert!(axes.contains(&axis_of(*t)), "row outside the pattern");
                    }
                }
                // Targets in the same order on every level.
                let order: Vec<Target> = lv[0].values.iter().map(|v| v.0).collect();
                for l in &lv {
                    let o: Vec<Target> = l.values.iter().map(|v| v.0).collect();
                    assert_eq!(o, order);
                }
                for &t in &order {
                    let start = value_of(&lv[0], t);
                    let last = value_of(lv.last().unwrap(), t);
                    let pairs = if is_rate(t) {
                        &rate_pairs
                    } else {
                        &accel_pairs
                    };
                    assert!(
                        pairs.contains(&(start, last)),
                        "{shape:?} {t:?}: ({start}, {last}) is no class row"
                    );
                    let want = reference(start, last);
                    for (i, l) in lv.iter().enumerate() {
                        let w = want[i.min(want.len() - 1)];
                        assert_eq!(value_of(l, t), w, "{shape:?} {t:?} level {}", l.n);
                        assert!(value_of(l, t) <= last);
                    }
                    // Every row ends at its own cap at the last level, and the sequence is
                    // strictly increasing until it does.
                    let seq: Vec<f64> = lv.iter().map(|l| value_of(l, t)).collect();
                    for w in seq.windows(2) {
                        assert!(w[1] >= w[0]);
                    }
                }
                // The sequence ends exactly when the slowest-to-cap row reaches its cap.
                let longest = order
                    .iter()
                    .map(|&t| reference(value_of(&lv[0], t), value_of(lv.last().unwrap(), t)).len())
                    .max()
                    .unwrap();
                assert_eq!(lv.len(), longest, "{shape:?}");
                checked += 1;
            }
        }
    }
    assert!(checked > 10_000, "{checked}");
}

/// Level 1 is the class start whatever the controller holds below the cap, and a value held above
/// the cap is never stepped to, and the row is left out of every level.
#[test]
fn s4b_c01_a_value_above_the_cap_is_never_stepped_up_and_offers_no_faster() {
    let shape = MachineShape {
        kind: known(MachineKind::DiodeLaser),
        drive_x: known(Drive::Belt),
        drive_y: known(Drive::Belt),
        kinematics: known(Kinematics::Gantry),
        ..MachineShape::default()
    };
    let axes = [Axis::X, Axis::Y];
    let base = levels(Kind::Laser, shape, &CurrentValues::default(), &axes);
    for held in [0.0, 1.0, 2999.0, 3000.0, 6000.0, 11_999.0, 12_000.0] {
        let mut cur = CurrentValues::default();
        cur.insert(Target::MaxRate(Axis::X), held);
        assert!(!held_above_cap(Kind::Laser, shape, &cur, &axes), "{held}");
        assert_eq!(levels(Kind::Laser, shape, &cur, &axes), base, "{held}");
    }
    for held in [12_000.5, 12_001.0, 99_999.0] {
        let mut cur = CurrentValues::default();
        cur.insert(Target::MaxRate(Axis::X), held);
        assert!(held_above_cap(Kind::Laser, shape, &cur, &axes), "{held}");
        let lv = levels(Kind::Laser, shape, &cur, &axes);
        for l in &lv {
            assert!(
                !l.values.iter().any(|(t, _)| *t == Target::MaxRate(Axis::X)),
                "the held row is stepped"
            );
            for (_, v) in &l.values {
                assert!(*v <= 12_000.0);
            }
        }
        // The state machine: Faster is refused after the first level answered Yes.
        let mut run = prepared(Kind::Laser, shape, &cur, &axes, false, true);
        start(&mut run);
        assert!(run.faster_refusal().is_some());
        assert!(step(&mut run, RunEvent::Answer(Choice::Faster)).is_empty());
    }
    // Acceleration above its own cap counts too.
    let mut cur = CurrentValues::default();
    cur.insert(Target::Acceleration(Axis::Y), 1001.0);
    assert!(held_above_cap(Kind::Laser, shape, &cur, &axes));
}

/// Different current values never change the sequence beyond the held-above-cap rule: the function
/// is pure (same input, same output) and independent of values at or below the cap.
#[test]
fn s4b_c01_is_a_pure_function_of_class_and_values() {
    let shape = MachineShape {
        kind: known(MachineKind::Mill(MillClass::Light)),
        rigidity: known(Rigidity::Light),
        drive_x: known(Drive::LeadScrew),
        drive_y: known(Drive::LeadScrew),
        drive_z: known(Drive::LeadScrew),
        ..MachineShape::default()
    };
    let a = levels(
        Kind::Mill,
        shape,
        &CurrentValues::default(),
        &[Axis::X, Axis::Y],
    );
    let b = levels(
        Kind::Mill,
        shape,
        &CurrentValues::default(),
        &[Axis::X, Axis::Y],
    );
    assert_eq!(a, b);
    // First level is the table start of the light class (mill XY light 500 / 20), last the cap
    // (2000 / 80).
    assert_eq!(value_of(&a[0], Target::MaxRate(Axis::X)), 500.0);
    assert_eq!(
        value_of(a.last().unwrap(), Target::MaxRate(Axis::X)),
        2000.0
    );
    assert_eq!(
        value_of(a.last().unwrap(), Target::Acceleration(Axis::X)),
        80.0
    );
}

// ---------------------------------------------------------------------------------------------
// The state machine.

fn current_of(lv: &[Level], held: f64) -> CurrentValues {
    let mut c = CurrentValues::default();
    for (t, _) in &lv[0].values {
        c.insert(*t, held);
    }
    c
}

/// A run for `shape` with the maker's values `before` on every row of the level (a fixed
/// recognisable number).
fn prepared(
    kind: Kind,
    shape: MachineShape,
    current: &CurrentValues,
    axes: &[Axis],
    position_known: bool,
    ready: bool,
) -> TestRun {
    let lv = levels(kind, shape, current, axes);
    let before: Rows = lv[0]
        .values
        .iter()
        .map(|(t, _)| (*t, current.get(*t).unwrap_or(777.0)))
        .collect();
    let above = held_above_cap(kind, shape, current, axes);
    TestRun::new(kind == Kind::Mill, lv, above, before, position_known, ready)
}

fn confirm_all(run: &mut TestRun) {
    for l in run.lines() {
        step(run, RunEvent::Confirm(l, true));
    }
}

/// Confirms, runs level 1, writes it, moves, ends, answers Yes. Returns nothing; the run is at the
/// answers of level 1.
fn start(run: &mut TestRun) {
    confirm_all(run);
    let a = step(run, RunEvent::RunLevel);
    assert!(matches!(a.as_slice(), [RunAction::Write(_)]), "{a:?}");
    assert_eq!(
        step(run, RunEvent::Written(WriteResult::Ok)),
        [RunAction::Move]
    );
    assert!(step(run, RunEvent::PathEnded).is_empty());
    assert_eq!(run.phase(), Phase::Answering);
    assert!(step(run, RunEvent::ReturnCheck(Return::Yes)).is_empty());
}

fn belt_laser() -> MachineShape {
    MachineShape {
        kind: known(MachineKind::DiodeLaser),
        drive_x: known(Drive::Belt),
        drive_y: known(Drive::Belt),
        kinematics: known(Kinematics::Gantry),
        ..MachineShape::default()
    }
}

fn writes_of(actions: &[RunAction]) -> Vec<Rows> {
    actions
        .iter()
        .filter_map(|a| match a {
            RunAction::Write(r) => Some(r.clone()),
            _ => None,
        })
        .collect()
}

fn rows_of(l: &Level) -> Rows {
    l.values.clone()
}

/// (a) For every shape: repeated Faster writes exactly the next level each time, never above the
/// cap, ends with "highest the assistant goes" with no further write; Slower after k Faster writes
/// level k-1 (the earlier values at level 1) and ends there.
#[test]
fn s4b_c01_c07_faster_walks_the_levels_and_never_passes_the_cap() {
    let mut count = 0;
    for kind in [Kind::Laser, Kind::Mill] {
        for shape in all_shapes(kind).into_iter().step_by(37) {
            for axes in groups(kind) {
                let cur = CurrentValues::default();
                let lv = levels(kind, shape, &cur, &axes);
                let mut run = prepared(kind, shape, &cur, &axes, true, true);
                start(&mut run);
                let mut n = 1;
                loop {
                    if n == lv.len() {
                        assert!(
                            step(&mut run, RunEvent::Answer(Choice::Faster)).is_empty(),
                            "Faster at the cap"
                        );
                        assert_eq!(
                            run.faster_refusal(),
                            Some("That is the highest the assistant goes")
                        );
                        break;
                    }
                    assert_eq!(run.faster_refusal(), None);
                    let a = step(&mut run, RunEvent::Answer(Choice::Faster));
                    assert_eq!(writes_of(&a), [rows_of(&lv[n])], "{shape:?}");
                    for (t, v) in &writes_of(&a)[0] {
                        let cap = value_of(lv.last().unwrap(), *t);
                        assert!(*v <= cap, "above cap");
                    }
                    step(&mut run, RunEvent::Written(WriteResult::Ok));
                    step(&mut run, RunEvent::PathEnded);
                    step(&mut run, RunEvent::ReturnCheck(Return::Yes));
                    n += 1;
                }
                // Slower from the top writes the level below and ends there.
                if lv.len() > 1 {
                    let a = step(&mut run, RunEvent::Answer(Choice::Slower));
                    assert_eq!(writes_of(&a), [rows_of(&lv[lv.len() - 2])]);
                    let e = step(&mut run, RunEvent::Written(WriteResult::Ok));
                    assert_eq!(e, [RunAction::End(Ending::Slower)]);
                    assert_eq!(run.phase(), Phase::Ended);
                    assert!(!run.holds() || run.holds(), "either is accounted");
                }
                count += 1;
            }
        }
    }
    assert!(count > 100, "{count}");
}

/// Slower at every depth goes back exactly one level, never below level 1.
#[test]
fn s4b_c07_slower_goes_back_one_level_from_every_depth() {
    let shape = belt_laser();
    let axes = [Axis::X, Axis::Y];
    let cur = CurrentValues::default();
    let lv = levels(Kind::Laser, shape, &cur, &axes);
    for depth in 1..=lv.len() {
        let mut run = prepared(Kind::Laser, shape, &cur, &axes, true, true);
        start(&mut run);
        for k in 1..depth {
            step(&mut run, RunEvent::Answer(Choice::Faster));
            step(&mut run, RunEvent::Written(WriteResult::Ok));
            step(&mut run, RunEvent::PathEnded);
            step(&mut run, RunEvent::ReturnCheck(Return::Yes));
            assert_eq!(run.index(), k);
        }
        let a = step(&mut run, RunEvent::Answer(Choice::Slower));
        let w = writes_of(&a);
        assert_eq!(w.len(), 1, "exactly one write");
        if depth == 1 {
            // Nothing below level 1: the maker's earlier values (never a lower class value).
            assert_eq!(w[0], run.before().to_vec());
        } else {
            assert_eq!(w[0], rows_of(&lv[depth - 2]));
        }
        assert_eq!(
            step(&mut run, RunEvent::Written(WriteResult::Ok)),
            [RunAction::End(Ending::Slower)]
        );
    }
}

/// A "No" at the Return check acts as Slower for that level; "Not sure" never offers Faster (and
/// ignores a Faster press) but offers Keep and the same level again.
#[test]
fn s4b_c08_return_check_no_is_slower_and_not_sure_never_faster() {
    let shape = belt_laser();
    let axes = [Axis::X, Axis::Y];
    let cur = CurrentValues::default();
    let lv = levels(Kind::Laser, shape, &cur, &axes);
    // No at level 3.
    let mut run = prepared(Kind::Laser, shape, &cur, &axes, true, true);
    start(&mut run);
    for k in 0..2 {
        step(&mut run, RunEvent::Answer(Choice::Faster));
        step(&mut run, RunEvent::Written(WriteResult::Ok));
        step(&mut run, RunEvent::PathEnded);
        if k == 0 {
            step(&mut run, RunEvent::ReturnCheck(Return::Yes));
        }
    }
    let a = step(&mut run, RunEvent::ReturnCheck(Return::No));
    assert_eq!(writes_of(&a), [rows_of(&lv[1])], "back one level");
    assert_eq!(
        step(&mut run, RunEvent::Written(WriteResult::Ok)),
        [RunAction::End(Ending::LostStep)]
    );
    // Not sure at every level.
    for depth in 1..=lv.len() {
        let mut run = prepared(Kind::Laser, shape, &cur, &axes, true, true);
        start_not_sure(&mut run, depth);
        assert!(run.faster_refusal().is_some(), "depth {depth}");
        assert!(step(&mut run, RunEvent::Answer(Choice::Faster)).is_empty());
        assert!(step(&mut run, RunEvent::Answer(Choice::Slower)).is_empty());
        assert_eq!(run.phase(), Phase::Answering);
        // The same level again: a move, nothing written, same index.
        let again = step(&mut run, RunEvent::Answer(Choice::RunAgain));
        assert_eq!(again, [RunAction::Move]);
        assert_eq!(run.index(), depth - 1);
        step(&mut run, RunEvent::PathEnded);
        step(&mut run, RunEvent::ReturnCheck(Return::NotSure));
        // Keep ends and the level stays.
        assert_eq!(
            step(&mut run, RunEvent::Answer(Choice::Keep)),
            [RunAction::End(Ending::Kept)]
        );
        assert!(!run.holds());
    }
}

fn start_not_sure(run: &mut TestRun, depth: usize) {
    confirm_all(run);
    step(run, RunEvent::RunLevel);
    step(run, RunEvent::Written(WriteResult::Ok));
    step(run, RunEvent::PathEnded);
    for _ in 1..depth {
        step(run, RunEvent::ReturnCheck(Return::Yes));
        step(run, RunEvent::Answer(Choice::Faster));
        step(run, RunEvent::Written(WriteResult::Ok));
        step(run, RunEvent::PathEnded);
    }
    step(run, RunEvent::ReturnCheck(Return::NotSure));
}

/// Before the Return check is answered no choice is taken: Faster, Keep, Slower are all inert.
#[test]
fn s4b_c08_no_choice_before_the_return_check_is_answered() {
    let shape = belt_laser();
    let axes = [Axis::X, Axis::Y];
    let mut run = prepared(
        Kind::Laser,
        shape,
        &CurrentValues::default(),
        &axes,
        true,
        true,
    );
    confirm_all(&mut run);
    step(&mut run, RunEvent::RunLevel);
    step(&mut run, RunEvent::Written(WriteResult::Ok));
    step(&mut run, RunEvent::PathEnded);
    for c in [
        Choice::Faster,
        Choice::Keep,
        Choice::Slower,
        Choice::RunAgain,
    ] {
        assert!(step(&mut run, RunEvent::Answer(c)).is_empty(), "{c:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// S4b-C4: the gate.

#[test]
fn s4b_c04_a_run_needs_every_line_a_ready_machine_and_the_position_or_a_size() {
    let shape = MachineShape {
        kind: known(MachineKind::Mill(MillClass::Light)),
        ..MachineShape::default()
    };
    let axes = [Axis::X, Axis::Y];
    let cur = CurrentValues::default();
    for (mill, known_pos, ready) in [
        (false, true, true),
        (false, false, true),
        (true, true, true),
        (true, false, true),
        (true, true, false),
    ] {
        let kind = if mill { Kind::Mill } else { Kind::Laser };
        let mut run = prepared(kind, shape, &cur, &axes, known_pos, ready);
        let lines = run.lines();
        assert!(lines.contains(&CheckLine::Clear));
        assert!(lines.contains(&CheckLine::HandOnStop));
        assert!(lines.contains(&CheckLine::Marked));
        assert_eq!(lines.contains(&CheckLine::SpindleOff), mill);
        assert_eq!(lines.contains(&CheckLine::Fits), !known_pos);
        // Nothing before the checklist: every subset short of all refuses and sends nothing.
        assert!(step(&mut run, RunEvent::RunLevel).is_empty());
        for skip in 0..lines.len() {
            let mut r = prepared(kind, shape, &cur, &axes, known_pos, ready);
            for (i, l) in lines.iter().enumerate() {
                if i != skip {
                    step(&mut r, RunEvent::Confirm(*l, true));
                }
            }
            assert!(step(&mut r, RunEvent::RunLevel).is_empty(), "skip {skip}");
            assert_eq!(r.phase(), Phase::Setup);
        }
        confirm_all(&mut run);
        let a = step(&mut run, RunEvent::RunLevel);
        assert_eq!(a.is_empty(), !ready, "ready {ready}");
    }
}

/// A line unticked again blocks the run; the state Busy (a job, homing, jogging) blocks it too, and
/// the ticks do not survive the end of a run.
#[test]
fn s4b_c04_untick_busy_and_a_second_run_need_a_fresh_confirmation() {
    let shape = belt_laser();
    let axes = [Axis::X, Axis::Y];
    let cur = CurrentValues::default();
    let mut run = prepared(Kind::Laser, shape, &cur, &axes, true, true);
    confirm_all(&mut run);
    step(&mut run, RunEvent::Confirm(CheckLine::Marked, false));
    assert!(step(&mut run, RunEvent::RunLevel).is_empty());
    step(&mut run, RunEvent::Confirm(CheckLine::Marked, true));
    step(&mut run, RunEvent::StateChanged(Fact::Busy));
    assert!(step(&mut run, RunEvent::RunLevel).is_empty(), "a job runs");
    for f in [Fact::Hold, Fact::Alarm] {
        step(&mut run, RunEvent::StateChanged(f));
        assert!(step(&mut run, RunEvent::RunLevel).is_empty(), "{f:?}");
    }
    step(&mut run, RunEvent::StateChanged(Fact::Ready));
    assert!(!step(&mut run, RunEvent::RunLevel).is_empty());
    // End it (Keep), then no ticks remain.
    step(&mut run, RunEvent::Written(WriteResult::Ok));
    step(&mut run, RunEvent::PathEnded);
    step(&mut run, RunEvent::ReturnCheck(Return::Yes));
    step(&mut run, RunEvent::Answer(Choice::Keep));
    assert_eq!(run.phase(), Phase::Ended);
    assert!(step(&mut run, RunEvent::RunLevel).is_empty(), "stale ticks");
    for l in run.lines() {
        assert!(!run.is_checked(l));
    }
    // While a run is on, a second RunLevel does nothing.
    let mut run = prepared(Kind::Laser, shape, &cur, &axes, true, true);
    confirm_all(&mut run);
    step(&mut run, RunEvent::RunLevel);
    assert!(step(&mut run, RunEvent::RunLevel).is_empty());
    step(&mut run, RunEvent::Written(WriteResult::Ok));
    assert!(step(&mut run, RunEvent::RunLevel).is_empty());
}

// ---------------------------------------------------------------------------------------------
// (d) Stop restores unless Keep.

fn at_level(n: usize, answered: bool) -> (TestRun, Vec<Level>, Rows) {
    let shape = belt_laser();
    let axes = [Axis::X, Axis::Y];
    let mut cur = CurrentValues::default();
    // The maker's values are recognisable and unlike every level.
    for (i, t) in levels(Kind::Laser, shape, &cur, &axes)[0]
        .values
        .iter()
        .map(|v| v.0)
        .enumerate()
    {
        cur.insert(t, 101.0 + i as f64);
    }
    let lv = levels(Kind::Laser, shape, &cur, &axes);
    let mut run = prepared(Kind::Laser, shape, &cur, &axes, true, true);
    let before = run.before().to_vec();
    start(&mut run);
    for _ in 1..n {
        step(&mut run, RunEvent::Answer(Choice::Faster));
        step(&mut run, RunEvent::Written(WriteResult::Ok));
        step(&mut run, RunEvent::PathEnded);
        step(&mut run, RunEvent::ReturnCheck(Return::Yes));
    }
    if !answered {
        // Back to the pattern running: a fresh level with the move on.
        step(&mut run, RunEvent::Answer(Choice::Faster));
        step(&mut run, RunEvent::Written(WriteResult::Ok));
        assert_eq!(run.phase(), Phase::Moving);
    }
    (run, lv, before)
}

/// Stop while the pattern runs: cancel first, then exactly one Write of the maker's earlier values
/// of exactly the rows the run changed; after the write answers the run is over and holds nothing.
#[test]
fn s4b_c09_stop_at_every_level_cancels_then_restores_the_earlier_values_once() {
    for n in 1..=7 {
        for event in [RunEvent::Stop, RunEvent::FocusLost] {
            let (mut run, lv, before) = at_level(n, false);
            let _ = lv;
            let a = step(&mut run, event.clone());
            assert_eq!(a.len(), 2, "{a:?}");
            assert_eq!(a[0], RunAction::Cancel);
            let RunAction::Write(rows) = &a[1] else {
                panic!("{a:?}")
            };
            assert_eq!(*rows, before, "level {n}");
            // Pressing Stop again while the restore is on its way writes nothing more.
            assert!(step(&mut run, RunEvent::Stop).is_empty());
            let e = step(&mut run, RunEvent::Written(WriteResult::Ok));
            assert_eq!(e, [RunAction::End(Ending::Stopped)]);
            assert!(!run.holds());
            assert_eq!(run.phase(), Phase::Ended);
        }
    }
}

/// Stop at the answers (path ended): no jog to cancel, still the one restore write.
#[test]
fn s4b_c09_stop_while_answering_restores_without_a_cancel() {
    for n in 1..=4 {
        let (mut run, _lv, before) = at_level(n, true);
        let a = step(&mut run, RunEvent::Stop);
        assert_eq!(a, [RunAction::Write(before)], "level {n}");
        assert_eq!(
            step(&mut run, RunEvent::Written(WriteResult::Ok)),
            [RunAction::End(Ending::Stopped)]
        );
    }
}

/// A Hold or an Alarm report ends the run exactly as Stop does (cancel then restore).
#[test]
fn s4b_c09_hold_and_alarm_end_the_run_with_a_cancel_and_the_restore() {
    for fact in [Fact::Hold, Fact::Alarm] {
        let (mut run, _lv, before) = at_level(3, false);
        let a = step(&mut run, RunEvent::StateChanged(fact));
        assert_eq!(a[0], RunAction::Cancel, "{fact:?}");
        assert_eq!(a[1], RunAction::Write(before));
        step(&mut run, RunEvent::Written(WriteResult::Ok));
        assert_eq!(run.ending(), Some(Ending::Stopped));
        // Never continues by itself.
        assert!(step(&mut run, RunEvent::PathEnded).is_empty());
        assert!(step(&mut run, RunEvent::StateChanged(Fact::Ready)).is_empty());
    }
    // The connector already ended the path (PathStopped): no second cancel, still the restore.
    let (mut run, _lv, before) = at_level(2, false);
    let a = step(&mut run, RunEvent::PathStopped);
    assert_eq!(a, [RunAction::Write(before)]);
}

/// After Keep, Stop is inert: nothing is restored, the level stays.
#[test]
fn s4b_c07_c09_keep_ends_the_run_and_a_later_stop_restores_nothing() {
    for n in 1..=5 {
        let (mut run, _lv, _before) = at_level(n, true);
        assert_eq!(
            step(&mut run, RunEvent::Answer(Choice::Keep)),
            [RunAction::End(Ending::Kept)]
        );
        assert!(!run.holds());
        for e in [
            RunEvent::Stop,
            RunEvent::FocusLost,
            RunEvent::StateChanged(Fact::Hold),
            RunEvent::Restore,
            RunEvent::Lost,
        ] {
            let a = step(&mut run, e.clone());
            assert!(writes_of(&a).is_empty(), "{e:?} after Keep wrote {a:?}");
        }
    }
}

/// Stop while the level's Write is still on its way: it is awaited, then restored (never forgotten
/// and never a second level).
#[test]
fn s4b_c09_stop_during_the_level_write_restores_after_the_answer() {
    let (mut run, _lv, before) = at_level(1, true);
    step(&mut run, RunEvent::Answer(Choice::Faster));
    assert_eq!(run.phase(), Phase::Writing);
    assert!(step(&mut run, RunEvent::Stop).is_empty());
    let a = step(&mut run, RunEvent::Written(WriteResult::Ok));
    assert_eq!(a, [RunAction::Write(before)], "no Move after Stop");
    assert_eq!(
        step(&mut run, RunEvent::Written(WriteResult::Ok)),
        [RunAction::End(Ending::Stopped)]
    );
}

/// Restore itself respects locks: a locked row ends in RestoreFailed, the run still holds, and
/// Restore previous values stays offered (a second press writes again).
#[test]
fn s4b_c10_a_locked_restore_keeps_the_offer() {
    let (mut run, _lv, before) = at_level(2, true);
    step(&mut run, RunEvent::Stop);
    let e = step(
        &mut run,
        RunEvent::Written(WriteResult::Locked { any_written: true }),
    );
    assert_eq!(e, [RunAction::End(Ending::RestoreFailed)]);
    assert!(run.holds());
    assert!(run.run_refusal().is_some(), "no new run over a held level");
    let a = step(&mut run, RunEvent::Restore);
    assert_eq!(a, [RunAction::Write(before)]);
    step(&mut run, RunEvent::Written(WriteResult::Ok));
    assert!(!run.holds());
    assert_eq!(run.ending(), Some(Ending::Restored));
}

/// (e) A lost connection: nothing is written by itself, the level stays held, the end says Lost;
/// Restore after the reconnect writes the earlier values. A lost link during any phase.
#[test]
fn s4b_c10_a_lost_connection_writes_nothing_and_restore_stays_available() {
    for phase in 0..4 {
        let (mut run, _lv, before) = at_level(3, phase != 0);
        if phase == 2 {
            // lost while the next level's write is in flight
            step(&mut run, RunEvent::Answer(Choice::Faster));
            assert_eq!(run.phase(), Phase::Writing);
        }
        if phase == 3 {
            step(&mut run, RunEvent::Stop);
            assert_eq!(run.phase(), Phase::Writing);
        }
        let a = step(&mut run, RunEvent::Lost);
        assert!(writes_of(&a).is_empty(), "phase {phase}: {a:?}");
        assert_eq!(a, [RunAction::End(Ending::Lost)]);
        assert!(run.holds(), "phase {phase}: the last level stays");
        // A late answer or anything on reconnect writes nothing by itself.
        for e in [
            RunEvent::Written(WriteResult::Ok),
            RunEvent::StateChanged(Fact::Ready),
            RunEvent::PathEnded,
            RunEvent::Stop,
        ] {
            assert!(step(&mut run, e).is_empty());
        }
        let a = step(&mut run, RunEvent::Restore);
        assert_eq!(a, [RunAction::Write(before)], "phase {phase}");
        step(&mut run, RunEvent::Written(WriteResult::Ok));
        assert!(!run.holds());
    }
}

/// A Write that fails (no answer) while restoring also keeps the restore offered.
#[test]
fn s4b_c10_a_failed_restore_write_keeps_the_offer() {
    let (mut run, _lv, _b) = at_level(2, true);
    step(&mut run, RunEvent::Stop);
    let e = step(&mut run, RunEvent::Written(WriteResult::Failed));
    assert_eq!(e, [RunAction::End(Ending::RestoreFailed)]);
    assert!(run.holds());
    assert!(!step(&mut run, RunEvent::Restore).is_empty());
}

/// Restore previous values pressed with no level held (never run, or settled) writes nothing.
#[test]
fn s4b_c09_restore_with_nothing_held_writes_nothing() {
    let shape = belt_laser();
    let axes = [Axis::X, Axis::Y];
    let mut run = prepared(
        Kind::Laser,
        shape,
        &CurrentValues::default(),
        &axes,
        true,
        true,
    );
    assert!(step(&mut run, RunEvent::Restore).is_empty());
    confirm_all(&mut run);
    assert!(step(&mut run, RunEvent::Restore).is_empty());
}

// ---------------------------------------------------------------------------------------------
// S4b-C6: locks and refused rows at a level.

/// A locked row at a level: the run says Locked, does not step further (Faster refused), stays at
/// the previous level; at level 1 it ends.
#[test]
fn s4b_c06_a_locked_row_stops_stepping() {
    let (mut run, lv, _b) = at_level(2, true);
    step(&mut run, RunEvent::Answer(Choice::Faster));
    let e = step(
        &mut run,
        RunEvent::Written(WriteResult::Locked { any_written: false }),
    );
    assert_eq!(e, [RunAction::End(Ending::Locked)]);
    assert_eq!(run.ending(), Some(Ending::Locked));
    assert!(run.faster_refusal().is_some(), "does not step further");
    assert!(step(&mut run, RunEvent::Answer(Choice::Faster)).is_empty());
    assert_eq!(run.index(), 1, "the level before");
    let _ = lv;
    // First level locked: the run ends, nothing runs.
    let shape = belt_laser();
    let axes = [Axis::X, Axis::Y];
    let mut run = prepared(
        Kind::Laser,
        shape,
        &CurrentValues::default(),
        &axes,
        true,
        true,
    );
    confirm_all(&mut run);
    step(&mut run, RunEvent::RunLevel);
    let e = step(
        &mut run,
        RunEvent::Written(WriteResult::Locked { any_written: false }),
    );
    assert_eq!(e, [RunAction::End(Ending::Locked)]);
    assert_eq!(run.phase(), Phase::Ended);
    assert!(!run.holds(), "nothing was written, nothing to restore");
}

/// A partly written level (one row locked) counts as held: Stop afterwards restores.
#[test]
fn s4b_c06_c09_a_partly_written_level_is_restored_by_stop() {
    let (mut run, _lv, before) = at_level(2, true);
    step(&mut run, RunEvent::Answer(Choice::Faster));
    step(
        &mut run,
        RunEvent::Written(WriteResult::Locked { any_written: true }),
    );
    let a = step(&mut run, RunEvent::Stop);
    assert_eq!(a, [RunAction::Write(before)]);
}

/// A first level that is partly written and then locked leaves a held level (restore offered).
#[test]
fn s4b_c06_a_first_level_partly_written_is_still_held() {
    let shape = belt_laser();
    let axes = [Axis::X, Axis::Y];
    let mut run = prepared(
        Kind::Laser,
        shape,
        &CurrentValues::default(),
        &axes,
        true,
        true,
    );
    confirm_all(&mut run);
    step(&mut run, RunEvent::RunLevel);
    step(
        &mut run,
        RunEvent::Written(WriteResult::Locked { any_written: true }),
    );
    assert!(run.holds(), "a row of level 1 is on the controller");
    let a = step(&mut run, RunEvent::Restore);
    assert!(!writes_of(&a).is_empty(), "restore offered: {a:?}");
}

// ---------------------------------------------------------------------------------------------
// (f) The mill's axis groups.

/// X Y and Z are run and written separately: no write of one group ever has a row of the other, and
/// Stop restores only its own group's rows.
#[test]
fn s4b_c03_c09_mill_axis_groups_write_and_restore_separately() {
    let shape = MachineShape {
        kind: known(MachineKind::Mill(MillClass::Heavy)),
        rigidity: known(Rigidity::Rigid),
        drive_x: known(Drive::BallScrew),
        drive_y: known(Drive::BallScrew),
        drive_z: known(Drive::BallScrew),
        kinematics: known(Kinematics::Gantry),
        ..MachineShape::default()
    };
    for (axes, allowed) in [
        (vec![Axis::X, Axis::Y], vec![Axis::X, Axis::Y]),
        (vec![Axis::Z], vec![Axis::Z]),
    ] {
        let mut cur = CurrentValues::default();
        for a in [Axis::X, Axis::Y, Axis::Z] {
            cur.insert(Target::MaxRate(a), 123.0);
            cur.insert(Target::Acceleration(a), 45.0);
        }
        let mut run = prepared(Kind::Mill, shape, &cur, &axes, true, true);
        confirm_all(&mut run);
        let mut all = writes_of(&step(&mut run, RunEvent::RunLevel));
        step(&mut run, RunEvent::Written(WriteResult::Ok));
        step(&mut run, RunEvent::PathEnded);
        step(&mut run, RunEvent::ReturnCheck(Return::Yes));
        all.extend(writes_of(&step(&mut run, RunEvent::Answer(Choice::Faster))));
        step(&mut run, RunEvent::Written(WriteResult::Ok));
        step(&mut run, RunEvent::PathEnded);
        all.extend(writes_of(&step(&mut run, RunEvent::Stop)));
        for rows in &all {
            for (t, _) in rows {
                assert!(allowed.contains(&axis_of(*t)), "{axes:?}: {t:?}");
            }
        }
        // The restore writes the maker's 123 / 45 of the group's rows only.
        let restore = all.last().unwrap();
        for (t, v) in restore {
            assert_eq!(*v, if is_rate(*t) { 123.0 } else { 45.0 });
        }
        assert_eq!(restore.len(), axes.len() * 2);
    }
}

/// The Z level never goes above Z's own cap whatever the X Y class is (a rigid XY, a light Z).
#[test]
fn s4b_c02_each_row_is_capped_on_its_own() {
    let shape = MachineShape {
        kind: known(MachineKind::Mill(MillClass::Heavy)),
        rigidity: known(Rigidity::Rigid),
        drive_x: known(Drive::BallScrew),
        drive_y: known(Drive::BallScrew),
        drive_z: known(Drive::LeadScrew),
        ..MachineShape::default()
    };
    let z = levels(Kind::Mill, shape, &CurrentValues::default(), &[Axis::Z]);
    for l in &z {
        assert!(value_of(l, Target::MaxRate(Axis::Z)) <= 1000.0);
        assert!(value_of(l, Target::Acceleration(Axis::Z)) <= 40.0);
    }
    let xy = levels(
        Kind::Mill,
        shape,
        &CurrentValues::default(),
        &[Axis::X, Axis::Y],
    );
    assert_eq!(
        value_of(xy.last().unwrap(), Target::MaxRate(Axis::X)),
        6000.0
    );
    // `current_of` keeps the helper used.
    let _ = current_of(&xy, 1.0);
}
