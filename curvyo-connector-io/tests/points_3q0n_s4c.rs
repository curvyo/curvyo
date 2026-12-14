//! `specs/3q0n` slice 4c against the virtual GRBL with its recording: the bytes of every points
//! operation, Zero on the active system after a `$G` read, and the legs of Go to as `$J=` lines
//! with their cancel (S4c-C1 to C5, C7 to C12, C16, S4-C10). Time is stepped, never the wall
//! clock.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use std::time::Duration;

use common::grbl_bench::Bench;
use common::grbl_sim::SimConfig;
use curvyo_connector_core::{
    AxesPick, ControllerCommand, ErrorCode, Event, Feed, GoTarget, Head, Message, Millimetres,
    Peer, PointKey, PointSet, PointsTable, State, WriteOutcome, ZeroAxes, go_legs, lower_leg,
};
use curvyo_connector_io::controller::Controller;

const CANCEL: u8 = 0x85;

fn config() -> SimConfig {
    SimConfig {
        mpos_reports: true,
        ..SimConfig::default()
    }
}

fn tick(bench: &mut Bench) {
    bench.step();
    bench.apply(Event::Clock(bench.at));
}

fn run(bench: &mut Bench, time: Duration) {
    let end = bench.at + time;
    while bench.at < end {
        tick(bench);
    }
}

fn until(bench: &mut Bench, done: impl Fn(&Bench) -> bool, max: usize) -> bool {
    for _ in 0..max {
        if done(bench) {
            return true;
        }
        tick(bench);
    }
    done(bench)
}

fn cmd(bench: &mut Bench, command: &ControllerCommand) {
    let events = bench.ctrl.command(command, None, bench.at);
    for event in events {
        bench.apply(event);
    }
}

/// A connected bench whose head stands at machine `at` with the first system's offset `wco`.
fn standing(config: SimConfig, at: [f64; 3], wco: [f64; 3]) -> Bench {
    let mut bench = Bench::new(config);
    bench.sim.set_setting(132, "60.000");
    assert!(bench.run_until(|b| b.state() != State::NoController, 1_000));
    bench.sim.config.wco = wco;
    bench.sim.pos = at;
    bench.sim.planned = at;
    // A report with the offset and the position must reach the machine before a path.
    assert!(until(&mut bench, Bench::machine_knows_position, 600));
    bench
}

/// The table of a read, after its two answers.
fn read(bench: &mut Bench) -> PointsTable {
    bench.points.clear();
    cmd(bench, &ControllerCommand::ReadPoints);
    assert!(until(bench, |b| !b.points.is_empty(), 600), "no answer");
    match bench.points.remove(0) {
        Event::PointsRead(table) => table,
        other => panic!("{other:?}"),
    }
}

fn lines_after(bench: &Bench, mark: usize) -> Vec<String> {
    bench.sim.lines[mark..].to_vec()
}

fn errors(bench: &mut Bench, message: Message) -> Vec<Message> {
    bench.apply(Event::Clock(bench.at));
    let out = bench.machine.handle(Event::Message(message, Peer::host()));
    let errors = out
        .messages
        .iter()
        .filter(|m| matches!(m, Message::Error { .. }))
        .cloned()
        .collect();
    for command in out.commands {
        let events = bench.ctrl.command(&command, None, bench.at);
        for event in events {
            bench.apply(event);
        }
    }
    errors
}

fn mm(v: f64) -> Millimetres {
    Millimetres(v)
}

#[test]
fn s4c_c01_c02_a_read_sends_hash_then_gcode_state_and_nothing_without_a_trigger() {
    let mut bench = standing(config(), [0.0; 3], [-100.0, -50.0, -20.0]);
    bench.sim.systems[1] = [-200.0, -80.0, -30.0];
    bench.sim.g28 = [-5.0, -6.0, -2.0];
    // No trigger: nothing reads the points however long it stands.
    run(&mut bench, Duration::from_secs(3));
    assert!(
        bench
            .sim
            .lines
            .iter()
            .all(|l| l != "$#" && l != "$G" && !l.starts_with("G10")),
        "{:?}",
        bench.sim.lines
    );
    let mark = bench.sim.lines.len();
    let table = read(&mut bench);
    assert_eq!(lines_after(&bench, mark), ["$#", "$G"]);
    assert_eq!(table.row(PointKey::G54), Some([-100.0, -50.0, -20.0]));
    assert_eq!(table.row(PointKey::G55), Some([-200.0, -80.0, -30.0]));
    assert_eq!(table.row(PointKey::G28), Some([-5.0, -6.0, -2.0]));
    assert_eq!(table.active, Some(PointKey::G54));
    assert_eq!(table.homing, Some(false));
    // A job running is no moment to read: the machine refuses before the controller is asked.
    let mut busy = Bench::connected(config());
    busy.start(&"G1 X-5 Y-5 F100 S100\n".repeat(60));
    run(&mut busy, Duration::from_millis(200));
    assert_eq!(busy.state(), State::Running);
    assert!(busy.machine.points_read_refusal().is_some());
}

#[test]
fn s4c_c03_set_from_here_sends_exactly_g28_1_and_g30_1_then_reads_again() {
    let mut bench = standing(config(), [-5.0, -6.0, -1.0], [0.0; 3]);
    for (key, word) in [(PointKey::G28, "G28.1"), (PointKey::G30, "G30.1")] {
        let mark = bench.sim.lines.len();
        bench.points.clear();
        cmd(
            &mut bench,
            &ControllerCommand::SetPoint {
                key,
                how: PointSet::Here {
                    axes: AxesPick::ALL,
                },
            },
        );
        assert!(until(&mut bench, |b| !b.points.is_empty(), 600));
        assert_eq!(lines_after(&bench, mark), [word, "$#", "$G"]);
        let Event::PointsDone {
            outcome, points, ..
        } = bench.points.remove(0)
        else {
            panic!("not done");
        };
        assert_eq!(outcome, WriteOutcome::Written);
        assert_eq!(points.row(key), Some([-5.0, -6.0, -1.0]));
    }
    // A typed value for a stored position is no line at all.
    let mark = bench.sim.lines.len();
    cmd(
        &mut bench,
        &ControllerCommand::SetPoint {
            key: PointKey::G28,
            how: PointSet::Values {
                x: Some(mm(1.0)),
                y: None,
                z: None,
            },
        },
    );
    assert!(matches!(
        bench.points.last(),
        Some(Event::PointsDone {
            outcome: WriteOutcome::Refused { .. },
            ..
        })
    ));
    assert_eq!(bench.sim.lines.len(), mark, "zero bytes");
}

#[test]
fn s4c_c04_the_work_zero_lines_are_exact() {
    let mut bench = standing(config(), [-30.0, -40.0, -5.0], [0.0; 3]);
    let cases = [
        (
            PointKey::G55,
            PointSet::Here { axes: AxesPick::XY },
            "G10 L20 P2 X0 Y0",
        ),
        (
            PointKey::G56,
            PointSet::Values {
                x: Some(mm(12.5)),
                y: None,
                z: Some(mm(-3.0)),
            },
            "G10 L20 P3 X12.5 Z-3",
        ),
        (PointKey::G57, PointSet::Activate, "G57"),
        (
            PointKey::G92,
            PointSet::Here {
                axes: AxesPick {
                    x: true,
                    y: false,
                    z: false,
                },
            },
            "G92 X0",
        ),
        (PointKey::G92, PointSet::Clear, "G92.1"),
    ];
    for (key, how, line) in cases {
        let mark = bench.sim.lines.len();
        bench.points.clear();
        cmd(&mut bench, &ControllerCommand::SetPoint { key, how });
        assert!(until(&mut bench, |b| !b.points.is_empty(), 600));
        // A write on a work zero reads `$G` first (S4c-C16, S16-C8); the others do not.
        let on_zero = key.system().is_some() && how != PointSet::Activate;
        let mut want = if on_zero { vec!["$G"] } else { Vec::new() };
        want.extend([line, "$#", "$G"]);
        assert_eq!(lines_after(&bench, mark), want, "{key}");
    }
    // The work zero at the head's place: G55 (P2) now reads the head at X0 Y0 in work terms.
    let table = read(&mut bench);
    assert_eq!(table.row(PointKey::G55), Some([-30.0, -40.0, 0.0]));
    assert_eq!(table.row(PointKey::G56), Some([-42.5, 0.0, -2.0]));
    assert_eq!(
        table.active,
        Some(PointKey::G57),
        "Make active switched the system"
    );
    assert_eq!(
        table.row(PointKey::G92),
        Some([0.0; 3]),
        "Clear dropped G92"
    );
}

#[test]
fn s4c_c16_s4_c10_zero_reads_g_first_and_writes_the_active_system_with_the_old_bytes_on_g54() {
    let mut bench = standing(config(), [-30.0, -40.0, -5.0], [0.0; 3]);
    // S4-C10: G54 active, so the line is the one slice 4 wrote; `$G` precedes it.
    for (axes, line) in [
        (ZeroAxes::Xy, "G10 L20 P1 X0 Y0"),
        (ZeroAxes::Z, "G10 L20 P1 Z0"),
    ] {
        let mark = bench.sim.lines.len();
        let refused = errors(&mut bench, Message::SetZero { axes });
        assert!(refused.is_empty(), "{refused:?}");
        run(&mut bench, Duration::from_millis(300));
        assert_eq!(lines_after(&bench, mark), ["$G", line]);
    }
    // Another system is active: the line names it.
    bench.app(Message::SetZero { axes: ZeroAxes::Z });
    run(&mut bench, Duration::from_millis(300));
    bench.sim.systems[0] = bench.sim.config.wco;
    cmd(
        &mut bench,
        &ControllerCommand::SetPoint {
            key: PointKey::G56,
            how: PointSet::Activate,
        },
    );
    run(&mut bench, Duration::from_millis(300));
    let mark = bench.sim.lines.len();
    bench.app(Message::SetZero { axes: ZeroAxes::Xy });
    run(&mut bench, Duration::from_millis(300));
    assert_eq!(lines_after(&bench, mark), ["$G", "G10 L20 P3 X0 Y0"]);
}

#[test]
fn s4c_c16_without_a_gcode_state_answer_no_g10_goes_out_and_the_cause_is_named() {
    let mut bench = standing(config(), [-30.0, -40.0, -5.0], [0.0; 3]);
    bench.sim.no_gcode_state = true;
    let mark = bench.sim.lines.len();
    bench.app(Message::SetZero { axes: ZeroAxes::Xy });
    run(&mut bench, Duration::from_millis(500));
    assert_eq!(lines_after(&bench, mark), ["$G"], "no G10");
    assert!(
        bench
            .notices
            .iter()
            .any(|n| n.contains("Active system not known")),
        "{:?}",
        bench.notices
    );
    assert_eq!(
        bench.detail().as_deref(),
        Some("Active system not known."),
        "the client's status says why"
    );
    // While a job runs the machine refuses Zero and no `$G` is read.
    let mut busy = Bench::connected(config());
    busy.start(&"G1 X-5 Y-5 F100 S100\n".repeat(60));
    run(&mut busy, Duration::from_millis(200));
    let mark = busy.sim.lines.len();
    let refused = errors(&mut busy, Message::SetZero { axes: ZeroAxes::Z });
    assert!(matches!(
        refused.as_slice(),
        [Message::Error {
            code: ErrorCode::WrongState,
            ..
        }]
    ));
    assert!(busy.sim.lines[mark..].iter().all(|l| l != "$G"));
}

fn mill() -> Head {
    Head::Mill {
        raise_to: mm(10.0),
        top: Some(mm(0.0)),
    }
}

fn path_lines(bench: &Bench, mark: usize) -> Vec<String> {
    bench.sim.lines[mark..]
        .iter()
        .filter(|l| l.starts_with("$J="))
        .cloned()
        .collect()
}

fn cancels(bench: &Bench, from: usize) -> usize {
    let mut count = 0;
    for byte in &bench.sim.log[from..] {
        if *byte == CANCEL {
            count += 1;
        }
    }
    count
}

/// Sends `legs` as a path and keeps it alive until the controller stands.
fn go(bench: &mut Bench, legs: Vec<curvyo_connector_core::Leg>) {
    let refused = errors(bench, Message::MovePath { legs });
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(bench.state(), State::Jogging);
    let mut steps = 0;
    while bench.state() == State::Jogging && steps < 3_000 {
        bench.app(Message::JogKeep);
        tick(bench);
        steps += 1;
    }
    assert_eq!(bench.state(), State::Idle);
}

#[test]
fn s4c_c07_c08_a_mill_raises_moves_and_stops_and_lower_z_is_a_second_press_for_a_point_with_z() {
    let mut bench = standing(config(), [-20.0, -20.0, -30.0], [-100.0, -50.0, -20.0]);
    bench.sim.systems[1] = [-200.0, -80.0, -30.0];
    let table = read(&mut bench);
    let at = [-20.0, -20.0, -30.0];
    let legs = go_legs(GoTarget::Row(PointKey::G55), &table, at, mill(), [None; 3]).unwrap();
    let mark = bench.sim.lines.len();
    go(&mut bench, legs);
    assert_eq!(
        lines_after(&bench, mark)
            .into_iter()
            .filter(|l| !l.is_empty() && l != "M5" && l != "M9")
            .collect::<Vec<_>>(),
        [
            "$J=G90 G53 G21 Z-10.000 F3000",
            "$J=G90 G53 G21 X-200.000 Y-80.000 F3000"
        ],
        "a raise to the Change height (10 above the active zero's Z), then X Y, nothing lowers"
    );
    assert_eq!(&bench.sim.lines[mark..mark + 2], ["M5", "M9"]);
    assert_eq!(bench.sim.pos[2], -10.0);
    assert_eq!((bench.sim.pos[0], bench.sim.pos[1]), (-200.0, -80.0));
    // Lower Z: one Z line to the point's Z; a point without a Z never lowers.
    let own = GoTarget::Own {
        x: mm(-200.0),
        y: mm(-80.0),
        z: Some(mm(-25.0)),
    };
    let leg = lower_leg(own, &table, [-200.0, -80.0, -10.0], [None; 3]).unwrap();
    let mark = bench.sim.lines.len();
    go(&mut bench, vec![leg]);
    assert_eq!(path_lines(&bench, mark), ["$J=G90 G53 G21 Z-25.000 F3000"]);
    assert_eq!(bench.sim.pos[2], -25.0);
    let flat = GoTarget::Own {
        x: mm(-200.0),
        y: mm(-80.0),
        z: None,
    };
    assert!(lower_leg(flat, &table, [-200.0, -80.0, -10.0], [None; 3]).is_err());
}

#[test]
fn s4c_c09_a_laser_sends_one_xy_line_and_never_g28_or_g30_as_a_move() {
    let mut bench = standing(config(), [-20.0, -20.0, -3.0], [-100.0, -50.0, 0.0]);
    let table = read(&mut bench);
    let legs = go_legs(
        GoTarget::Row(PointKey::G54),
        &table,
        [-20.0, -20.0, -3.0],
        Head::Laser,
        [None; 3],
    )
    .unwrap();
    let mark = bench.sim.lines.len();
    go(&mut bench, legs);
    assert_eq!(
        path_lines(&bench, mark),
        ["$J=G90 G53 G21 X-100.000 Y-50.000 F3000"]
    );
    assert_eq!(bench.sim.pos[2], -3.0, "Z untouched");
    assert!(
        bench.sim.lines[mark..]
            .iter()
            .all(|l| !l.starts_with("G28") && !l.starts_with("G30"))
    );
}

#[test]
fn s4c_c10_c12_without_homing_the_path_runs_unchecked_and_homed_a_target_outside_is_refused() {
    // `$22=0`: nothing in Curvyo checks the travel.
    let mut bench = standing(config(), [-20.0, -20.0, 0.0], [0.0; 3]);
    let far = curvyo_connector_core::Leg {
        x: Some(mm(-500.0)),
        y: None,
        z: None,
        feed: Feed(3000.0),
    };
    let mark = bench.sim.lines.len();
    go(&mut bench, vec![far]);
    assert_eq!(path_lines(&bench, mark), ["$J=G90 G53 G21 X-500.000 F3000"]);
    // `$22=1`, unlocked and not homed: Home first, zero bytes.
    let homing = SimConfig {
        homing_lock: true,
        homing_steps: 20,
        ..config()
    };
    let mut bench = Bench::connected(homing);
    bench.app(Message::Unlock);
    assert!(until(&mut bench, |b| b.state() == State::Idle, 600));
    assert!(until(&mut bench, Bench::machine_knows_position, 600));
    let mark = bench.sim.lines.len();
    let refused = errors(&mut bench, Message::MovePath { legs: vec![far] });
    assert!(matches!(
        refused.as_slice(),
        [Message::Error {
            code: ErrorCode::HomeRequired,
            ..
        }]
    ));
    run(&mut bench, Duration::from_millis(100));
    assert_eq!(bench.sim.lines.len(), mark, "zero bytes");
    assert_eq!(path_lines(&bench, 0), Vec::<String>::new());
    // Homed: outside the travel is refused with its own code, nothing sent.
    bench.app(Message::Home);
    assert!(until(&mut bench, |b| b.state() == State::Idle, 800));
    run(&mut bench, Duration::from_millis(500));
    let refused = errors(&mut bench, Message::MovePath { legs: vec![far] });
    assert!(
        matches!(
            refused.as_slice(),
            [Message::Error {
                code: ErrorCode::OutsideTravel,
                ..
            }]
        ),
        "{refused:?}"
    );
    assert_eq!(path_lines(&bench, 0), Vec::<String>::new());
    // A permitted move inside the box runs.
    let near = curvyo_connector_core::Leg {
        x: Some(mm(-10.0)),
        y: None,
        z: None,
        feed: Feed(3000.0),
    };
    go(&mut bench, vec![near]);
    assert_eq!(path_lines(&bench, 0), ["$J=G90 G53 G21 X-10.000 F3000"]);
}

#[test]
fn s4c_c11_stop_and_a_late_keep_alive_cancel_the_path_once_and_a_second_press_is_not_queued() {
    for how in ["stop", "dead man", "release"] {
        let mut bench = standing(config(), [0.0; 3], [0.0; 3]);
        let slow = curvyo_connector_core::Leg {
            x: Some(mm(-300.0)),
            y: None,
            z: None,
            feed: Feed(600.0),
        };
        let mark = bench.sim.log.len();
        let refused = errors(&mut bench, Message::MovePath { legs: vec![slow] });
        assert_eq!(refused, []);
        run(&mut bench, Duration::from_millis(100));
        // A second press while it runs is refused, nothing queued.
        let twice = errors(&mut bench, Message::MovePath { legs: vec![slow] });
        assert!(
            matches!(
                twice.as_slice(),
                [Message::Error {
                    code: ErrorCode::WrongState,
                    ..
                }]
            ),
            "{twice:?}"
        );
        match how {
            "stop" => bench.app(Message::Stop),
            "release" => bench.app(Message::JogStop),
            _ => run(&mut bench, Duration::from_millis(400)),
        }
        assert!(
            until(&mut bench, |b| b.state() == State::Idle, 800),
            "{how}"
        );
        run(&mut bench, Duration::from_millis(500));
        assert_eq!(cancels(&bench, mark), 1, "{how}: exactly one cancel");
        assert_eq!(
            path_lines(&bench, 0).len(),
            1,
            "{how}: nothing was queued behind it"
        );
        let stood = bench.sim.pos;
        run(&mut bench, Duration::from_millis(500));
        assert_eq!(bench.sim.pos, stood, "{how}: no pending motion");
        assert!(
            stood[0] > -300.0 && stood[0] < 0.0,
            "{how}: stopped on the way"
        );
    }
}

/// F3: the first points read or write right after the homing answer must not see the last
/// report's `Alarm` (the report that comes later says `Idle`).
#[test]
fn s4c_c02_a_read_and_a_write_right_after_homing_are_not_refused_by_a_stale_alarm_word() {
    let mut bench = Bench::new(SimConfig {
        homing_lock: true,
        mpos_reports: true,
        ..SimConfig::default()
    });
    assert!(bench.run_until(|b| b.state() == State::Alarm, 1_000));
    bench.app(Message::Home);
    // Stop at the tick the homing answer arrives, before the next status report.
    assert!(until(
        &mut bench,
        |b| b.state() != State::Homing && b.state() != State::Alarm,
        3_000
    ));
    let table = read(&mut bench);
    assert!(table.offsets.contains_key(&PointKey::G54));
    bench.points.clear();
    cmd(
        &mut bench,
        &ControllerCommand::SetPoint {
            key: PointKey::G55,
            how: PointSet::Here {
                axes: AxesPick::ALL,
            },
        },
    );
    assert!(until(&mut bench, |b| !b.points.is_empty(), 600));
    assert!(
        matches!(
            &bench.points[0],
            Event::PointsDone {
                outcome: WriteOutcome::Written,
                ..
            }
        ),
        "{:?}",
        bench.points
    );
}
