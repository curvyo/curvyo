//! Tester acceptance cases for `specs/0140-laser-positioning` criterion 2 (frame power: 0 % is
//! today's laser-off frame, the cap is 5 % of the controller's `$30`, a frame above it is
//! refused, `$32=0` or an unknown `$30` allows no power), written from the specification.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    missing_docs
)]

use curvyo_connector_core::{
    FRAME_POWER_CAP_PERMILLE, FrameRefusal, check_frame, check_frame_power, frame_s_cap,
};

const LASER_OFF_FRAME: &str = "; frame\nG21\nG90\nG17\nM5\nM9\nG1 X0 Y0 F3000 S0\n\
G1 X10 Y0 F3000 S0\nG1 X10 Y10 F3000 S0\nG1 X0 Y10 F3000 S0\nG1 X0 Y0 F3000 S0\n";

/// A frame that fires: laser off on the lead-in, `M4` with `S` on the sides, `M5` at the end.
/// The laser-off lead-in and the M4 after it are the frame order the app writes (the checker
/// requires a laser-off move before the laser may be lit).
fn powered_frame(s: u32) -> String {
    format!(
        "G21\nG90\nG17\nM5\nM9\nG1 X0 Y0 F3000 S0\nM4\nG1 X10 Y0 F3000 S{s}\nG1 X10 Y10 F3000 S{s}\nG1 X0 Y0 F3000 S{s}\nM5\nM9\n"
    )
}

#[test]
fn c2_the_cap_is_five_percent() {
    assert_eq!(FRAME_POWER_CAP_PERMILLE, 50);
}

#[test]
fn c2_at_zero_percent_the_laser_off_frame_passes_as_today() {
    // Power 0 % is the frame of 0118: laser off with M5 and S0.
    assert!(check_frame(LASER_OFF_FRAME).is_ok());
    let checked = check_frame_power(LASER_OFF_FRAME, None, None).expect("0 % frame passes");
    assert!(!checked.powered, "a laser-off frame is not powered");
}

#[test]
fn c2_the_plain_frame_check_refuses_m4_and_any_s_above_zero() {
    // Without a power allowance the word list is the closed 0118 list: no M4, no S above 0.
    assert!(
        check_frame(&powered_frame(0)).is_err(),
        "M4 is refused without power"
    );
    assert!(check_frame("G21\nG90\nM5\nG1 X10 Y0 F3000 S50\n").is_err());
}

#[test]
fn c2_frame_s_cap_is_five_percent_of_the_controllers_max_s() {
    // $32=1 and $30=1000: the cap is 50 (5 %).
    assert_eq!(frame_s_cap(Some(true), Some(1000)), Some(50));
    // $30=999 rounds down: floor(999 * 0.05) = 49.
    assert_eq!(frame_s_cap(Some(true), Some(999)), Some(49));
}

#[test]
fn c2_an_unknown_max_s_or_laser_mode_gives_no_cap() {
    // $32=0 (laser mode off) or an unknown $30: only laser-off frames pass.
    assert_eq!(frame_s_cap(Some(false), Some(1000)), None);
    assert_eq!(frame_s_cap(None, Some(1000)), None);
    assert_eq!(frame_s_cap(Some(true), None), None);
}

#[test]
fn c2_exactly_the_cap_passes_and_powered_is_true() {
    let cap = frame_s_cap(Some(true), Some(1000));
    let checked = check_frame_power(&powered_frame(50), None, cap).expect("S at the cap passes");
    assert!(checked.powered, "a frame with M4 and S above 0 is powered");
}

#[test]
fn c2_above_the_cap_is_refused_with_the_power_refusal() {
    let cap = frame_s_cap(Some(true), Some(1000));
    assert_eq!(
        check_frame_power(&powered_frame(51), None, cap),
        Err(FrameRefusal::Power)
    );
}

#[test]
fn c2_with_no_cap_any_power_is_refused() {
    // Unknown $30 or $32=0: cap None, so S above 0 is refused, S0 passes.
    assert_eq!(
        check_frame_power(&powered_frame(1), None, None),
        Err(FrameRefusal::Power)
    );
    assert_eq!(
        check_frame_power(
            &powered_frame(10),
            None,
            frame_s_cap(Some(false), Some(1000))
        ),
        Err(FrameRefusal::Power)
    );
    assert!(check_frame_power(LASER_OFF_FRAME, None, None).is_ok());
}

#[test]
fn c2_a_frame_with_no_move_is_refused_as_not_a_frame() {
    assert!(matches!(
        check_frame_power("G21\nG90\nM5\nM9\n", None, Some(50)),
        Err(FrameRefusal::Words(_))
    ));
}

#[test]
fn c2_a_word_outside_the_frame_list_is_refused() {
    // A cutting word (G0 with a job S value, or M3) is never part of a frame.
    assert!(check_frame_power("G21\nG90\nM3\nG1 X10 Y0 F3000 S0\n", None, Some(50)).is_err());
    assert!(check_frame_power("G21\nG90\nG0 X10 Y0\n", None, Some(50)).is_err());
}

#[test]
fn c2_m4_with_a_small_s_is_a_word_of_a_powered_frame() {
    // Criterion 2: the word list of a frame allows M4 and S up to the cap, for frames only.
    let text = "G21\nG90\nM5\nM9\nG1 X0 Y0 F3000 S0\nM4\nG1 X10 Y0 F3000 S5\nG1 X10 Y10 F3000 S5\nM5\nM9\n";
    assert!(check_frame_power(text, None, Some(50)).is_ok());
}
