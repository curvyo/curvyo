//! The virtual GRBL's feed hold in `Idle` and its safety door as GRBL 1.1 has them
//! (`specs/3q0n` S4b-C9): a jog line is refused while either holds, and the cycle start ends it.

use super::tests::text;
use super::*;

fn standing() -> VirtualGrbl {
    let mut g = VirtualGrbl::new(GrblSettings::default());
    g.take_output();
    g
}

fn state(g: &mut VirtualGrbl) -> String {
    g.receive(b"?");
    let out = text(&g.take_output());
    out.trim_start_matches('<')
        .split(['|', '>'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn s4b_c09_a_hold_in_idle_is_complete_at_once_and_refuses_a_jog_until_the_cycle_start() {
    let mut g = standing();
    g.receive(b"!");
    assert_eq!(state(&mut g), "Hold:0");
    g.receive(b"$J=G91 X-5 F600\n");
    assert_eq!(text(&g.advance(1.0)), "error:8\r\n");
    assert_eq!(g.position(), [0.0; 3]);
    g.receive(b"~");
    assert_eq!(state(&mut g), "Idle");
    g.receive(b"$J=G91 X-5 F600\n");
    assert_eq!(text(&g.advance(1.0)), "ok\r\n");
}

#[test]
fn s4b_c09_the_door_cancels_a_running_jog_and_stands_in_door_until_the_cycle_start() {
    let mut g = standing();
    g.receive(b"$J=G91 X-50 F600\n$J=G91 X-50 F600\n");
    let _ = g.advance(1.0);
    assert_eq!(state(&mut g), "Jog");
    g.receive(&[0x84]);
    let stood = g.position();
    assert!(stood[0] < 0.0 && stood[0] > -50.0, "{stood:?}");
    assert!(!g.moving(), "the jog's blocks were flushed");
    assert_eq!(state(&mut g), "Door:1");
    g.receive(b"$J=G91 X-5 F600\n");
    assert_eq!(text(&g.advance(1.0)), "error:8\r\n");
    assert_eq!(g.position(), stood);
    g.receive(b"~");
    assert_eq!(state(&mut g), "Idle");
    let _ = g.advance(1.0);
    assert_eq!(g.position(), stood, "nothing was pending");
}

#[test]
fn s4b_c09_the_door_holds_a_job_like_a_feed_hold_and_a_reset_closes_it() {
    let mut g = standing();
    g.receive(b"G1 X-50 F600\n");
    let _ = g.advance(1.0);
    g.receive(&[0x84]);
    assert_eq!(state(&mut g), "Door:2");
    let _ = g.advance(1.0);
    assert_eq!(state(&mut g), "Door:1");
    g.reset();
    g.take_output();
    assert_ne!(state(&mut g), "Door:1");
}

#[test]
fn s4b_c09_wco_comes_now_and_then_in_work_position_reports_too() {
    let mut s = GrblSettings::default();
    s.set(10, "0").unwrap();
    let mut g = VirtualGrbl::new(s);
    g.take_output();
    let mut seen = false;
    for _ in 0..12 {
        g.receive(b"?");
        let out = text(&g.take_output());
        assert!(out.contains("WPos:"), "{out}");
        seen |= out.contains("|WCO:");
    }
    assert!(seen);
}
