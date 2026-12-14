//! Table tests of the arm machine (`specs/3q0n` S5-C2 to S5-C11) with an injected clock.

use std::time::Duration;

use super::*;
use crate::jog_gamepad::{StepButton, XyFrom, ZFrom};

const PAD: DeviceId = DeviceId::Gamepad(0);
const PAD2: DeviceId = DeviceId::Gamepad(1);
const KB: DeviceId = DeviceId::Keyboard;

fn at(secs: u64) -> Duration {
    Duration::from_secs(secs)
}

/// A snapshot with the left stick at `(x, y)` and the other 16 buttons released.
fn stick(id: DeviceId, x: f32, y: f32) -> Input {
    Input::Snapshot {
        id,
        axes: vec![x, y, 0.0, 0.0],
        buttons: vec![0.0; 17],
    }
}

fn buttons(id: DeviceId, pressed: &[usize]) -> Input {
    let mut b = vec![0.0; 17];
    for &i in pressed {
        b[i] = 1.0;
    }
    Input::Snapshot {
        id,
        axes: vec![0.0; 4],
        buttons: b,
    }
}

fn armed_pad() -> JogDevices {
    let mut d = JogDevices::new();
    d.input(Input::Seen { id: PAD }, at(0));
    d.input(Input::Arm { id: PAD }, at(0));
    // The first neutral snapshot opens the device.
    d.input(stick(PAD, 0.0, 0.0), at(0));
    d
}

fn armed_keyboard() -> JogDevices {
    let mut d = JogDevices::new();
    d.input(Input::Arm { id: KB }, at(0));
    d.input(Input::PadFocus { focused: true }, at(0));
    d
}

fn key(key: PadKey, down: bool) -> Input {
    Input::Key { key, down }
}

fn press(key: PadKey) -> Vec<JogOut> {
    vec![JogOut::Press { key }]
}

#[test]
fn s5_c02_nothing_is_emitted_while_no_device_is_armed() {
    let mut d = JogDevices::new();
    d.input(Input::Seen { id: PAD }, at(0));
    d.input(Input::PadFocus { focused: true }, at(0));
    let inputs = [
        stick(PAD, 1.0, 0.0),
        stick(PAD, 0.0, -1.0),
        buttons(PAD, &[12, 7, 0]),
        key(PadKey::Up, true),
        key(PadKey::ZPlus, true),
        key(PadKey::Up, false),
        Input::Tick,
    ];
    for input in inputs {
        assert_eq!(d.input(input, at(5)), vec![]);
    }
    assert_eq!(d.holder(), None);
}

#[test]
fn s5_c02_a_full_deflection_held_while_arming_emits_nothing_at_every_snapshot() {
    let mut d = JogDevices::new();
    d.input(Input::Seen { id: PAD }, at(0));
    d.input(stick(PAD, 1.0, 0.0), at(0));
    assert_eq!(d.input(Input::Arm { id: PAD }, at(1)), vec![]);
    for t in 1..20 {
        assert_eq!(d.input(stick(PAD, 1.0, 0.0), at(t)), vec![]);
    }
    assert!(d.view(at(20))[1].waiting);
}

#[test]
fn s5_c03_arming_one_device_arms_only_that_device() {
    let mut d = JogDevices::new();
    d.input(Input::Seen { id: PAD }, at(0));
    d.input(Input::Arm { id: PAD }, at(0));
    let view = d.view(at(0));
    assert!(!view[0].armed, "the keyboard stays disarmed");
    assert!(view[1].armed);
    d.input(Input::Arm { id: KB }, at(0));
    d.input(Input::Disarm { id: PAD }, at(0));
    let view = d.view(at(0));
    assert!(
        view[0].armed && !view[1].armed,
        "disarming one leaves the other"
    );
}

#[test]
fn s5_c03_a_stick_deflected_at_arming_moves_only_after_it_returned_to_centre() {
    let mut d = JogDevices::new();
    d.input(Input::Seen { id: PAD }, at(0));
    d.input(stick(PAD, 0.0, -1.0), at(0));
    d.input(Input::Arm { id: PAD }, at(0));
    assert_eq!(d.input(stick(PAD, 0.0, -1.0), at(1)), vec![]);
    assert_eq!(
        d.input(stick(PAD, 0.0, -0.3), at(2)),
        vec![],
        "not yet at centre"
    );
    assert_eq!(
        d.input(stick(PAD, 0.0, 0.05), at(3)),
        vec![],
        "inside the deadzone is centre"
    );
    assert_eq!(d.input(stick(PAD, 0.0, -1.0), at(4)), press(PadKey::Up));
}

#[test]
fn s5_c03_arming_a_gamepad_with_the_step_button_down_waits_for_its_release() {
    let mut d = JogDevices::new();
    d.input(Input::Seen { id: PAD }, at(0));
    d.input(buttons(PAD, &[0]), at(0));
    d.input(Input::Arm { id: PAD }, at(0));
    assert_eq!(
        d.input(buttons(PAD, &[0]), at(1)),
        vec![],
        "no step from a button held at arming"
    );
    d.input(buttons(PAD, &[]), at(2));
    assert_eq!(d.input(buttons(PAD, &[0]), at(3)), vec![JogOut::StepNext]);
    // A D-pad that is not the mapped source is no input.
    assert_eq!(d.input(buttons(PAD, &[12]), at(4)), vec![]);
}

#[test]
fn s5_c03_keys_held_at_arming_do_nothing_until_all_are_up() {
    let mut d = JogDevices::new();
    d.input(Input::PadFocus { focused: true }, at(0));
    d.input(key(PadKey::Left, true), at(0));
    d.input(Input::Arm { id: KB }, at(1));
    assert!(d.view(at(1))[0].waiting);
    assert_eq!(d.input(key(PadKey::Up, true), at(2)), vec![]);
    assert_eq!(d.input(key(PadKey::Left, false), at(3)), vec![]);
    assert_eq!(d.input(key(PadKey::Up, false), at(4)), vec![]);
    assert!(!d.view(at(4))[0].waiting);
    assert_eq!(
        d.input(key(PadKey::Right, true), at(5)),
        press(PadKey::Right)
    );
}

#[test]
fn s5_c04_the_stick_holds_its_dominant_axis_only() {
    let table: [(f32, f32, Option<PadKey>); 7] = [
        (0.9, 0.3, Some(PadKey::Right)),
        (-0.9, 0.3, Some(PadKey::Left)),
        (0.3, 0.9, Some(PadKey::Down)),
        (0.3, -0.9, Some(PadKey::Up)),
        (0.05, 0.08, None),
        (0.5, 0.0, Some(PadKey::Right)),
        (0.0, 0.2, Some(PadKey::Down)),
    ];
    for (x, y, expected) in table {
        let mut d = armed_pad();
        d.input(stick(PAD, x, y), at(1));
        assert_eq!(d.holder().map(|h| h.1), expected, "stick ({x}, {y})");
    }
}

#[test]
fn s5_c04_a_stick_near_the_diagonal_keeps_its_axis() {
    let mut d = armed_pad();
    assert_eq!(d.input(stick(PAD, 0.9, 0.5), at(1)), press(PadKey::Right));
    assert_eq!(
        d.input(stick(PAD, 0.7, 0.8), at(2)),
        vec![],
        "still the same axis"
    );
    assert_eq!(
        d.input(stick(PAD, 0.3, 0.9), at(3)),
        vec![JogOut::Release, JogOut::Press { key: PadKey::Down }]
    );
}

#[test]
fn s5_c04_dpad_triggers_and_right_stick_map_as_the_ux_notes_say() {
    let mut d = armed_pad();
    let dpad = Mapping {
        xy: XyFrom::DPad,
        ..Mapping::default()
    };
    d.input(
        Input::SetMapping {
            id: PAD,
            mapping: dpad,
        },
        at(0),
    );
    assert_eq!(d.input(buttons(PAD, &[15]), at(1)), press(PadKey::Right));
    d.input(buttons(PAD, &[]), at(2));
    assert_eq!(
        d.input(buttons(PAD, &[7]), at(3)),
        press(PadKey::ZPlus),
        "right trigger is Z up"
    );
    d.input(buttons(PAD, &[]), at(4));
    assert_eq!(d.input(buttons(PAD, &[6]), at(5)), press(PadKey::ZMinus));
    d.input(buttons(PAD, &[]), at(6));
    let map = Mapping {
        xy: XyFrom::DPad,
        z: ZFrom::RightStick,
        deadzone: 0.2,
        step: StepButton::B,
    };
    d.input(
        Input::SetMapping {
            id: PAD,
            mapping: map,
        },
        at(6),
    );
    // The left stick no longer jogs; the right stick's y does, up is negative.
    assert_eq!(d.input(stick(PAD, 1.0, 0.0), at(7)), vec![]);
    let right_up = Input::Snapshot {
        id: PAD,
        axes: vec![0.0, 0.0, 0.0, -0.9],
        buttons: vec![0.0; 17],
    };
    d.input(stick(PAD, 0.0, 0.0), at(7));
    assert_eq!(d.input(right_up, at(8)), press(PadKey::ZPlus));
}

#[test]
fn s5_c04_the_deadzone_is_held_to_its_range() {
    let wide = Mapping {
        deadzone: 0.9,
        ..Mapping::default()
    }
    .clamped();
    let narrow = Mapping {
        deadzone: 0.0,
        ..Mapping::default()
    }
    .clamped();
    let nan = Mapping {
        deadzone: f32::NAN,
        ..Mapping::default()
    }
    .clamped();
    assert!((wide.deadzone - 0.5).abs() < f32::EPSILON);
    assert!((narrow.deadzone - 0.05).abs() < f32::EPSILON);
    assert!((nan.deadzone - 0.12).abs() < f32::EPSILON);
}

#[test]
fn s5_c04_the_step_button_asks_for_the_next_step_once_per_press_and_never_stops_a_job() {
    let mut d = armed_pad();
    assert_eq!(d.input(buttons(PAD, &[0]), at(1)), vec![JogOut::StepNext]);
    assert_eq!(
        d.input(buttons(PAD, &[0]), at(2)),
        vec![],
        "held is not a second press"
    );
    d.input(buttons(PAD, &[]), at(3));
    assert_eq!(d.input(buttons(PAD, &[0]), at(4)), vec![JogOut::StepNext]);
    // Start (9) and Back (8) are not mapped to anything.
    d.input(buttons(PAD, &[]), at(5));
    assert_eq!(d.input(buttons(PAD, &[8, 9]), at(6)), vec![]);
}

#[test]
fn s5_c04_one_jog_is_held_at_a_time_over_all_devices() {
    let mut d = armed_pad();
    d.input(Input::Seen { id: PAD2 }, at(0));
    d.input(Input::Arm { id: PAD2 }, at(0));
    d.input(stick(PAD2, 0.0, 0.0), at(0));
    assert_eq!(d.input(stick(PAD, 1.0, 0.0), at(1)), press(PadKey::Right));
    assert_eq!(
        d.input(stick(PAD2, 0.0, 1.0), at(2)),
        vec![],
        "the second device waits"
    );
    assert_eq!(d.holder(), Some((PAD, PadKey::Right)));
    // When the first lets go the second does not start by itself: it must return to centre.
    assert_eq!(d.input(stick(PAD, 0.0, 0.0), at(3)), vec![JogOut::Release]);
    assert_eq!(d.input(stick(PAD2, 0.0, 1.0), at(4)), vec![]);
    d.input(stick(PAD2, 0.0, 0.0), at(5));
    assert_eq!(d.input(stick(PAD2, 0.0, 1.0), at(6)), press(PadKey::Down));
}

#[test]
fn s5_c05_keys_jog_only_while_the_pad_is_focused_and_the_keyboard_armed() {
    let mut d = JogDevices::new();
    d.input(Input::Arm { id: KB }, at(0));
    assert_eq!(
        d.input(key(PadKey::Up, true), at(1)),
        vec![],
        "armed but the pad is not focused"
    );
    d.input(key(PadKey::Up, false), at(1));
    d.input(Input::PadFocus { focused: true }, at(2));
    assert_eq!(
        d.input(key(PadKey::ZMinus, true), at(3)),
        press(PadKey::ZMinus)
    );
    assert_eq!(
        d.input(Input::PadFocus { focused: false }, at(4)),
        vec![JogOut::Release],
        "the focus leaving the cells ends the jog"
    );
}

#[test]
fn s5_c05_a_key_down_when_the_focus_arrives_waits_for_its_release() {
    let mut d = JogDevices::new();
    d.input(Input::Arm { id: KB }, at(0));
    d.input(key(PadKey::Up, true), at(1));
    assert_eq!(d.input(Input::PadFocus { focused: true }, at(2)), vec![]);
    assert_eq!(d.input(key(PadKey::Up, false), at(3)), vec![]);
    assert_eq!(d.input(key(PadKey::Up, true), at(4)), press(PadKey::Up));
}

#[test]
fn s5_c06_releasing_a_key_or_a_stick_releases_exactly_once() {
    let mut d = armed_keyboard();
    assert_eq!(d.input(key(PadKey::Left, true), at(1)), press(PadKey::Left));
    assert_eq!(
        d.input(key(PadKey::Left, true), at(1)),
        vec![],
        "key repeat"
    );
    assert_eq!(
        d.input(key(PadKey::Left, false), at(2)),
        vec![JogOut::Release]
    );
    assert_eq!(d.input(key(PadKey::Left, false), at(2)), vec![]);
    let mut p = armed_pad();
    p.input(stick(PAD, 0.0, 1.0), at(1));
    assert_eq!(
        p.input(stick(PAD, 0.0, 0.1), at(2)),
        vec![JogOut::Release],
        "inside the deadzone"
    );
    assert_eq!(p.input(stick(PAD, 0.0, 0.0), at(3)), vec![]);
}

#[test]
fn s5_c07_a_blur_disarms_every_device_and_ends_the_jog() {
    for blur in [Input::WindowBlur, Input::PaneBlur] {
        let mut d = armed_pad();
        d.input(Input::Arm { id: KB }, at(0));
        d.input(stick(PAD, 1.0, 0.0), at(1));
        let out = d.input(blur.clone(), at(2));
        let cause = if blur == Input::WindowBlur {
            DisarmCause::WindowBlur
        } else {
            DisarmCause::PaneBlur
        };
        assert_eq!(
            out,
            vec![
                JogOut::Release,
                JogOut::Disarmed { id: KB, cause },
                JogOut::Disarmed { id: PAD, cause },
            ]
        );
        assert!(d.view(at(2)).iter().all(|v| !v.armed));
        assert_eq!(
            d.input(stick(PAD, 1.0, 0.0), at(3)),
            vec![],
            "nothing re-arms by itself"
        );
    }
}

#[test]
fn s5_c08_a_lost_device_disarms_that_device_only_and_ends_its_jog() {
    let mut d = armed_pad();
    d.input(Input::Arm { id: KB }, at(0));
    d.input(stick(PAD, 1.0, 0.0), at(1));
    let out = d.input(Input::Gone { id: PAD }, at(2));
    assert_eq!(
        out,
        vec![
            JogOut::Disarmed {
                id: PAD,
                cause: DisarmCause::DeviceGone
            },
            JogOut::Release,
        ]
    );
    let view = d.view(at(2));
    assert!(view[0].armed, "the keyboard stays armed");
    assert!(!view[1].present && !view[1].armed);
    // A lost device cannot be armed again until it is seen.
    d.input(Input::Arm { id: PAD }, at(3));
    assert!(!d.view(at(3))[1].armed);
}

#[test]
fn s5_c09_stop_job_hold_alarm_loss_and_a_changed_machine_disarm_everything() {
    let facts = [
        (MachineFact::Stop, DisarmCause::Stop),
        (MachineFact::JobStarted, DisarmCause::JobStarted),
        (MachineFact::Hold, DisarmCause::Hold),
        (MachineFact::Alarm, DisarmCause::Alarm),
        (MachineFact::Lost, DisarmCause::Lost),
        (MachineFact::MachineChanged, DisarmCause::MachineChanged),
    ];
    for (fact, cause) in facts {
        let mut d = armed_pad();
        d.input(Input::Arm { id: KB }, at(0));
        d.input(stick(PAD, 0.0, 1.0), at(1));
        let out = d.input(Input::Machine { fact }, at(2));
        assert_eq!(out[0], JogOut::Release, "{fact:?}");
        assert!(out.contains(&JogOut::Disarmed { id: PAD, cause }));
        assert!(out.contains(&JogOut::Disarmed { id: KB, cause }));
        assert!(
            d.view(at(2))
                .iter()
                .all(|v| !v.armed && v.cause != Some(DisarmCause::User))
        );
        assert_eq!(
            d.view(at(2))[1].cause,
            Some(cause),
            "the cause stays until the next arm"
        );
    }
}

#[test]
fn s5_c10_ten_idle_minutes_disarm_one_device_and_input_restarts_only_its_clock() {
    let mut d = armed_pad();
    d.input(Input::Arm { id: KB }, at(0));
    d.input(Input::PadFocus { focused: true }, at(0));
    // The pad jogs at minute 9; the keyboard does nothing.
    d.input(stick(PAD, 1.0, 0.0), at(540));
    d.input(stick(PAD, 0.0, 0.0), at(541));
    assert_eq!(d.input(Input::Tick, at(599)), vec![]);
    assert_eq!(
        d.input(Input::Tick, at(600)),
        vec![JogOut::Disarmed {
            id: KB,
            cause: DisarmCause::Idle
        }]
    );
    assert!(d.view(at(600))[1].armed, "the pad was used and stays");
    assert_eq!(
        d.input(Input::Tick, at(1140)),
        vec![JogOut::Disarmed {
            id: PAD,
            cause: DisarmCause::Idle
        }]
    );
}

#[test]
fn s5_c10_the_last_minute_counts_down_and_a_held_jog_keeps_the_device_armed() {
    let mut d = armed_pad();
    assert_eq!(d.view(at(539))[1].disarms_in, None);
    assert_eq!(d.view(at(540))[1].disarms_in, Some(60));
    assert_eq!(d.view(at(552))[1].disarms_in, Some(48));
    d.input(stick(PAD, 1.0, 0.0), at(590));
    for t in (591..1500).step_by(30) {
        assert_eq!(
            d.input(stick(PAD, 1.0, 0.0), at(t)),
            vec![],
            "a held stick is input"
        );
        assert_eq!(d.input(Input::Tick, at(t)), vec![]);
    }
}

#[test]
fn s5_c10_an_idle_disarm_ends_a_held_jog_first() {
    let mut d = armed_keyboard();
    d.input(key(PadKey::Up, true), at(1));
    // No further key event: the jog is held with no input for ten minutes (a lost key-up).
    let out = d.input(Input::Tick, at(601));
    assert_eq!(
        out,
        vec![
            JogOut::Release,
            JogOut::Disarmed {
                id: KB,
                cause: DisarmCause::Idle
            }
        ]
    );
}

#[test]
fn s5_c11_arm_is_refused_while_blocked_and_a_device_armed_before_the_block_is_disarmed_by_it() {
    let mut d = JogDevices::new();
    d.input(Input::Seen { id: PAD }, at(0));
    d.input(Input::Blocked { blocked: true }, at(0));
    d.input(Input::Arm { id: PAD }, at(1));
    d.input(Input::Arm { id: KB }, at(1));
    assert!(d.view(at(1)).iter().all(|v| !v.armed));
    // A tool-change hold opens arming again; only a device armed after that jogs.
    d.input(Input::Blocked { blocked: false }, at(2));
    d.input(Input::Arm { id: PAD }, at(3));
    assert!(d.view(at(3))[1].armed && !d.view(at(3))[0].armed);
}

#[test]
fn s5_c14_a_disarmed_machine_never_emits_for_any_sequence_of_inputs() {
    // A small deterministic generator: every input kind in a long mixed order, with the
    // devices armed and disarmed again, never emits a press while nothing is armed.
    let mut d = JogDevices::new();
    d.input(Input::Seen { id: PAD }, at(0));
    let mut seed = 7_u32;
    for t in 0..2000_u64 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let pick = seed >> 24;
        let value =
            |shift: u32| f32::from(u8::try_from((seed >> shift) & 0xff).unwrap()) / 127.5 - 1.0;
        let input = match pick % 8 {
            0 => stick(PAD, value(0), value(8)),
            1 => buttons(PAD, &[(seed >> 4) as usize % 16]),
            2 => key(PadKey::Up, seed & 1 == 0),
            3 => Input::PadFocus {
                focused: seed & 2 == 0,
            },
            4 => Input::Machine {
                fact: MachineFact::Stop,
            },
            5 => Input::Tick,
            _ => stick(PAD, 0.0, 0.0),
        };
        let any_armed = d.view(at(t)).iter().any(|v| v.armed);
        let out = d.input(input, at(t));
        if !any_armed {
            assert!(
                out.iter()
                    .all(|o| !matches!(o, JogOut::Press { .. } | JogOut::StepNext)),
                "step {t}: {out:?}"
            );
        }
    }
}
