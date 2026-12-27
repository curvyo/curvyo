//! The virtual grblHAL against `specs/bkdk-canonical-machine-interface` slice 2b (S2b-C15's
//! double, ADR 0hq1 decision 9): `M62` to `M65`, `M67` and `M68` act, the pin states are readable
//! and logged, and plain GRBL 1.1 still answers them with `error:20`.

use super::tests::{ask, text};
use super::*;

fn hal() -> VirtualGrbl {
    let mut g = VirtualGrbl::grblhal(GrblSettings::default());
    g.take_output();
    g
}

#[test]
fn the_grblhal_banner_says_so_and_plain_grbl_keeps_its_own() {
    let mut g = VirtualGrbl::grblhal(GrblSettings::default());
    assert_eq!(
        text(&g.take_output()),
        "\r\nGrblHAL 1.1f ['$' or '$HELP' for help]\r\n"
    );
    g.receive(&[0x18]);
    assert!(text(&g.take_output()).contains("GrblHAL 1.1f"));
    let mut plain = VirtualGrbl::new(GrblSettings::default());
    assert_eq!(
        text(&plain.take_output()),
        "\r\nGrbl 1.1h ['$' for help]\r\n"
    );
}

#[test]
fn plain_grbl_1_1_still_answers_every_output_word_with_error_20() {
    let mut g = VirtualGrbl::new(GrblSettings::default());
    g.take_output();
    for line in [
        "M62 P3",
        "M63 P3",
        "M64 P3",
        "M65 P3",
        "M67 E1 Q50",
        "M68 E1 Q50",
    ] {
        assert_eq!(ask(&mut g, line), "error:20\r\n", "{line}");
    }
    assert_eq!(g.pins(), []);
    assert_eq!(g.pin_log, []);
}

#[test]
fn the_immediate_words_act_at_parse_and_the_state_is_readable() {
    let mut g = hal();
    assert_eq!(ask(&mut g, "M64 P3"), "ok\r\n");
    assert_eq!(g.pins(), [(3, 100)]);
    assert_eq!(ask(&mut g, "M68 E1 Q40"), "ok\r\n");
    assert_eq!(g.pins(), [(1, 40), (3, 100)]);
    assert_eq!(ask(&mut g, "M65 P3"), "ok\r\n");
    assert_eq!(ask(&mut g, "M68 E1 Q0"), "ok\r\n");
    assert_eq!(g.pins(), [(1, 0), (3, 0)]);
    assert_eq!(g.pin_log, [(3, 100), (1, 40), (3, 0), (1, 0)]);
}

#[test]
fn a_queued_word_acts_with_the_next_block_and_an_immediate_one_does_not_wait() {
    let mut g = hal();
    ask(&mut g, "G1 X100 F600");
    ask(&mut g, "G1 X0");
    g.advance(0.2);
    assert_eq!(ask(&mut g, "M62 P3"), "ok\r\n");
    assert_eq!(g.pins(), [], "queued behind two moves");
    // an immediate word acts at once, behind the same moves
    assert_eq!(ask(&mut g, "M64 P5"), "ok\r\n");
    assert_eq!(g.pins(), [(5, 100)]);
    ask(&mut g, "G1 X50");
    // it acts when the block after it starts: the second move has to end first
    for _ in 0..5_000 {
        g.advance(0.05);
        if g.pins().contains(&(3, 100)) {
            break;
        }
    }
    assert_eq!(g.pins(), [(3, 100), (5, 100)]);
    assert_eq!(
        g.executed.len(),
        2,
        "the word came before the third move ended"
    );
}

#[test]
fn a_queued_word_with_no_block_after_it_acts_when_the_moves_are_done() {
    let mut g = hal();
    ask(&mut g, "G1 X10 F600");
    assert_eq!(ask(&mut g, "M63 P3"), "ok\r\n");
    assert_eq!(g.pins(), []);
    for _ in 0..2_000 {
        g.advance(0.05);
    }
    assert_eq!(g.pins(), [(3, 0)]);
    // with nothing ahead a queued word acts at once
    assert_eq!(ask(&mut g, "M62 P4"), "ok\r\n");
    assert_eq!(g.pins(), [(3, 0), (4, 100)]);
    assert_eq!(g.pin_log, [(3, 0), (4, 100)]);
}

#[test]
fn a_word_with_a_missing_or_out_of_range_number_is_refused_and_acts_on_nothing() {
    let mut g = hal();
    for (line, code) in [
        ("M62", "error:28"),
        ("M64 P16", "error:3"),
        ("M64 P1.5", "error:3"),
        ("M68 E1", "error:28"),
        ("M68 Q5", "error:28"),
        ("M68 E1 Q101", "error:3"),
        ("M67 E16 Q5", "error:3"),
    ] {
        assert_eq!(ask(&mut g, line), format!("{code}\r\n"), "{line}");
    }
    assert_eq!(g.pins(), []);
    assert_eq!(g.pin_log, []);
}

#[test]
fn the_pin_words_are_logged_as_received_lines() {
    let mut g = hal();
    ask(&mut g, "M64 P3");
    ask(&mut g, "M65 P3");
    assert_eq!(g.lines, ["M64 P3", "M65 P3"]);
}
