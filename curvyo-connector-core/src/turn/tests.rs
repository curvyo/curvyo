use super::line::Start as Frame;
use super::shift::{shift_line, shift_text};
use super::*;
use crate::millimetres::Millimetres;

const MM: Frame = Frame {
    inches: false,
    incremental: false,
    plane: 17,
    motion: 0,
    position: [None, None],
    carry: [0.0; 2],
};
const INCHES: Frame = Frame { inches: true, ..MM };

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/shift/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// (case, first line, frame before it, shift)
const GOLDEN: [(&str, u32, Frame, [f64; 2]); 6] = [
    ("vector_g1", 4, MM, [1.25, -0.5]),
    ("arcs_ij", 2, MM, [1.25, -0.5]),
    ("g53_copied", 2, MM, [1.25, -0.5]),
    ("g91_passage", 2, MM, [1.25, -0.5]),
    ("inch_g20", 2, INCHES, [1.25, -0.5]),
    ("max_line", 2, MM, [-1.0, 0.0]),
];

#[test]
fn every_shifted_text_matches_its_golden_file() {
    for (case, from, frame, by) in GOLDEN {
        let shifted = shift_text(&fixture(&format!("{case}.gcode")), from, frame, by)
            .unwrap_or_else(|e| panic!("{case}: {e:?}"));
        assert_eq!(shifted, fixture(&format!("{case}.shifted")), "{case}");
    }
}

#[test]
fn the_line_count_never_changes() {
    for (case, from, frame, by) in GOLDEN {
        let text = fixture(&format!("{case}.gcode"));
        let shifted = shift_text(&text, from, frame, by).unwrap();
        assert_eq!(shifted.lines().count(), text.lines().count(), "{case}");
    }
}

#[test]
fn a_line_with_nothing_to_move_comes_back_byte_for_byte() {
    let unchanged = [
        "",
        "; X10 is a comment",
        "(Y5)",
        "M4 S0",
        "G1 Z-2.5 F300",
        "G1 Z-2.5   F300 (X1 Y2)  ",
        "g4 p2",
        "$H",
        "G10 L20 P0 Z-5",
        "N10 G90",
    ];
    for line in unchanged {
        let mut frame = MM;
        assert_eq!(
            shift_line(line, &mut frame, [3.0, 4.0]).as_deref(),
            Ok(line),
            "{line:?}"
        );
    }
}

#[test]
fn the_words_of_a_moved_line_keep_their_spacing_case_and_comments() {
    let mut frame = MM;
    let line = "g1 x 10.5  y-2 f600 (a move) ; x9";
    assert_eq!(
        shift_line(line, &mut frame, [1.0, 1.0]).unwrap(),
        "g1 x11.500  y-1.000 f600 (a move) ; x9"
    );
}

#[test]
fn a_zero_result_is_never_written_negative() {
    let mut frame = MM;
    assert_eq!(
        shift_line("G1 X1.0004 Y0", &mut frame, [-1.0, 0.0]).unwrap(),
        "G1 X0.000 Y0.000"
    );
}

#[test]
fn a_g91_passage_is_copied_and_the_frame_follows_the_words() {
    let mut frame = MM;
    assert_eq!(
        shift_line("G91 G1 X5", &mut frame, [9.0, 9.0]).unwrap(),
        "G91 G1 X5"
    );
    assert!(frame.incremental);
    assert_eq!(
        shift_line("G1 Y5", &mut frame, [9.0, 9.0]).unwrap(),
        "G1 Y5"
    );
    assert_eq!(
        shift_line("G90 G1 X5 Y6", &mut frame, [1.0, 2.0]).unwrap(),
        "G90 G1 X6.000 Y8.000"
    );
    assert!(!frame.incremental);
    // A text that enters in a G91 passage keeps it.
    let text = "G1 X1\nG90\nG1 X2\n";
    let start = Frame {
        incremental: true,
        ..MM
    };
    assert_eq!(
        shift_text(text, 1, start, [1.0, 0.0]).unwrap(),
        "G1 X1\nG90\nG1 X3.000\n"
    );
}

#[test]
fn g91_1_is_the_arc_mode_not_the_distance_mode() {
    let mut frame = MM;
    assert_eq!(
        shift_line("G91.1 G1 X5", &mut frame, [1.0, 0.0]).unwrap(),
        "G91.1 G1 X6.000"
    );
    assert!(!frame.incremental);
}

#[test]
fn a_g53_line_is_copied_whatever_its_other_words() {
    let mut frame = MM;
    assert_eq!(
        shift_line("G53 G0 X-10 Y-20", &mut frame, [5.0, 5.0]).unwrap(),
        "G53 G0 X-10 Y-20"
    );
    assert_eq!(
        shift_line("G0 G53 X-10 (park)", &mut frame, [5.0, 5.0]).unwrap(),
        "G0 G53 X-10 (park)"
    );
}

#[test]
fn a_probe_and_a_canned_cycle_move_like_any_other_line() {
    let mut frame = MM;
    assert_eq!(
        shift_line("G38.2 X10 F50", &mut frame, [1.0, 0.0]).unwrap(),
        "G38.2 X11.000 F50"
    );
    assert_eq!(
        shift_line("G81 X3 Y4 Z-5 R2", &mut frame, [1.0, 1.0]).unwrap(),
        "G81 X4.000 Y5.000 Z-5 R2"
    );
}

#[test]
fn the_words_that_set_a_position_or_an_offset_are_refused_with_the_word() {
    let table = [
        ("G92 X0 Y0", "G92"),
        ("G10 L2 P1 X5", "G10"),
        ("G28 X0", "G28"),
        ("G30 Y2", "G30"),
        ("G1 X[#1+2]", "X[#1+2]"),
        ("G1 X#5", "X#5"),
        ("#1=5 X3", "#1=5X3"),
    ];
    for (line, word) in table {
        let mut frame = MM;
        assert_eq!(
            shift_line(line, &mut frame, [1.0, 1.0]),
            Err(word.to_owned()),
            "{line}"
        );
    }
    // Without X or Y they carry nothing to move.
    let mut frame = MM;
    assert!(shift_line("G28", &mut frame, [1.0, 1.0]).is_ok());
    // `G92` moves the coordinate system whatever its words (adrs X12), also in `G91`.
    assert_eq!(
        shift_line("G92 Z0", &mut frame, [1.0, 1.0]),
        Err("G92".into())
    );
    assert_eq!(
        shift_line("G92.1", &mut frame, [1.0, 1.0]),
        Err("G92".into())
    );
    frame.incremental = true;
    assert_eq!(
        shift_line("G10 L2 P1 X5", &mut frame, [1.0, 1.0]),
        Err("G10".into())
    );
}

#[test]
fn a_refused_line_is_named_by_its_number_in_the_job() {
    let text = "G21\nG0 X1 Y1\nG92 X0\n";
    let cannot = shift_text(text, 1, MM, [1.0, 1.0]).unwrap_err();
    assert_eq!(cannot.line, 3);
    assert_eq!(cannot.text(), "Cannot shift line 3: G92");
    // Lines before the entry are not looked at.
    assert!(shift_text(text, 3, MM, [1.0, 1.0]).is_err());
    assert!(shift_text("G92 X0\nG1 X1\n", 2, MM, [1.0, 1.0]).is_ok());
}

#[test]
fn a_line_at_the_longest_length_keeps_it_when_the_digits_stay_and_grows_when_they_do_not() {
    use crate::gcode_line::{Cause, prepare};
    let text = fixture("max_line.gcode");
    let kept = shift_text(&text, 2, MM, [-1.0, 0.0]).unwrap();
    assert!(prepare(&kept).is_ok());
    let grown = shift_text(&text, 2, MM, [1.25, 0.0]).unwrap();
    let refused = prepare(&grown).unwrap_err();
    assert_eq!((refused.line, refused.cause), (2, Cause::TooLong));
}

#[test]
fn the_text_keeps_its_end_and_a_missing_final_newline() {
    assert_eq!(shift_text("G1 X1", 1, MM, [1.0, 0.0]).unwrap(), "G1 X2.000");
    assert_eq!(
        shift_text("G1 X1\n", 1, MM, [1.0, 0.0]).unwrap(),
        "G1 X2.000\n"
    );
    assert_eq!(shift_text("", 1, MM, [1.0, 0.0]).unwrap(), "");
}

fn mm(x: f64, y: f64) -> [Millimetres; 2] {
    [Millimetres(x), Millimetres(y)]
}

#[test]
fn the_shift_of_a_confirm_is_where_the_head_stood_minus_where_the_point_ran() {
    // The point stood at work (10, 20) when the offset was (100, 50); the head is at machine
    // (111.5, 69.25) on the confirm.
    let rigid = Rigid::shift_of(mm(111.5, 69.25), [10.0, 20.0], mm(100.0, 50.0));
    assert_eq!(rigid.shift, mm(1.5, -0.75));
}

#[test]
fn the_text_shift_is_the_total_and_absorbs_an_offset_that_changed() {
    let rigid = Rigid {
        turn: Turn::IDENTITY,
        shift: mm(1.5, -0.75),
    };
    // Same offset as the run: the text moves by the confirm's shift.
    let same = rigid.text_map(mm(100.0, 50.0), mm(100.0, 50.0));
    assert_eq!(same.shift(), [1.5, -0.75]);
    // Somebody wrote the offset since: the text carries the difference as well.
    let written = rigid.text_map(mm(100.0, 50.0), mm(98.0, 50.0));
    assert_eq!(written.shift(), [3.5, -0.75]);
    // An unmoved workpiece under a changed offset (d is 0): the text moves by run - live.
    let none = Rigid {
        turn: Turn::IDENTITY,
        shift: mm(0.0, 0.0),
    };
    let moved = none.text_map(mm(100.0, 50.0), mm(98.0, 52.0));
    assert_eq!(moved.shift(), [2.0, -2.0]);
}

#[test]
fn a_shift_within_a_hundredth_moves_nothing() {
    assert!(!moves([0.0, 0.0]));
    assert!(!moves([0.01, -0.01]));
    assert!(moves([0.0, 0.0101]));
    assert!(moves([-1.0, 0.0]));
}

#[test]
fn a_shift_refuses_what_a_turn_refuses() {
    // The shift path refused fewer words than the turn path: a line sent in the wrong place is the
    // worst outcome, so both name the same (adrs X12, review round 2026-12-24).
    let table = [
        ("G55", "G55"),
        ("G59 G0 X1", "G59"),
        ("G90.1", "G90.1"),
        ("$J=G91 X10 F100", "$J"),
        ("$J=G91 Y-5", "$J"),
    ];
    for (line, word) in table {
        let mut frame = MM;
        assert_eq!(
            shift_line(line, &mut frame, [1.0, 1.0]),
            Err(word.to_owned()),
            "{line}"
        );
    }
    // Nothing else is newly refused.
    for line in [
        "$J=G91 Z5 F100",
        "G10 L20 P0 Z-5",
        "G43 H1",
        "G81 Z-2 R1",
        "G91.1",
    ] {
        let mut frame = MM;
        assert!(shift_line(line, &mut frame, [1.0, 1.0]).is_ok(), "{line}");
    }
}
