//! Acceptance tests of `specs/3q0n` slice 6 (a jog device at the connector, S6-C1 to S6-C8) at the
//! pure level, written by the tester from the criteria and ADR 2sak: the `input_event` records of
//! both layouts, the dial map, the arm rule table, and the job machine with an injected clock
//! (an unarmed hook moves nothing, the arm expires after ten minutes without a jog, every
//! disarm cause, the hook's rules are the app's rules).
#![allow(
    clippy::assert_is_empty,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

mod common;

use std::net::IpAddr;
use std::time::Duration;

use common::{JOB_TEXT, chunk, job_id, submit};
use curvyo_connector_core::{
    ARM_IDLE, ArmChange, ArmClock, ClientKind, ControllerCommand, DialMap, ErrorCode, Event,
    InputEvent, JobKind, JogAxis, JogDirection, JogIntent, JogStep, Layout, Machine, Message, Mode,
    Options, Output, Peer, Role, State, admit, arm_change, decode_input_event, is_dial,
    is_host_local,
};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;

fn record(layout: Layout, kind: u16, code: u16, value: i32, stamp: u8) -> Vec<u8> {
    let mut bytes = vec![stamp; layout.size() - 8];
    bytes.extend(kind.to_ne_bytes());
    bytes.extend(code.to_ne_bytes());
    bytes.extend(value.to_ne_bytes());
    bytes
}

fn ev(kind: u16, code: u16, value: i32) -> InputEvent {
    InputEvent { kind, code, value }
}

#[test]
fn s6_c01_both_record_layouts_decode_and_a_wrong_length_is_none() {
    assert_eq!(Layout::Bits64.size(), 24);
    assert_eq!(Layout::Bits32.size(), 16);
    for layout in [Layout::Bits64, Layout::Bits32] {
        for (kind, code, value) in [
            (EV_REL, 7, 1),
            (EV_REL, 7, -1),
            (EV_KEY, 0x130, 1),
            (EV_ABS, 0x10, -1),
            (EV_SYN, 0, 0),
            (0xFFFF, 0xFFFF, i32::MIN),
            (0x1234, 0x5678, i32::MAX),
        ] {
            // The timestamp bytes never matter.
            for stamp in [0_u8, 0xFF, 0x5A] {
                assert_eq!(
                    decode_input_event(layout, &record(layout, kind, code, value, stamp)),
                    Some(ev(kind, code, value)),
                    "{layout:?} {kind} {code} {value}"
                );
            }
        }
    }
    // A record of the other layout, a truncated one, an empty one and two glued together.
    let rec24 = record(Layout::Bits64, EV_REL, 7, 1, 0);
    let rec16 = record(Layout::Bits32, EV_REL, 7, 1, 0);
    assert_eq!(decode_input_event(Layout::Bits32, &rec24), None);
    assert_eq!(decode_input_event(Layout::Bits64, &rec16), None);
    for n in [0, 1, 7, 8, 15, 23] {
        assert_eq!(decode_input_event(Layout::Bits64, &rec24[..n]), None, "{n}");
    }
    let mut glued = rec24.clone();
    glued.extend(&rec24);
    assert_eq!(decode_input_event(Layout::Bits64, &glued), None);
}

#[test]
fn s6_c01_random_garbage_never_panics_and_never_decodes_to_the_wrong_length() {
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for _ in 0..5_000 {
        let len = (next() % 40) as usize;
        let bytes: Vec<u8> = (0..len).map(|_| next() as u8).collect();
        for layout in [Layout::Bits64, Layout::Bits32] {
            let decoded = decode_input_event(layout, &bytes);
            assert_eq!(decoded.is_some(), len == layout.size());
            if let Some(event) = decoded {
                // Whatever it is, the map takes it without a panic and without many intents.
                let mut map = DialMap::new(2);
                assert!(map.on_event(event).len() <= 4);
            }
        }
    }
}

#[test]
fn s6_c03_the_dial_turns_into_steps_of_the_selected_axis_and_step() {
    let mut map = DialMap::new(2);
    assert_eq!(map.axis(), JogAxis::X);
    let step = map.step();
    assert_eq!(
        map.on_event(ev(EV_REL, 7, 1)),
        vec![JogIntent::Step {
            axis: JogAxis::X,
            direction: JogDirection::Plus,
            step
        }]
    );
    assert_eq!(
        map.on_event(ev(EV_REL, 8, -1)),
        vec![JogIntent::Step {
            axis: JogAxis::X,
            direction: JogDirection::Minus,
            step
        }]
    );
    // A fast dial's burst is bounded.
    let burst = map.on_event(ev(EV_REL, 7, 1_000));
    assert!((1..=4).contains(&burst.len()), "{burst:?}");
    let burst = map.on_event(ev(EV_REL, 7, i32::MIN));
    assert!(burst.len() <= 4, "{burst:?}");
    // The axis button changes the axis, never to Z; release and repeat do nothing.
    let mut seen = vec![map.axis()];
    for _ in 0..5 {
        assert!(map.on_event(ev(EV_KEY, 0x100, 1)).is_empty());
        assert!(map.on_event(ev(EV_KEY, 0x100, 0)).is_empty());
        assert!(map.on_event(ev(EV_KEY, 0x100, 2)).is_empty());
        seen.push(map.axis());
    }
    assert!(seen.iter().all(|a| *a != JogAxis::Z), "{seen:?}");
    assert!(
        seen.contains(&JogAxis::Y) && seen.contains(&JogAxis::X),
        "{seen:?}"
    );
    // The step button cycles through every step and wraps.
    let mut steps = Vec::new();
    for _ in 0..12 {
        map.on_event(ev(EV_KEY, 0x131, 1));
        steps.push(map.step());
    }
    for s in [
        JogStep::Hundredth,
        JogStep::Tenth,
        JogStep::One,
        JogStep::Ten,
        JogStep::Fifty,
    ] {
        assert!(steps.contains(&s), "{s:?} in {steps:?}");
    }
    // A first step far out of range is clamped, not a panic.
    let _ = DialMap::new(u64::MAX).step();
}

#[test]
fn s6_c03_only_the_documented_events_do_anything_everything_else_is_silent() {
    let mut map = DialMap::new(2);
    let silent = [
        ev(EV_SYN, 0, 0),
        ev(EV_SYN, 0, 1),
        ev(EV_REL, 0, 5),   // REL_X: a mouse
        ev(EV_REL, 1, -5),  // REL_Y
        ev(EV_ABS, 0, 100), // an analog stick
        ev(EV_ABS, 1, -100),
        ev(EV_ABS, 2, 255),
        ev(EV_KEY, 30, 1), // a letter key
        ev(EV_KEY, 105, 1),
        ev(EV_KEY, 28, 2),
        ev(EV_KEY, 0x7, 1), // REL_DIAL's code on the wrong event type
        ev(EV_ABS, 7, 1),
        ev(EV_KEY, 0x10, 1), // ABS_HAT0X's code on the wrong type
        ev(0x15, 0, 1),
        ev(0xFFFF, 0xFFFF, i32::MAX),
    ];
    for event in silent {
        assert_eq!(map.on_event(event), Vec::new(), "{event:?}");
    }
    assert!(!map.is_held());
}

#[test]
fn s6_c03_the_dpad_holds_while_pressed_and_releases_in_the_middle() {
    let mut map = DialMap::new(2);
    let on = map.on_event(ev(EV_ABS, 0x10, 1));
    assert!(
        matches!(
            on.as_slice(),
            [JogIntent::Hold {
                axis: JogAxis::X,
                direction: JogDirection::Plus,
                ..
            }]
        ),
        "{on:?}"
    );
    assert!(map.is_held());
    let off = map.on_event(ev(EV_ABS, 0x10, 0));
    assert_eq!(off, vec![JogIntent::Release]);
    assert!(!map.is_held());
    let left = map.on_event(ev(EV_ABS, 0x10, -1));
    assert!(matches!(
        left.as_slice(),
        [JogIntent::Hold {
            axis: JogAxis::X,
            direction: JogDirection::Minus,
            ..
        }]
    ));
    assert_eq!(map.on_event(ev(EV_ABS, 0x10, 0)), vec![JogIntent::Release]);
    let up = map.on_event(ev(EV_ABS, 0x11, -1));
    assert!(
        matches!(
            up.as_slice(),
            [JogIntent::Hold {
                axis: JogAxis::Y,
                ..
            }]
        ),
        "{up:?}"
    );
    assert_eq!(map.on_event(ev(EV_ABS, 0x11, 0)), vec![JogIntent::Release]);
}

#[test]
fn s6_c01_a_dial_is_a_device_with_rel_dial_and_without_rel_x() {
    assert!(is_dial("80"));
    assert!(is_dial("0 80"));
    assert!(is_dial("0 100 80")); // the highest word first; only the lowest counts
    assert!(!is_dial("81")); // REL_X and REL_DIAL: a mouse
    assert!(!is_dial("903")); // X, Y, wheel
    assert!(!is_dial(""));
    assert!(!is_dial("zz"));
    assert!(!is_dial("0"));
}

#[test]
fn s6_c07_the_arm_rule_table_over_every_input() {
    for change in [ArmChange::Arm, ArmChange::Disarm, ArmChange::Status] {
        for role in [None, Some(Role::Owner), Some(Role::Member)] {
            for kind in [ClientKind::App, ClientKind::Ctl, ClientKind::Hook] {
                for local in [true, false] {
                    let expected = if role == Some(Role::Member) {
                        Err(ErrorCode::OwnerRequired)
                    } else if change == ArmChange::Arm && !(kind == ClientKind::Ctl && local) {
                        Err(ErrorCode::ArmLocalOnly)
                    } else {
                        Ok(())
                    };
                    assert_eq!(
                        arm_change(change, role, kind, local),
                        expected,
                        "{change:?} {role:?} {kind:?} local={local}"
                    );
                }
            }
        }
    }
}

#[test]
fn s6_c07_the_host_is_its_own_computer_only() {
    let ip = |s: &str| s.parse::<IpAddr>().unwrap();
    for (peer, arrived, local) in [
        ("127.0.0.1", "127.0.0.1", true),
        ("127.0.0.1", "10.0.2.2", true),
        ("::1", "10.0.2.2", true),
        ("::ffff:127.0.0.1", "10.0.2.2", true),
        ("10.0.2.2", "10.0.2.2", true),
        ("::ffff:10.0.2.2", "10.0.2.2", true),
        ("10.0.2.9", "10.0.2.2", false),
        ("192.168.1.5", "127.0.0.1", false),
        ("10.0.2.2", "127.0.0.1", false),
        ("fe80::1", "10.0.2.2", false),
        ("2001:db8::1", "2001:db8::2", false),
    ] {
        assert_eq!(
            is_host_local(ip(peer), ip(arrived)),
            local,
            "{peer} -> {arrived}"
        );
    }
}

#[test]
fn s6_c04_the_clock_expires_at_exactly_ten_minutes_and_a_jog_renews_it() {
    let s = Duration::from_secs;
    assert_eq!(ARM_IDLE, s(600));
    let mut clock = ArmClock::arm(s(1_000));
    assert!(!clock.expired(s(1_599)));
    assert!(!clock.expired(Duration::from_millis(1_599_999)));
    assert!(clock.expired(s(1_600)));
    assert!(clock.expired(s(9_999)));
    clock.touch(s(1_599));
    assert!(!clock.expired(s(2_198)));
    assert!(clock.expired(s(2_199)));
    // A touch from the past does not shorten it.
    clock.touch(s(1_000));
    assert!(!clock.expired(s(2_198)));
}

// ---- the job machine ----

fn hook() -> Peer {
    Peer::input_hook("hook-dial", Role::Owner)
}

fn app() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn secs(n: f64) -> Duration {
    Duration::from_secs_f64(n)
}

fn idle() -> Machine {
    let mut m = Machine::new(Options::default());
    m.handle(Event::ControllerConnected);
    m.handle(Event::Clock(Duration::ZERO));
    assert_eq!(m.state(), State::Idle);
    m
}

fn arm(m: &mut Machine) {
    m.handle(Event::HookArm {
        by: "curvyoctl@bench".into(),
    });
    assert!(hook_armed(m));
}

fn hook_armed(m: &Machine) -> bool {
    matches!(
        m.status(),
        Message::Status {
            hook_armed: true,
            stopped_at: None,
            wait: None,
            ..
        }
    )
}

fn jog(hold: bool) -> Message {
    Message::Jog {
        axis: JogAxis::X,
        direction: JogDirection::Plus,
        step: JogStep::One,
        hold,
    }
}

fn say(m: &mut Machine, message: Message, peer: &Peer) -> Output {
    m.handle(Event::Message(message, peer.clone()))
}

fn error_of(out: &Output) -> Option<ErrorCode> {
    out.messages.iter().find_map(|m| match m {
        Message::Error { code, .. } => Some(*code),
        _ => None,
    })
}

fn motion_messages() -> Vec<Message> {
    vec![
        jog(false),
        jog(true),
        Message::JogBy {
            axis: JogAxis::Y,
            direction: JogDirection::Minus,
            distance: curvyo_connector_core::Millimetres(2.0),
            feed: curvyo_connector_core::Feed(600.0),
            hold: false,
        },
        Message::JogKeep,
        Message::SetZero {
            axes: curvyo_connector_core::ZeroAxes::Xy,
        },
        Message::GoToPoint {
            x: curvyo_connector_core::Millimetres(5.0),
            y: curvyo_connector_core::Millimetres(5.0),
            pulse: None,
        },
        Message::MovePath {
            legs: vec![curvyo_connector_core::Leg {
                x: Some(curvyo_connector_core::Millimetres(5.0)),
                y: Some(curvyo_connector_core::Millimetres(5.0)),
                z: None,
                feed: curvyo_connector_core::Feed(600.0),
            }],
        },
    ]
}

fn has_motion(out: &Output) -> bool {
    out.commands.iter().any(|c| {
        matches!(
            c,
            ControllerCommand::Jog { .. }
                | ControllerCommand::JogHold { .. }
                | ControllerCommand::GoTo { .. }
                | ControllerCommand::MovePath { .. }
                | ControllerCommand::SetZero { .. }
        )
    })
}

#[test]
fn s6_c03_an_unarmed_hook_gets_not_armed_and_zero_commands_for_every_motion_message() {
    let mut m = idle();
    for message in motion_messages() {
        let out = say(&mut m, message.clone(), &hook());
        assert_eq!(error_of(&out), Some(ErrorCode::NotArmed), "{message:?}");
        assert_eq!(out.commands, Vec::new(), "{message:?}");
        assert_eq!(m.state(), State::Idle, "{message:?}");
    }
    // JogStop is always taken and answers no error.
    let out = say(&mut m, Message::JogStop, &hook());
    assert_eq!(error_of(&out), None);
    // Flood: 10 000 refused jogs still send nothing and change nothing.
    for _ in 0..10_000 {
        let out = say(&mut m, jog(false), &hook());
        assert!(out.commands.is_empty());
    }
    assert!(!hook_armed(&m));
    // The same messages from the app are not touched by the hook's arm rule.
    let out = say(&mut m, jog(false), &app());
    assert!(has_motion(&out), "{out:?}");
    assert_eq!(error_of(&out), None);
}

fn jog_end(m: &mut Machine) {
    m.handle(Event::JogEnded);
}

#[test]
fn s6_c04_the_arm_expires_after_ten_minutes_without_a_jog() {
    // 9:59.999 armed, 10:00 disarmed, by the clock alone and by a message.
    let mut m = idle();
    arm(&mut m);
    m.handle(Event::Clock(secs(599.999)));
    assert!(hook_armed(&m));
    let out = say(&mut m, jog(false), &hook());
    assert!(has_motion(&out) && error_of(&out).is_none(), "{out:?}");

    let mut m = idle();
    arm(&mut m);
    m.handle(Event::Clock(secs(600.0)));
    assert!(!hook_armed(&m), "the status still says armed after 10:00");
    let out = say(&mut m, jog(false), &hook());
    assert_eq!(error_of(&out), Some(ErrorCode::NotArmed));
    assert!(out.commands.is_empty());

    // Even when the message arrives first, at 10:00.
    let mut m = idle();
    arm(&mut m);
    m.handle(Event::Clock(secs(600.0)));
    assert!(matches!(m.jog_arm(), Message::JogArm { armed: false, .. }));
}

#[test]
fn s6_c04_a_jog_renews_the_arm_and_nothing_rearms_after_expiry() {
    let mut m = idle();
    arm(&mut m);
    m.handle(Event::Clock(secs(300.0)));
    let out = say(&mut m, jog(false), &hook());
    assert!(has_motion(&out));
    jog_end(&mut m);
    m.handle(Event::Clock(secs(899.0)));
    assert!(hook_armed(&m));
    let out = say(&mut m, jog(false), &hook());
    assert!(has_motion(&out), "{out:?}");
    jog_end(&mut m);
    // The last jog was at 899: 1498.9 is still armed, 1499.0 is not.
    m.handle(Event::Clock(secs(1_498.9)));
    assert!(hook_armed(&m));
    m.handle(Event::Clock(secs(1_499.0)));
    assert!(!hook_armed(&m));
    // Nothing re-arms: not a jog, not a stop, not a keep-alive, not time passing, not the
    // app's own jog or an app's status request.
    for message in motion_messages() {
        let out = say(&mut m, message, &hook());
        assert!(out.commands.is_empty());
        assert!(!hook_armed(&m));
    }
    say(&mut m, Message::JogStop, &hook());
    say(&mut m, jog(false), &app());
    jog_end(&mut m);
    say(&mut m, Message::GetStatus, &app());
    m.handle(Event::Clock(secs(5_000.0)));
    assert!(!hook_armed(&m));
    assert!(matches!(
        m.jog_arm(),
        Message::JogArm {
            armed: false,
            remaining_s: None,
            by: None
        }
    ));
    // The remaining time is reported while armed.
    arm(&mut m);
    let Message::JogArm {
        armed: true,
        remaining_s: Some(left),
        by: Some(by),
    } = m.jog_arm()
    else {
        panic!("{:?}", m.jog_arm());
    };
    assert_eq!(left, 600);
    assert_eq!(by, "curvyoctl@bench");
}

/// Everything that disarms (S6-C5, S6-C6), each while the hook holds a jog.
#[test]
fn s6_c05_c06_every_disarm_cause_cancels_the_hooks_jog_and_disarms() {
    type Cause = (&'static str, fn(&mut Machine) -> Output);
    let causes: Vec<Cause> = vec![
        ("Hold", |m| {
            m.handle(Event::ControllerWord(Some("Hold".into())))
        }),
        ("Door", |m| {
            m.handle(Event::ControllerWord(Some("Door".into())))
        }),
        ("Alarm", |m| {
            m.handle(Event::Alarm {
                text: "ALARM:1".into(),
            })
        }),
        ("lost", |m| m.handle(Event::ControllerLost)),
        ("lost with", |m| {
            m.handle(Event::ControllerLostWith {
                detail: "gone".into(),
            })
        }),
        ("disarm", |m| {
            m.handle(Event::HookDisarm(
                curvyo_connector_core::HookDisarmCause::Command,
            ))
        }),
        ("device gone", |m| {
            m.handle(Event::HookDisarm(
                curvyo_connector_core::HookDisarmCause::DeviceGone,
            ))
        }),
    ];
    for (name, cause) in causes {
        let mut m = idle();
        arm(&mut m);
        let out = say(&mut m, jog(true), &hook());
        assert!(
            out.commands
                .iter()
                .any(|c| matches!(c, ControllerCommand::JogHold { .. })),
            "{name}: {out:?}"
        );
        let out = cause(&mut m);
        assert!(!hook_armed(&m), "{name}: still armed");
        let cancelled = out.commands.contains(&ControllerCommand::JogCancel);
        // A reset or loss ends the jog on the controller by itself; a cancel is still allowed.
        if matches!(name, "Hold" | "Door" | "disarm" | "device gone") {
            assert!(cancelled, "{name}: no JogCancel in {out:?}");
        }
        // Whatever the hook sends next moves nothing.
        let out = say(&mut m, jog(false), &hook());
        assert!(!has_motion(&out), "{name}: {out:?}");
    }
    // A job start disarms (S6-C6).
    let mut m = idle();
    arm(&mut m);
    say(&mut m, submit(JOB_TEXT, JobKind::Job), &app());
    say(&mut m, chunk(0, JOB_TEXT), &app());
    say(&mut m, Message::Start { job_id: job_id() }, &app());
    assert_eq!(m.state(), State::Running);
    assert!(!hook_armed(&m), "a job start left the hook armed");
}

#[test]
fn s6_c02_nothing_while_a_job_runs_or_is_paused() {
    let mut m = idle();
    arm(&mut m);
    say(&mut m, submit(JOB_TEXT, JobKind::Job), &app());
    say(&mut m, chunk(0, JOB_TEXT), &app());
    say(&mut m, Message::Start { job_id: job_id() }, &app());
    arm(&mut m); // even re-armed by hand while running
    for message in motion_messages() {
        let out = say(&mut m, message.clone(), &hook());
        assert!(!has_motion(&out), "running: {message:?}: {out:?}");
    }
    say(&mut m, Message::Pause, &app());
    for message in motion_messages() {
        let out = say(&mut m, message.clone(), &hook());
        assert!(!has_motion(&out), "paused: {message:?}: {out:?}");
    }
}

/// The hook's messages get the app's answers in every state (S6-C2).
#[test]
fn s6_c02_an_armed_owner_hook_is_treated_exactly_like_the_app() {
    fn prepared(which: usize) -> Machine {
        let mut m = idle();
        match which {
            0 => {}
            1 => {
                m.handle(Event::Homed);
                m.handle(Event::Position([
                    curvyo_connector_core::Millimetres(10.0),
                    curvyo_connector_core::Millimetres(10.0),
                    curvyo_connector_core::Millimetres(0.0),
                ]));
            }
            2 => {
                say(&mut m, jog(true), &app());
            }
            3 => {
                say(&mut m, submit(JOB_TEXT, JobKind::Job), &app());
                say(&mut m, chunk(0, JOB_TEXT), &app());
            }
            4 => {
                say(&mut m, submit(JOB_TEXT, JobKind::Job), &app());
                say(&mut m, chunk(0, JOB_TEXT), &app());
                say(&mut m, Message::Start { job_id: job_id() }, &app());
            }
            5 => {
                say(&mut m, submit(JOB_TEXT, JobKind::Job), &app());
                say(&mut m, chunk(0, JOB_TEXT), &app());
                say(&mut m, Message::Start { job_id: job_id() }, &app());
                say(&mut m, Message::Pause, &app());
            }
            6 => {
                m.handle(Event::Alarm {
                    text: "ALARM:1".into(),
                });
            }
            7 => {
                m.handle(Event::ControllerWord(Some("Hold".into())));
            }
            _ => {
                m.handle(Event::ControllerLost);
            }
        }
        m.handle(Event::HookArm { by: "x".into() });
        m
    }
    for which in (0..9).filter(|w| *w != 2) {
        // State 2 (the app's own held jog) differs by design: see the take-over test.
        for message in motion_messages() {
            let mut for_hook = prepared(which);
            let mut for_app = prepared(which);
            let h = say(&mut for_hook, message.clone(), &hook());
            let a = say(&mut for_app, message.clone(), &app());
            assert_eq!(h.commands, a.commands, "state {which}: {message:?}");
            assert_eq!(error_of(&h), error_of(&a), "state {which}: {message:?}");
            assert_eq!(
                for_hook.state(),
                for_app.state(),
                "state {which}: {message:?}"
            );
        }
    }
}

#[test]
fn s6_c02_a_member_is_refused_before_the_machine_for_every_jog_and_arm_message() {
    for message in [
        jog(false),
        Message::JogKeep,
        Message::ArmJog,
        Message::DisarmJog,
        Message::GetJogArm,
    ] {
        assert_eq!(
            admit(Mode::Configured, Some(Role::Member), &message),
            Err(ErrorCode::OwnerRequired),
            "{message:?}"
        );
        assert_eq!(
            admit(Mode::Configured, Some(Role::Owner), &message),
            Ok(()),
            "{message:?}"
        );
    }
}

#[test]
fn s6_c02_stop_from_any_owner_cancels_the_hooks_held_jog() {
    let mut m = idle();
    arm(&mut m);
    say(&mut m, jog(true), &hook());
    let out = say(&mut m, Message::Stop, &app());
    assert!(
        out.commands.contains(&ControllerCommand::JogCancel),
        "{out:?}"
    );
}

#[test]
fn s6_c02_the_apps_held_jog_is_not_taken_over_by_the_hook_and_vice_versa() {
    // The app holds; the hook's keep-alive must not renew the app's dead man.
    let mut m = idle();
    arm(&mut m);
    say(&mut m, jog(true), &app());
    m.handle(Event::Clock(secs(0.2)));
    let out = say(&mut m, Message::JogKeep, &hook());
    assert!(!has_motion(&out));
    let out = m.handle(Event::Clock(secs(0.45)));
    assert!(
        out.commands.contains(&ControllerCommand::JogCancel),
        "the hook's keep-alive renewed the app's jog: {out:?}"
    );
    // The hook holds; the app's jog and keep-alive do not start or renew another jog.
    let mut m = idle();
    arm(&mut m);
    say(&mut m, jog(true), &hook());
    m.handle(Event::Clock(secs(0.2)));
    let out = say(&mut m, jog(true), &app());
    assert!(
        !has_motion(&out),
        "the app started a second jog over the hook's: {out:?}"
    );
    say(&mut m, Message::JogKeep, &app());
    let out = m.handle(Event::Clock(secs(0.45)));
    assert!(
        out.commands.contains(&ControllerCommand::JogCancel),
        "the app's keep-alive renewed the hook's jog: {out:?}"
    );
}

/// S6-C6 says "a state change to Hold or Alarm ... a running jog is cancelled". An alarm that
/// arrives while the hook holds a jog sends no `JogCancel` (0x85) in this build; the app's own
/// held jog is the reference.
#[test]
fn s6_c06_an_alarm_during_the_hooks_held_jog_cancels_it_with_jog_cancel() {
    let mut m = idle();
    arm(&mut m);
    say(&mut m, jog(true), &hook());
    let out = m.handle(Event::Alarm {
        text: "ALARM:1".into(),
    });
    let mut reference = idle();
    say(&mut reference, jog(true), &app());
    let app_out = reference.handle(Event::Alarm {
        text: "ALARM:1".into(),
    });
    assert!(
        out.commands.contains(&ControllerCommand::JogCancel),
        "hook: {:?}; the app's own held jog gives {:?}",
        out.commands,
        app_out.commands
    );
}

/// The brief asks that a reset report ends the jog and disarms; S6-C6 itself lists lost
/// connection, job start, Hold, Alarm and `jog disarm` only. The jog ends in any case.
#[test]
fn s6_c06_a_controller_reset_during_the_hooks_held_jog_ends_it_and_disarms() {
    let mut m = idle();
    arm(&mut m);
    say(&mut m, jog(true), &hook());
    m.handle(Event::ControllerReset);
    assert_ne!(m.state(), State::Jogging);
    assert!(
        !hook_armed(&m),
        "a controller reset ended the jog but the hook stays armed"
    );
}

#[test]
fn s6_c03_extreme_values_of_any_event_never_panic_the_map() {
    for kind in [EV_SYN, EV_KEY, EV_REL, EV_ABS] {
        for code in [
            0_u16,
            1,
            7,
            8,
            0x10,
            0x11,
            0x100,
            0x101,
            0x130,
            0x131,
            u16::MAX,
        ] {
            for value in [i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX] {
                let mut map = DialMap::new(2);
                let _ = map.on_event(ev(kind, code, value));
                let _ = map.on_event(ev(kind, code, 0));
            }
        }
    }
}
