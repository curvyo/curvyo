//! `specs/3q0n` S4b-C9 at the byte level: a path (the test pattern, a Go to) goes to the virtual
//! GRBL one leg at a time, and a feed hold, the safety door or a reset during any leg ends it with
//! the cancel and no further line. The controller, the job machine and the virtual GRBL run in
//! one loop with stepped time, never the wall clock.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use std::time::Duration;

use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    Event, Feed, Here, JogAxis, JogDirection, JogStep, Leg, Machine, Message, Millimetres, Options,
    PatternAxes, Peer, State, position_legs, test_pattern,
};
use curvyo_connector_io::controller::Controller;
use curvyo_connector_io::grbl::{GrblController, Timing};

const CANCEL: u8 = 0x85;
const DT: Duration = Duration::from_millis(10);
const FAST: [Feed; 3] = [Feed(3000.0), Feed(2400.0), Feed(600.0)];
const SLOW: [Feed; 3] = [Feed(300.0), Feed(240.0), Feed(100.0)];

/// The controller, the job machine and the virtual GRBL over an in-memory link.
struct Rig {
    grbl: VirtualGrbl,
    ctrl: GrblController,
    machine: Machine,
    at: Duration,
    /// Every byte the controller wrote.
    log: Vec<u8>,
    /// A `$J=` line was taken while the virtual GRBL still moved (two legs in its buffer).
    overlapped: bool,
    /// Lines the controller reads before the virtual GRBL's next output.
    inject: Vec<u8>,
}

impl Rig {
    /// Identified and standing at machine (-30, -20, -10); `mpos` picks the report frame.
    fn new(mpos: bool) -> Self {
        let mut settings = GrblSettings::default();
        settings.set(10, if mpos { "1" } else { "0" }).unwrap();
        let mut grbl = VirtualGrbl::new(settings);
        for line in ["G10 L2 P1 X-10 Y-10 Z-5", "G53 G0 X-30 Y-20 Z-10"] {
            grbl.receive(format!("{line}\n").as_bytes());
            let _ = grbl.advance(30.0);
        }
        let mut rig = Self {
            grbl,
            ctrl: GrblController::new("/dev/ttyRig", 115_200, Timing::default(), Duration::ZERO),
            machine: Machine::confirming(Options::default()),
            at: Duration::ZERO,
            log: Vec::new(),
            overlapped: false,
            inject: Vec::new(),
        };
        let knows = |r: &Self| {
            matches!(r.machine.status(), Message::Status { machine_position: Some(p), .. }
                if (p[0].0 + 30.0).abs() < 1e-6)
        };
        for _ in 0..2_000 {
            if knows(&rig) {
                break;
            }
            rig.step();
        }
        assert!(knows(&rig), "the machine never saw the head");
        rig
    }

    fn apply(&mut self, event: Event) {
        let out = self.machine.handle(event);
        for command in out.commands {
            let events = self
                .ctrl
                .command(&command, self.machine.held_job(), self.at);
            for e in events {
                self.apply(e);
            }
        }
    }

    fn app(&mut self, message: Message) {
        self.apply(Event::Message(message, Peer::host()));
    }

    fn step(&mut self) {
        self.at += DT;
        let moving = self.grbl.moving();
        let before = self.jog_lines_received();
        let mut read = std::mem::take(&mut self.inject);
        read.extend(self.grbl.advance(DT.as_secs_f64()));
        self.overlapped |= moving && self.jog_lines_received() > before;
        let advance = self.ctrl.advance(&read, self.at);
        self.log.extend_from_slice(&advance.write);
        self.grbl.receive(&advance.write);
        for event in advance.events {
            self.apply(event);
        }
        self.apply(Event::Clock(self.at));
    }

    /// One step with the dead man kept alive.
    fn keep(&mut self) {
        self.app(Message::JogKeep);
        self.step();
    }

    fn jog_lines_received(&self) -> usize {
        self.grbl
            .lines
            .iter()
            .filter(|l| l.starts_with("$J="))
            .count()
    }

    fn state(&self) -> State {
        self.machine.state()
    }

    fn detail(&self) -> Option<String> {
        match self.machine.status() {
            Message::Status { detail, .. } => detail,
            _ => None,
        }
    }

    fn at(&self) -> [f64; 3] {
        self.grbl.position()
    }

    /// Sends `legs` and keeps the path alive until the `n`-th `$J=` line runs on the machine.
    fn path_until_leg(&mut self, legs: Vec<Leg>, n: usize) {
        let from = self.jog_lines_received();
        self.app(Message::MovePath { legs });
        assert_eq!(self.state(), State::Jogging);
        for _ in 0..20_000 {
            if self.jog_lines_received() >= from + n && self.grbl.moving() {
                // Half way through the leg.
                let left = self.grbl.position();
                for _ in 0..3 {
                    self.keep();
                }
                assert_ne!(self.grbl.position(), left, "the leg runs");
                return;
            }
            self.keep();
        }
        panic!("leg {n} never ran");
    }

    /// Keeps the path alive until the machine leaves Jogging; the steps it took.
    fn until_ended(&mut self, max: usize) -> usize {
        for steps in 0..max {
            if self.state() != State::Jogging {
                return steps;
            }
            self.keep();
        }
        panic!("still Jogging after {max} steps");
    }
}

fn pattern(at: [f64; 3], feed: [Feed; 3]) -> Vec<Leg> {
    test_pattern(at, [Millimetres(5.0); 2], PatternAxes::Xy, None, feed, None)
}

/// The `$J=` lines in `bytes`.
fn jog_lines(bytes: &[u8]) -> usize {
    String::from_utf8_lossy(bytes).matches("$J=").count()
}

#[test]
fn s4b_c09_a_whole_pattern_completes_one_leg_at_a_time_in_both_frames_at_slow_and_fast_feed() {
    for mpos in [true, false] {
        for feed in [FAST, SLOW] {
            let mut rig = Rig::new(mpos);
            let start = rig.at();
            let legs = pattern(start, feed);
            assert_eq!(legs.len(), 30);
            let mark = rig.log.len();
            rig.app(Message::MovePath { legs });
            rig.until_ended(60_000);
            let case = format!("mpos {mpos}, feed {}", feed[0].0);
            assert_eq!(rig.state(), State::Idle, "{case}");
            assert_eq!(rig.detail(), None, "{case}: a false end");
            assert_eq!(jog_lines(&rig.log[mark..]), 30, "{case}");
            assert!(!rig.log[mark..].contains(&CANCEL), "{case}: a false cancel");
            assert!(!rig.overlapped, "{case}: a leg was written while one ran");
            let end = rig.at();
            assert!(
                (0..3).all(|i| (end[i] - start[i]).abs() < 1e-3),
                "{case}: {end:?}"
            );
            assert!(rig.grbl.faults.is_empty(), "{:?}", rig.grbl.faults);
        }
    }
}

/// What a byte from outside does to a path in leg `n` of 30: it ends with the cancel, no line
/// follows, the cause is told, and nothing pending runs on after the cycle start.
fn interrupted(byte: u8, n: usize, mpos: bool) {
    let mut rig = Rig::new(mpos);
    let legs = pattern(rig.at(), FAST);
    rig.path_until_leg(legs, n);
    let case = format!("byte {byte:#04x} in leg {n}, mpos {mpos}");
    let mark = rig.log.len();
    rig.grbl.receive(&[byte]);
    rig.until_ended(300);
    assert_ne!(rig.state(), State::Jogging, "{case}");
    let after = &rig.log[mark..];
    assert!(after.contains(&CANCEL), "{case}: no cancel");
    assert_eq!(jog_lines(after), 0, "{case}: a leg after the stop");
    if byte != 0x18 {
        assert!(rig.detail().is_some(), "{case}: no cause told");
    }
    // Some time later, and after the cycle start, still no line and no motion.
    for _ in 0..100 {
        rig.step();
    }
    let stands = rig.at();
    rig.grbl.receive(b"~");
    for _ in 0..100 {
        rig.step();
    }
    assert_eq!(jog_lines(&rig.log[mark..]), 0, "{case}");
    assert_eq!(rig.at(), stands, "{case}: pending motion ran on");
    assert!(!rig.overlapped, "{case}");
}

#[test]
fn s4b_c09_a_feed_hold_in_the_first_a_middle_and_the_last_leg_ends_the_path() {
    for n in [1, 15, 30] {
        interrupted(b'!', n, true);
    }
    interrupted(b'!', 15, false);
}

#[test]
fn s4b_c09_the_safety_door_in_a_leg_ends_the_path() {
    interrupted(0x84, 1, true);
    interrupted(0x84, 15, false);
}

#[test]
fn s4b_c09_a_reset_mid_leg_ends_the_path_and_the_jogging_state() {
    interrupted(0x18, 15, true);
    interrupted(0x18, 30, false);
}

/// A reset during a held jog (slice 4) ends the Jogging state too, and no further line follows.
#[test]
fn s4_c07_a_reset_during_a_held_jog_ends_it() {
    let mut rig = Rig::new(true);
    rig.app(Message::Jog {
        axis: JogAxis::X,
        direction: JogDirection::Minus,
        step: JogStep::Ten,
        hold: true,
    });
    for _ in 0..30 {
        rig.keep();
    }
    assert_eq!(rig.state(), State::Jogging);
    assert!(rig.grbl.moving());
    let mark = rig.log.len();
    rig.grbl.receive(&[0x18]);
    rig.until_ended(100);
    for _ in 0..100 {
        rig.keep();
    }
    assert_eq!(rig.state(), State::Idle);
    assert_eq!(jog_lines(&rig.log[mark..]), 0);
    assert!(!rig.grbl.moving());
}

/// A Go to of two legs (raise, then X Y) also waits for the first to end before the second.
#[test]
fn s4c_c07_a_go_to_writes_its_second_leg_only_after_the_first_ended() {
    let mut rig = Rig::new(false);
    let at = rig.at();
    let legs = vec![
        Leg {
            x: None,
            y: None,
            z: Some(Millimetres(-2.0)),
            feed: Feed(600.0),
        },
        Leg {
            x: Some(Millimetres(at[0] - 10.0)),
            y: Some(Millimetres(at[1] - 5.0)),
            z: None,
            feed: Feed(3000.0),
        },
    ];
    rig.app(Message::MovePath { legs });
    rig.until_ended(5_000);
    assert_eq!(rig.state(), State::Idle);
    assert_eq!(rig.detail(), None);
    assert!(!rig.overlapped);
    let end = rig.at();
    assert!((end[0] - (at[0] - 10.0)).abs() < 1e-3, "{end:?}");
    assert!((end[2] + 2.0).abs() < 1e-3, "{end:?}");
}

/// GRBL 1.1 answers a reset during a jog with `ALARM:3` before its welcome line (`mc_reset` takes
/// a jog as a cycle); the virtual GRBL prints only the welcome line, so the alarm is put in front
/// of it. A path and a held jog both end with the cancel, no line follows, nothing moves on.
#[test]
fn s4b_c09_a_reset_with_grbl_s_alarm_3_ends_a_path_and_a_held_jog() {
    for path in [true, false] {
        let mut rig = Rig::new(true);
        if path {
            let legs = pattern(rig.at(), FAST);
            rig.path_until_leg(legs, 10);
        } else {
            rig.app(Message::Jog {
                axis: JogAxis::X,
                direction: JogDirection::Minus,
                step: JogStep::Ten,
                hold: true,
            });
            for _ in 0..30 {
                rig.keep();
            }
            assert!(rig.grbl.moving());
        }
        assert_eq!(rig.state(), State::Jogging);
        let mark = rig.log.len();
        rig.grbl.receive(&[0x18]);
        rig.inject.extend_from_slice(b"ALARM:3\r\n");
        rig.until_ended(100);
        assert_ne!(rig.state(), State::Jogging, "path {path}");
        assert!(rig.log[mark..].contains(&CANCEL), "path {path}: no cancel");
        let stands = rig.at();
        for _ in 0..200 {
            rig.keep();
        }
        assert_ne!(rig.state(), State::Jogging, "path {path}");
        assert_eq!(jog_lines(&rig.log[mark..]), 0, "path {path}");
        assert_eq!(rig.at(), stands, "path {path}");
    }
}

/// The work zero is at machine (-10, -10, -5), the head at work (-20, -10, -5): `typed` work
/// coordinates through `position_legs` run as a path, and the lines and the end are checked.
fn goto(typed: [Option<f64>; 3]) -> (Vec<String>, [f64; 3], String) {
    let mut rig = Rig::new(true);
    let message = rig.machine.status();
    let here = Here::of_status(&message, None, None).unwrap();
    let legs = position_legs(typed.map(|t| t.map(Millimetres)), &here, Feed(3000.0)).unwrap();
    let mark = rig.log.len();
    rig.app(Message::MovePath { legs });
    rig.until_ended(60_000);
    assert_eq!(rig.state(), State::Idle);
    assert_eq!(rig.detail(), None);
    assert!(!rig.overlapped && rig.grbl.faults.is_empty());
    // The status requests (`?`) are real-time bytes between the lines.
    let text = String::from_utf8_lossy(&rig.log[mark..]).replace('?', "");
    let jog = text
        .lines()
        .filter(|l| l.starts_with("$J="))
        .map(str::to_owned)
        .collect();
    (jog, rig.at(), text)
}

#[test]
fn kf5v_c4_a_z_that_goes_down_is_the_second_line_and_one_that_goes_up_the_first() {
    let (jog, end, text) = goto([Some(0.0), Some(0.0), Some(-8.0)]);
    assert_eq!(jog.len(), 2, "{jog:?}");
    assert!(
        jog[0].contains("X-10.000 Y-10.000") && !jog[0].contains('Z'),
        "{jog:?}"
    );
    assert!(
        jog[1].contains("Z-13.000") && !jog[1].contains('X'),
        "{jog:?}"
    );
    assert!(
        (0..3).all(|i| (end[i] - [-10.0, -10.0, -13.0][i]).abs() < 1e-3),
        "{end:?}"
    );
    assert!(!text.contains("M3") && !text.contains("M4"), "{text}");
    let (jog, end, _) = goto([Some(0.0), None, Some(2.0)]);
    assert_eq!(jog.len(), 2, "{jog:?}");
    assert!(
        jog[0].contains("Z-3.000") && !jog[0].contains('X'),
        "{jog:?}"
    );
    assert!(
        jog[1].contains("X-10.000") && !jog[1].contains('Z'),
        "{jog:?}"
    );
    assert!(
        (0..3).all(|i| (end[i] - [-10.0, -20.0, -3.0][i]).abs() < 1e-3),
        "{end:?}"
    );
}
