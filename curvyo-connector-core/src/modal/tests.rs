use super::*;

fn word(w: &str) -> Result<Modal, Unrebuildable> {
    Err(Unrebuildable::Word(w.to_owned()))
}

#[test]
fn the_last_word_of_each_group_wins() {
    let text = "G21\nG90\nG17\nM4 S0\nG0 X20 Y20\nM8\nG1 X120 Y20 F600 S500\nG18\nM7\nG55\nG93\nG94\nG2 X1 Y2 I1 J0\nG2 X5 Y5 I1 J0\n";
    let modal = before(text, 14).unwrap();
    assert_eq!(modal.motion, 2);
    assert_eq!(modal.plane, 18);
    assert_eq!(modal.work, 55);
    assert!(!modal.inverse_time);
    assert_eq!(modal.feed, Some(600.0));
    assert!((modal.power - 500.0).abs() < 1e-9);
    assert_eq!(modal.spindle, Spindle::Dynamic);
    assert!(modal.mist && modal.flood);
    assert_eq!(modal.position, [Some(1.0), Some(2.0), None]);
    let off = before("G0 X1 Y1\nM7 M8\nM9\nM5\nG91.1\nX", 6).unwrap();
    assert!(!off.mist && !off.flood);
    assert_eq!(off.spindle, Spindle::Off);
    assert!(off.arc_incremental);
}

/// S2-C11: a restart point after a pin word refuses with the rule of Resume, the word named (the
/// output number is not known to the reader, Proposal in the spec).
#[test]
fn a_restart_point_after_a_pin_word_cannot_be_rebuilt() {
    for (line, cause) in [
        ("M62 P3", "M62"),
        ("M63 P3", "M63"),
        ("M64 P3", "M64"),
        ("M65 P3", "M65"),
        ("M68 E1 Q40", "M68"),
    ] {
        let text = format!("G21\nG90\n{line}\nG0 X1 Y1\nX");
        assert_eq!(before(&text, 5), word(cause), "{line}");
    }
    assert_eq!(
        Unrebuildable::Word("M64".into()).text(1234),
        "Cannot rebuild the state before line 1,234: M64"
    );
}

#[test]
fn positions_follow_units_and_distance_mode() {
    let inch = before("G20\nG90\nG0 X1 Y2 Z0.5\nG91\nG1 X1 F10\nX", 6).unwrap();
    let mm = inch
        .position
        .map(|p| p.map(|v| (v * 1000.0).round() / 1000.0));
    assert_eq!(mm, [Some(50.8), Some(50.8), Some(12.7)]);
    assert!(inch.inches && inch.incremental);
    assert_eq!(
        before("G21\nG91\nG1 X10 Y0 F600\nX", 4),
        Err(Unrebuildable::HeadPosition),
        "incremental from an unknown head stays unknown"
    );
    assert_eq!(
        before("G90\nG0 X1\nG1 Y1\n", 3),
        Err(Unrebuildable::HeadPosition)
    );
    assert!(before("G90\nG0 X1\nG1 Y1\n", 4).is_ok());
}

#[test]
fn comments_blank_lines_numbers_and_home_are_skipped() {
    let text = "; a\n(b)\n\n$H\nN10 G0 X1 Y1 (c) ; d\ng1 x2 y3 f100\nX";
    let modal = before(text, 7).unwrap();
    assert_eq!(modal.position, [Some(2.0), Some(3.0), None]);
    assert_eq!(modal.motion, 1);
    assert!(before("G4 P0.5\nG40\nG61\nM0\nM1\nG0X0Y0\nX", 7).is_ok());
}

#[test]
fn words_outside_the_groups_are_refused_first_one_wins() {
    let head = "G0 X0 Y0\n";
    let table = [
        ("G92 X0", "G92"),
        ("G10 L20 P1 X0", "G10"),
        ("G28", "G28"),
        ("G30", "G30"),
        ("G38.2 Z-5", "G38.2"),
        ("G43.1 Z1", "G43.1"),
        ("G53 G0 X0", "G53"),
        ("M2", "M2"),
        ("M30", "M30"),
        ("A10", "A10"),
        ("T1", "T1"),
        ("$J=X1", "$J=X1"),
        ("$X", "$X"),
        ("G1 X#1", "X#1"),
        ("G1 X1e3", "E3"),
        ("M5 G28", "G28"),
        ("%", "%"),
    ];
    for (line, cause) in table {
        assert_eq!(
            before(&format!("{head}{line}\nG92\nX"), 4),
            word(cause),
            "{line}"
        );
    }
    assert_eq!(
        Unrebuildable::Word("G28".into()).text(1234),
        "Cannot rebuild the state before line 1,234: G28"
    );
    assert_eq!(
        Unrebuildable::HeadPosition.text(5),
        "Starts at the head position"
    );
}

#[test]
fn an_arc_mode_needs_line_n_to_name_its_motion() {
    let text = "G0 X0 Y0\nG2 X10 Y0 I5 J0 F600\nX20 Y0 I5 J0\nG3 X30 Y0 I5 J0\n";
    assert_eq!(before(text, 3), word("G2"));
    assert!(before(text, 4).is_ok());
}

#[test]
fn a_refused_word_at_or_after_the_line_does_not_matter() {
    assert!(before("G0 X1 Y1\nG28\n", 2).is_ok());
    assert!(before("G0 X1 Y1\nG1 X2\nM2\n", 3).is_ok());
}

#[test]
fn the_distance_word_of_a_line_is_its_last_g90_or_g91() {
    assert_eq!(distance_word("G91 G38.2 Z-45 F50"), Some(true));
    assert_eq!(distance_word("g91g38.2x5f100"), Some(true));
    assert_eq!(distance_word("G90"), Some(false));
    assert_eq!(distance_word("G91 G0 X1 G90"), Some(false));
    assert_eq!(distance_word("N10 G0G91 X1"), Some(true));
    for none in [
        "$J=G91 G21 X1 F100",
        "G91.1",
        "(G91) G0 X1",
        "G0 X1 ; G91",
        "M5",
        "",
    ] {
        assert_eq!(distance_word(none), None, "{none}");
    }
}

#[test]
fn the_dwell_straight_after_a_spindle_start_is_the_spin_up() {
    let m = before("M3 S1000\nG4 P2.5\nG0 X1 Y1\nX", 4).unwrap();
    assert_eq!(m.spin_up, Some(2.5));
    let apart = before("M3 S1000\nG0 X1 Y1\nG4 P2\nX", 4).unwrap();
    assert_eq!(apart.spin_up, None, "a dwell not right after the start");
    let none = before("G0 X1 Y1\nG4 P2\nX", 3).unwrap();
    assert_eq!(none.spin_up, None);
    let last = before("M4 S1\nG4 P3\nG0 X1 Y1\nM4 S2\nG4 P1.5\nX", 6).unwrap();
    assert_eq!(last.spin_up, Some(1.5), "the last start wins");
}

/// The lines Curvyo's own planned and probed changes write (`specs/x0k2-continue-job` X3),
/// then the return to the cut that restates X, Y and Z.
const CHANGED: &str = "G21\nG90\nG0 X0 Y0\nG0 Z5\nM3 S9000\nG1 X10 Y0 Z-1 F300\nM5\nG53 G0 Z-5\nG53 G0 X-10 Y-20\nM0\nG91 G38.2 Z-45 F50\nG90\nG10 L20 P0 Z12.5\nM9\nT2 M6\nG49\nG0 Z5\nG0 X30 Y40\nM3 S9000\nG1 Z-1 F300\nG1 X35\n";

fn pass(text: &str, line: u32) -> Result<Modal, Unrebuildable> {
    before_each(text, &[line], Scope::PassStart).remove(0)
}

#[test]
fn a_pass_start_after_a_change_or_a_probe_is_rebuilt_where_the_strict_rebuild_refuses() {
    // Line 21 is the last line; every line from 17 on is after the change.
    assert_eq!(before(CHANGED, 21), word("G53"));
    let modal = pass(CHANGED, 21).unwrap();
    assert_eq!(modal.position, [Some(30.0), Some(40.0), Some(-1.0)]);
    assert_eq!(modal.spindle, Spindle::Constant);
    assert!(!modal.incremental, "the G90 after the probe is kept");
}

#[test]
fn the_scoped_rebuild_knows_no_axis_a_change_line_left_open() {
    // Straight after `G53 G0 Z-5` (line 8) the Z is not known, after `G53 ... X Y` neither X nor Y.
    assert_eq!(pass(CHANGED, 9).unwrap().position[2], None);
    assert_eq!(pass(CHANGED, 10).unwrap_err(), Unrebuildable::HeadPosition);
    // The probe leg and the offset write leave Z open, the length offset does not set it.
    assert_eq!(pass(CHANGED, 13), Err(Unrebuildable::HeadPosition));
    let text = "G0 X1 Y2 Z3\nG10 L20 P0 Z12.5\nX";
    assert_eq!(
        pass(text, 3).unwrap().position,
        [Some(1.0), Some(2.0), None]
    );
    // `G43.1` is taken since slice 3 writes it (the departure of the slice 1 review ends): its Z
    // is a length, so the head's Z is open afterwards. A `G10` is taken only as `L2` or `L20`.
    assert_eq!(
        pass("G0 X1 Y2 Z3\nG43.1 Z1.25\nX", 3).map(|m| m.position),
        Ok([Some(1.0), Some(2.0), None])
    );
    for text in ["G10 P0 Z1", "G10 L1 P1 Z0", "G10 L10 P1 Z0"] {
        assert_eq!(pass(&format!("G0 Z3\n{text}\nX"), 3), word("G10"), "{text}");
    }
    assert_eq!(
        pass("G0 X1 Y1 Z3\nG10 L2 P1 Z0\nX", 3).map(|m| m.position),
        Ok([Some(1.0), Some(1.0), None])
    );
    let off = "G0 X1 Y2 Z3\nG49\nX";
    assert_eq!(pass(off, 3).unwrap().position, [Some(1.0), Some(2.0), None]);
}

#[test]
fn the_scoped_rebuild_still_refuses_what_no_change_line_of_curvyo_writes() {
    for word_ in [
        "G92 X0", "G28", "G30", "M2", "M30", "A10", "$X", "G81 Z-1", "G83 Z-1", "G98",
    ] {
        let text = format!("G0 X0 Y0 Z1\n{word_}\nX");
        assert!(pass(&text, 3).is_err(), "{word_}");
    }
}

#[test]
fn before_each_gives_what_before_gives_line_by_line() {
    let lines: Vec<u32> = (1..=21).collect();
    let each = before_each(CHANGED, &lines, Scope::Strict);
    for (line, got) in lines.iter().zip(each) {
        assert_eq!(got, before(CHANGED, *line), "line {line}");
    }
    let shuffled = before_each(CHANGED, &[21, 3, 21, 9], Scope::PassStart);
    assert_eq!(shuffled[0], pass(CHANGED, 21));
    assert_eq!(shuffled[1], pass(CHANGED, 3));
    assert_eq!(shuffled[2], shuffled[0]);
    assert_eq!(shuffled[3], pass(CHANGED, 9));
}

#[test]
fn x0k2_the_highest_rapid_z_counts_work_moves_only() {
    // A rapid Z in work coordinates counts, the highest wins; a feed move, a `G53` move and a
    // probe leg do not (adrs X8).
    let text =
        "G21\nG90\nG0 X1 Y1 Z4\nG0 Z9\nG1 Z-3 F300\nG0 Z6\nG53 G0 Z50\nG91 G38.2 Z-5 F50\nG90\nX";
    let scoped = |line| {
        before_each(text, &[line], Scope::PassStart)
            .remove(0)
            .unwrap()
    };
    assert_eq!(scoped(10).rapid_z, Some(9.0));
    assert_eq!(scoped(4).rapid_z, Some(4.0));
    // Inches are converted; an incremental rapid counts where it ends; a job without one has none.
    let inch = before("G20\nG0 X1 Y1 Z0.5\nG0 Z0.25\nX", 4).unwrap();
    assert!((inch.rapid_z.unwrap() - 12.7).abs() < 1e-9);
    let step = before("G90\nG0 X1 Y1 Z2\nG91\nG0 Z3\nG90\nX", 6).unwrap();
    assert_eq!(step.rapid_z, Some(5.0));
    let none = before("G21\nG90\nG0 X1 Y1\nG1 Z-1 F300\nX", 5).unwrap();
    assert_eq!(none.rapid_z, None);
}

#[test]
fn x0k2_a_change_of_work_system_forgets_the_rapid_height() {
    // The height was taken in another frame (architect review, slice 4): no rapid, no height.
    let changed = before("G21\nG90\nG54\nG0 X1 Y1 Z50\nG55\nG0 X2 Y2\nX", 7).unwrap();
    assert_eq!(changed.rapid_z, None);
    let again = before("G21\nG90\nG54\nG0 X1 Y1 Z50\nG55\nG0 Z8\nX", 7).unwrap();
    assert_eq!(again.rapid_z, Some(8.0));
    // The same system again keeps it.
    let same = before("G21\nG90\nG0 X1 Y1 Z50\nG54\nG0 X2 Y2\nX", 6).unwrap();
    assert_eq!(same.rapid_z, Some(50.0));
}
