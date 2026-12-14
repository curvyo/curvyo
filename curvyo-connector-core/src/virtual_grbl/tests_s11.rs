//! The scripted true steps per mm of the virtual GRBL (`specs/3q0n` S11-C12's test double): what
//! the head really moves differs from what `$100` makes the controller believe, and a written
//! `$100` keeps the step count so the same move then goes the right distance.

use super::*;

#[test]
fn s11_c12_a_scripted_true_scale_moves_the_head_by_the_ratio_and_a_written_setting_corrects_it() {
    let mut settings = GrblSettings::default();
    settings.set(100, "800").unwrap();
    let mut g = VirtualGrbl::new(settings);
    g.script_true_steps([816.0, 250.0, 250.0]);
    g.receive(b"$J=G91 X100 F6000\n");
    let _ = g.advance(30.0);
    // The controller counts 100 mm; the head went 800 / 816 of it.
    assert!((g.position()[0] - 100.0).abs() < 1e-9);
    let actual = g.actual_position()[0];
    assert!((actual - 100.0 * 800.0 / 816.0).abs() < 1e-9, "{actual}");
    // The maker writes 816: the step count is kept, so the controller now reports the true mm.
    g.receive(b"$100=816\n");
    let _ = g.advance(1.0);
    assert!((g.actual_position()[0] - actual).abs() < 1e-9);
    assert!((g.position()[0] - actual).abs() < 1e-9);
    g.receive(b"$J=G91 X100 F6000\n");
    let _ = g.advance(30.0);
    assert!((g.actual_position()[0] - actual - 100.0).abs() < 1e-9);
}

#[test]
fn without_a_script_the_settings_are_true() {
    let mut g = VirtualGrbl::new(GrblSettings::default());
    g.receive(b"$J=G91 X10 F6000\n");
    let _ = g.advance(30.0);
    assert_eq!(g.actual_position(), g.position());
}
