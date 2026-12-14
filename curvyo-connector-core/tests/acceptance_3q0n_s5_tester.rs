//! Acceptance tests of slice 5 (keyboard and gamepad arming, `specs/3q0n` S5-C2 to S5-C12) for the
//! pure arm machine, written from the spec and ADR w7dv with an injected clock.

#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::unreadable_literal
)]

use std::time::Duration;

use curvyo_connector_core::{
    ARM_IDLE, DeviceId, DisarmCause, Input, JogDevices, JogOut, MachineFact, PadKey,
};

const KB: DeviceId = DeviceId::Keyboard;
const PAD: DeviceId = DeviceId::Gamepad(0);
const PAD2: DeviceId = DeviceId::Gamepad(1);

fn t(s: u64) -> Duration {
    Duration::from_secs(s)
}

fn snap(id: DeviceId, axes: &[f32], buttons: &[f32]) -> Input {
    let mut b = vec![0.0; 17];
    for (i, v) in buttons.iter().enumerate() {
        b[i] = *v;
    }
    let mut a = vec![0.0; 4];
    for (i, v) in axes.iter().enumerate() {
        a[i] = *v;
    }
    Input::Snapshot {
        id,
        axes: a,
        buttons: b,
    }
}

fn centre(id: DeviceId) -> Input {
    snap(id, &[], &[])
}

fn right(id: DeviceId) -> Input {
    snap(id, &[0.9, 0.0], &[])
}

fn key(k: PadKey, down: bool) -> Input {
    Input::Key { key: k, down }
}

fn presses(out: &[JogOut]) -> usize {
    out.iter()
        .filter(|o| matches!(o, JogOut::Press { .. }))
        .count()
}

fn releases(out: &[JogOut]) -> usize {
    out.iter().filter(|o| matches!(o, JogOut::Release)).count()
}

fn motion(out: &[JogOut]) -> usize {
    out.iter()
        .filter(|o| matches!(o, JogOut::Press { .. } | JogOut::Release | JogOut::StepNext))
        .count()
}

/// A machine with the keyboard armed and pad focused, neutral.
fn armed_keyboard() -> JogDevices {
    let mut m = JogDevices::new();
    m.input(Input::PadFocus { focused: true }, t(0));
    m.input(Input::Arm { id: KB }, t(0));
    m
}

fn armed_pad(id: DeviceId, at: u64) -> JogDevices {
    let mut m = JogDevices::new();
    m.input(Input::Seen { id }, t(at));
    m.input(Input::Arm { id }, t(at));
    m.input(centre(id), t(at));
    m
}

// ---- S5-C2: disarmed never moves
#[test]
fn c2_disarmed_keyboard_and_pad_emit_no_motion() {
    let mut m = JogDevices::new();
    m.input(Input::PadFocus { focused: true }, t(0));
    let keys = [
        PadKey::Up,
        PadKey::Down,
        PadKey::Left,
        PadKey::Right,
        PadKey::ZPlus,
        PadKey::ZMinus,
    ];
    for (i, k) in keys.iter().enumerate() {
        let n = i as u64;
        assert_eq!(motion(&m.input(key(*k, true), t(n))), 0);
        assert_eq!(motion(&m.input(key(*k, false), t(n))), 0);
    }
    for s in [
        right(PAD),
        snap(PAD, &[-1.0, -1.0], &[]),
        snap(PAD, &[0.0, 0.0, 0.0, 1.0], &[]),
        snap(PAD, &[], &[1.0; 17]),
        snap(PAD, &[f32::NAN, f32::INFINITY], &[]),
        centre(PAD),
    ] {
        assert_eq!(motion(&m.input(s, t(9))), 0);
    }
    assert!(m.holder().is_none());
}

#[test]
fn c2_pad_held_at_full_deflection_while_arming_moves_nothing_until_neutral() {
    let mut m = JogDevices::new();
    m.input(right(PAD), t(0));
    m.input(Input::Arm { id: PAD }, t(1));
    for s in 2..8 {
        assert_eq!(
            motion(&m.input(right(PAD), t(s))),
            0,
            "replay at full deflection"
        );
    }
    assert!(m.holder().is_none());
    // back to neutral once, then a deflection works
    m.input(centre(PAD), t(9));
    assert_eq!(presses(&m.input(right(PAD), t(10))), 1);
}

#[test]
fn c2_after_every_disarm_cause_nothing_moves_and_nothing_rearms() {
    let facts = [
        MachineFact::Stop,
        MachineFact::JobStarted,
        MachineFact::Hold,
        MachineFact::Alarm,
        MachineFact::Lost,
        MachineFact::MachineChanged,
    ];
    let mut inputs: Vec<Input> = facts.iter().map(|f| Input::Machine { fact: *f }).collect();
    inputs.push(Input::WindowBlur);
    inputs.push(Input::PaneBlur);
    inputs.push(Input::Disarm { id: KB });
    inputs.push(Input::Gone { id: KB });
    for cause in inputs {
        let mut m = armed_keyboard();
        m.input(Input::Seen { id: PAD }, t(0));
        m.input(Input::Arm { id: PAD }, t(0));
        m.input(centre(PAD), t(0));
        m.input(cause.clone(), t(1));
        m.input(Input::PadFocus { focused: true }, t(1));
        assert_eq!(
            motion(&m.input(key(PadKey::Up, true), t(2))),
            0,
            "{cause:?}"
        );
        assert_eq!(
            motion(&m.input(key(PadKey::Up, false), t(2))),
            0,
            "{cause:?}"
        );
        let moved = motion(&m.input(right(PAD), t(3)));
        let is_gone_kb = matches!(cause, Input::Gone { id } if id == KB)
            || matches!(cause, Input::Disarm { id } if id == KB);
        if !is_gone_kb {
            assert_eq!(moved, 0, "pad after {cause:?}");
        }
        for v in m.view(t(4)) {
            if is_gone_kb && v.id == PAD {
                continue;
            }
            assert!(!v.armed, "{cause:?} {v:?}");
        }
    }
}

#[test]
fn c2_disarmed_after_idle_ten_minutes() {
    let mut m = armed_keyboard();
    assert_eq!(m.input(Input::Tick, t(599)), Vec::<JogOut>::new());
    assert!(m.view(t(599))[0].armed, "9:59 still armed");
    let out = m.input(Input::Tick, t(600));
    assert!(
        out.contains(&JogOut::Disarmed {
            id: KB,
            cause: DisarmCause::Idle
        }),
        "{out:?}"
    );
    assert!(!m.view(t(600))[0].armed);
    assert_eq!(motion(&m.input(key(PadKey::Up, true), t(601))), 0);
    assert_eq!(ARM_IDLE, t(600));
}

// ---- S5-C3: arming moves nothing, per device
#[test]
fn c3_arming_one_device_does_not_arm_the_other() {
    let mut m = JogDevices::new();
    m.input(Input::PadFocus { focused: true }, t(0));
    m.input(Input::Seen { id: PAD }, t(0));
    m.input(Input::Arm { id: PAD }, t(0));
    m.input(centre(PAD), t(0));
    let v = m.view(t(0));
    assert!(v.iter().find(|d| d.id == PAD).unwrap().armed);
    assert!(!v.iter().find(|d| d.id == KB).unwrap().armed);
    assert_eq!(motion(&m.input(key(PadKey::Up, true), t(1))), 0);
    let mut m = armed_keyboard();
    m.input(Input::Seen { id: PAD }, t(0));
    assert_eq!(motion(&m.input(right(PAD), t(1))), 0);
    assert!(
        !m.view(t(1))
            .iter()
            .find(|d| d.id == PAD)
            .is_some_and(|d| d.armed)
    );
}

#[test]
fn c3_key_already_down_at_arming_moves_nothing_until_released() {
    let mut m = JogDevices::new();
    m.input(Input::PadFocus { focused: true }, t(0));
    m.input(key(PadKey::Up, true), t(0));
    assert!(
        m.input(Input::Arm { id: KB }, t(1))
            .iter()
            .all(|o| motion(std::slice::from_ref(o)) == 0)
    );
    assert!(m.holder().is_none());
    assert_eq!(motion(&m.input(key(PadKey::Up, false), t(2))), 0);
    assert_eq!(presses(&m.input(key(PadKey::Up, true), t(3))), 1);
    assert_eq!(releases(&m.input(key(PadKey::Up, false), t(4))), 1);
}

#[test]
fn c3_button_down_at_arming_moves_nothing_until_neutral() {
    let mut m = JogDevices::new();
    m.input(
        snap(PAD, &[], &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
        t(0),
    );
    m.input(Input::Arm { id: PAD }, t(1));
    let out = m.input(
        snap(PAD, &[], &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
        t(2),
    );
    assert_eq!(motion(&out), 0);
    m.input(centre(PAD), t(3));
    assert_eq!(
        presses(&m.input(
            snap(PAD, &[], &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
            t(4)
        )),
        1
    );
}

// ---- S5-C4 / S5-C6: one jog at a time, dominant axis, deadzone, one release
#[test]
fn c4_deadzone_and_noise_never_start_a_jog() {
    let mut m = armed_pad(PAD, 0);
    for (i, v) in [0.01_f32, 0.05, 0.10, -0.11, 0.119].iter().enumerate() {
        assert_eq!(
            motion(&m.input(snap(PAD, &[*v, -*v], &[]), t(1 + i as u64))),
            0,
            "{v}"
        );
    }
    for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(motion(&m.input(snap(PAD, &[v, v], &[]), t(9))), 0);
    }
    assert!(m.holder().is_none());
}

#[test]
fn c4_c6_stick_press_then_deadzone_return_releases_exactly_once() {
    let mut m = armed_pad(PAD, 0);
    let out = m.input(right(PAD), t(1));
    assert_eq!(out, vec![JogOut::Press { key: PadKey::Right }]);
    assert_eq!(
        motion(&m.input(right(PAD), t(2))),
        0,
        "same deflection repeats nothing"
    );
    assert_eq!(releases(&m.input(snap(PAD, &[0.05, 0.0], &[]), t(3))), 1);
    assert_eq!(motion(&m.input(centre(PAD), t(4))), 0);
    assert!(m.holder().is_none());
}

#[test]
fn c4_diagonal_picks_one_axis_without_flip_flop() {
    let mut m = armed_pad(PAD, 0);
    let first = m.input(snap(PAD, &[0.70, 0.71], &[]), t(1));
    assert_eq!(presses(&first), 1);
    let mut total = 0;
    // wiggle around 45 degrees
    for (i, (x, y)) in [
        (0.71, 0.70),
        (0.70, 0.72),
        (0.72, 0.70),
        (0.69, 0.71),
        (0.71, 0.69),
    ]
    .iter()
    .enumerate()
    {
        total += motion(&m.input(snap(PAD, &[*x, *y], &[]), t(2 + i as u64)));
    }
    assert_eq!(total, 0, "no flip-flop around 45 degrees");
    // a clearly different axis eventually takes over and the old one is released first
    let out = m.input(snap(PAD, &[0.95, 0.0], &[]), t(9));
    assert_eq!(releases(&out), 1);
    assert_eq!(presses(&out), 1);
    assert_eq!(m.holder(), Some((PAD, PadKey::Right)));
}

#[test]
fn c4_one_jog_at_a_time_over_devices() {
    let mut m = armed_keyboard();
    m.input(Input::Seen { id: PAD }, t(0));
    m.input(Input::Arm { id: PAD }, t(0));
    m.input(centre(PAD), t(0));
    assert_eq!(presses(&m.input(key(PadKey::Up, true), t(1))), 1);
    assert_eq!(m.holder(), Some((KB, PadKey::Up)));
    // the pad presses while the keyboard holds: nothing
    assert_eq!(motion(&m.input(right(PAD), t(2))), 0);
    assert_eq!(m.holder(), Some((KB, PadKey::Up)));
    // keyboard releases: exactly one release; the pad's wait must not start a jog by itself
    let out = m.input(key(PadKey::Up, false), t(4));
    assert_eq!(releases(&out), 1);
    assert_eq!(
        presses(&out),
        0,
        "a waiting device does not take over by itself"
    );
    // the pad has to go neutral once, then it can jog
    m.input(centre(PAD), t(5));
    assert_eq!(presses(&m.input(right(PAD), t(6))), 1);
    assert_eq!(m.holder(), Some((PAD, PadKey::Right)));
    // and now the keyboard waits
    assert_eq!(motion(&m.input(key(PadKey::Down, true), t(7))), 0);
}

#[test]
fn c4_two_keys_down_one_released() {
    let mut m = armed_keyboard();
    assert_eq!(presses(&m.input(key(PadKey::Up, true), t(1))), 1);
    // a second key: at most one jog at a time, presses and releases stay balanced
    let mut held = 1_i32;
    for (k, down, at) in [
        (PadKey::Right, true, 2),
        (PadKey::Right, false, 3),
        (PadKey::Up, false, 4),
    ] {
        let out = m.input(key(k, down), t(at));
        held += presses(&out) as i32 - releases(&out) as i32;
        assert!((0..=1).contains(&held), "{out:?} held={held}");
        assert_eq!(held == 1, m.holder().is_some(), "{out:?}");
    }
    assert!(m.holder().is_none());
    assert_eq!(held, 0, "everything released at the end");
}

#[test]
fn c4_start_and_back_buttons_do_nothing() {
    let mut m = armed_pad(PAD, 0);
    for b in [8usize, 9, 16] {
        let mut buttons = vec![0.0; 17];
        buttons[b] = 1.0;
        assert_eq!(
            motion(&m.input(
                Input::Snapshot {
                    id: PAD,
                    axes: vec![0.0; 4],
                    buttons
                },
                t(1)
            )),
            0,
            "button {b}"
        );
        m.input(centre(PAD), t(2));
    }
}

// ---- S5-C5: keyboard needs pad focus
#[test]
fn c5_keyboard_without_pad_focus_never_jogs() {
    let mut m = JogDevices::new();
    m.input(Input::Arm { id: KB }, t(0));
    assert_eq!(motion(&m.input(key(PadKey::Up, true), t(1))), 0);
    assert_eq!(motion(&m.input(key(PadKey::Up, false), t(1))), 0);
    m.input(Input::PadFocus { focused: true }, t(2));
    assert_eq!(presses(&m.input(key(PadKey::Up, true), t(3))), 1);
    // focus leaves the cells while held: ends with exactly one release
    let out = m.input(Input::PadFocus { focused: false }, t(4));
    assert_eq!(releases(&out), 1, "{out:?}");
    assert_eq!(motion(&m.input(key(PadKey::Up, false), t(5))), 0);
    assert_eq!(motion(&m.input(key(PadKey::Left, true), t(6))), 0);
}

// ---- S5-C7 / C9: disarm causes release exactly once
#[test]
fn c7_c9_every_all_device_cause_releases_once_and_disarms_everything() {
    let mut inputs = vec![Input::WindowBlur, Input::PaneBlur];
    for f in [
        MachineFact::Stop,
        MachineFact::JobStarted,
        MachineFact::Hold,
        MachineFact::Alarm,
        MachineFact::Lost,
        MachineFact::MachineChanged,
    ] {
        inputs.push(Input::Machine { fact: f });
    }
    for cause in inputs {
        let mut m = armed_keyboard();
        m.input(Input::Seen { id: PAD }, t(0));
        m.input(Input::Arm { id: PAD }, t(0));
        m.input(centre(PAD), t(0));
        assert_eq!(presses(&m.input(key(PadKey::Up, true), t(1))), 1);
        let out = m.input(cause.clone(), t(2));
        assert_eq!(releases(&out), 1, "{cause:?} {out:?}");
        let disarmed = out
            .iter()
            .filter(|o| matches!(o, JogOut::Disarmed { .. }))
            .count();
        assert_eq!(disarmed, 2, "{cause:?} {out:?}");
        assert!(m.view(t(2)).iter().all(|d| !d.armed));
        assert!(m.holder().is_none());
        // nothing re-arms and the late key-up / ticks produce nothing
        assert_eq!(motion(&m.input(key(PadKey::Up, false), t(3))), 0);
        assert_eq!(m.input(Input::Tick, t(4)), Vec::<JogOut>::new());
        assert_eq!(motion(&m.input(centre(PAD), t(5))), 0);
        assert!(m.view(t(5)).iter().all(|d| !d.armed));
    }
}

#[test]
fn c7_blur_while_idle_armed_does_not_release() {
    let mut m = armed_keyboard();
    let out = m.input(Input::WindowBlur, t(1));
    assert_eq!(releases(&out), 0);
}

#[test]
fn c7_key_up_lost_by_blur_ends_the_jog_and_a_stale_key_does_not_resume() {
    let mut m = armed_keyboard();
    m.input(key(PadKey::Up, true), t(1));
    assert_eq!(releases(&m.input(Input::WindowBlur, t(2))), 1);
    // return: refocus and re-arm; the stale key (never reported up) must not jog
    m.input(Input::PadFocus { focused: true }, t(3));
    m.input(Input::Arm { id: KB }, t(3));
    assert_eq!(
        motion(&m.input(key(PadKey::Up, true), t(4))),
        0,
        "stale key still counted as down?"
    );
}

// ---- S5-C8: device gone
#[test]
fn c8_gone_disarms_that_device_only_and_releases_its_jog() {
    let mut m = armed_keyboard();
    m.input(Input::Seen { id: PAD }, t(0));
    m.input(Input::Arm { id: PAD }, t(0));
    m.input(centre(PAD), t(0));
    assert_eq!(presses(&m.input(right(PAD), t(1))), 1);
    let out = m.input(Input::Gone { id: PAD }, t(2));
    assert_eq!(releases(&out), 1);
    assert!(out.contains(&JogOut::Disarmed {
        id: PAD,
        cause: DisarmCause::DeviceGone
    }));
    let v = m.view(t(2));
    assert!(
        v.iter().find(|d| d.id == KB).unwrap().armed,
        "keyboard stays armed"
    );
    let p = v.iter().find(|d| d.id == PAD).unwrap();
    assert!(!p.armed && !p.present);
    assert_eq!(
        presses(&m.input(key(PadKey::Up, true), t(3))),
        1,
        "keyboard still jogs"
    );
    // reconnect does not re-arm
    m.input(Input::Seen { id: PAD }, t(4));
    m.input(centre(PAD), t(4));
    assert_eq!(motion(&m.input(right(PAD), t(5))), 0);
}

#[test]
fn c8_gone_of_a_device_that_does_not_hold_releases_nothing() {
    let mut m = armed_keyboard();
    m.input(Input::Seen { id: PAD2 }, t(0));
    m.input(Input::Arm { id: PAD2 }, t(0));
    m.input(centre(PAD2), t(0));
    m.input(key(PadKey::Up, true), t(1));
    let out = m.input(Input::Gone { id: PAD2 }, t(2));
    assert_eq!(releases(&out), 0);
    assert_eq!(m.holder(), Some((KB, PadKey::Up)));
}

// ---- S5-C9 / C11: blocked
#[test]
fn c11_blocked_refuses_arm_and_job_start_then_unblock_does_not_arm() {
    let mut m = JogDevices::new();
    m.input(Input::PadFocus { focused: true }, t(0));
    m.input(Input::Blocked { blocked: true }, t(0));
    m.input(Input::Arm { id: KB }, t(1));
    assert!(!m.view(t(1))[0].armed);
    assert_eq!(motion(&m.input(key(PadKey::Up, true), t(2))), 0);
    m.input(key(PadKey::Up, false), t(2));
    m.input(Input::Blocked { blocked: false }, t(3));
    assert!(!m.view(t(3))[0].armed, "unblocking never arms");
    assert_eq!(motion(&m.input(key(PadKey::Up, true), t(4))), 0);
}

// ---- S5-C10: idle clock
#[test]
fn c10_idle_boundary_activity_resets_only_own_clock() {
    let mut m = armed_keyboard();
    m.input(Input::Seen { id: PAD }, t(0));
    m.input(Input::Arm { id: PAD }, t(0));
    m.input(centre(PAD), t(0));
    // keyboard activity at 5:00 restarts the keyboard only
    m.input(key(PadKey::Up, true), t(300));
    m.input(key(PadKey::Up, false), t(301));
    let out = m.input(Input::Tick, t(600));
    assert!(
        out.contains(&JogOut::Disarmed {
            id: PAD,
            cause: DisarmCause::Idle
        }),
        "{out:?}"
    );
    assert!(!out.contains(&JogOut::Disarmed {
        id: KB,
        cause: DisarmCause::Idle
    }));
    assert!(m.view(t(600)).iter().find(|d| d.id == KB).unwrap().armed);
    // 10 min after the last key input (301) the keyboard goes
    let out = m.input(Input::Tick, t(901));
    assert!(
        out.contains(&JogOut::Disarmed {
            id: KB,
            cause: DisarmCause::Idle
        }),
        "{out:?}"
    );
}

#[test]
fn c10_last_minute_countdown() {
    let m = armed_keyboard();
    assert_eq!(m.view(t(539))[0].disarms_in, None);
    assert_eq!(m.view(t(552))[0].disarms_in, Some(48));
}

#[test]
fn c10_idle_disarm_releases_a_held_jog() {
    // a key held without further input for 10 minutes: whatever counts as activity, the jog
    // must end exactly once when the device is disarmed
    let mut m = armed_keyboard();
    m.input(key(PadKey::Up, true), t(1));
    let mut rel = 0;
    let mut dis = false;
    for s in (60..=1300).step_by(60) {
        let out = m.input(Input::Tick, t(s));
        rel += releases(&out);
        dis |= out.iter().any(|o| matches!(o, JogOut::Disarmed { .. }));
    }
    assert!(dis, "held key never ends the idle disarm");
    assert_eq!(rel, 1);
    assert!(m.holder().is_none());
}

#[test]
fn c10_stick_held_deflected_repeated_snapshots_count_as_activity() {
    let mut m = armed_pad(PAD, 0);
    m.input(right(PAD), t(1));
    for s in (30..=1000).step_by(30) {
        let out = m.input(right(PAD), t(s));
        assert!(
            !out.iter().any(|o| matches!(o, JogOut::Disarmed { .. })),
            "disarmed at {s} while held"
        );
    }
}

// ---- property-ish: disarmed never emits, any sequence
#[test]
fn disarmed_machine_never_emits_motion_for_pseudo_random_inputs() {
    let mut seed = 0x1234_5678_u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as u32
    };
    let keys = [
        PadKey::Up,
        PadKey::Down,
        PadKey::Left,
        PadKey::Right,
        PadKey::ZPlus,
        PadKey::ZMinus,
    ];
    let mut m = JogDevices::new();
    for i in 0..5000_u64 {
        let r = next();
        let input = match r % 8 {
            0 => key(keys[(r as usize / 8) % 6], r % 16 < 8),
            1 => snap(
                PAD,
                &[
                    (next() % 201) as f32 / 100.0 - 1.0,
                    (next() % 201) as f32 / 100.0 - 1.0,
                    0.0,
                    0.0,
                ],
                &[],
            ),
            2 => Input::PadFocus {
                focused: r % 3 == 0,
            },
            3 => Input::Tick,
            4 => Input::Seen { id: PAD },
            5 => Input::WindowBlur,
            6 => Input::Gone { id: PAD },
            _ => centre(PAD),
        };
        assert_eq!(motion(&m.input(input, t(i))), 0);
    }
}
