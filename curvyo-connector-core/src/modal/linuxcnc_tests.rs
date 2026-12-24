//! S1-C33: the state before a line, read from the four `mill-linuxcnc` fixtures, against a
//! hand-written table. The expectations come from the `LinuxCNC` manual's rules for each word, read
//! by hand; `G98` ("back to the Z before the series, or `R` if higher") is from the manual's
//! wording and is not run on a controller here.

use super::linuxcnc::{self, Cycle};
use super::{Modal, Reader, Scope, Spindle, Unrebuildable, before_each_for};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/linuxcnc_jobs/cnc_linuxcnc_{name}.ngc",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn line_of(text: &str, needle: &str) -> u32 {
    let at = text
        .lines()
        .position(|l| l.contains(needle) && (needle != "G80" || l == "G80"))
        .unwrap_or_else(|| panic!("no line with {needle}"));
    u32::try_from(at + 1).unwrap()
}

/// What one row of the table says; `None` leaves the field unchecked.
#[allow(clippy::struct_excessive_bools)]
struct Want {
    inches: bool,
    incremental: bool,
    plane: u8,
    work: u8,
    tool: Option<u32>,
    length_offset: bool,
    spindle: Spindle,
    power: f64,
    feed: Option<f64>,
    mist: bool,
    flood: bool,
    cycle: Option<(u8, Option<f64>, Option<f64>)>,
    position: [Option<f64>; 3],
}

impl Want {
    fn new() -> Self {
        Self {
            inches: false,
            incremental: false,
            plane: 17,
            work: 54,
            tool: None,
            length_offset: false,
            spindle: Spindle::Off,
            power: 0.0,
            feed: None,
            mist: false,
            flood: false,
            cycle: None,
            position: [None; 3],
        }
    }

    fn check(&self, got: &Modal, case: &str) {
        assert_eq!(got.inches, self.inches, "{case}: units");
        assert_eq!(got.incremental, self.incremental, "{case}: distance");
        assert_eq!(got.plane, self.plane, "{case}: plane");
        assert_eq!(got.work, self.work, "{case}: work offset");
        assert_eq!(got.tool, self.tool, "{case}: tool");
        assert_eq!(got.length_offset, self.length_offset, "{case}: G43");
        assert_eq!(got.spindle, self.spindle, "{case}: spindle");
        assert!((got.power - self.power).abs() < 1e-9, "{case}: S");
        assert_eq!(got.feed, self.feed, "{case}: feed");
        assert_eq!(
            (got.mist, got.flood),
            (self.mist, self.flood),
            "{case}: coolant"
        );
        let cycle = got.cycle.map(|c: Cycle| (c.code, c.r, c.q));
        assert_eq!(cycle, self.cycle, "{case}: canned cycle");
        for (axis, (got, want)) in got.position.iter().zip(self.position).enumerate() {
            match (got, want) {
                (Some(g), Some(w)) => assert!((g - w).abs() < 1e-9, "{case}: axis {axis}"),
                (None, None) => {}
                other => panic!("{case}: axis {axis}: {other:?}"),
            }
        }
    }
}

fn running_t1() -> Want {
    Want {
        tool: Some(1),
        length_offset: true,
        spindle: Spindle::Constant,
        power: 12000.0,
        ..Want::new()
    }
}

#[test]
fn the_state_before_a_line_of_the_four_fixtures_is_the_hand_table() {
    let two = fixture("two_parts");
    let tool = fixture("tool_change");
    let drill = fixture("drill_peck");
    let lines = fixture("program_lines");
    let at = |text: &str, n: &str| linuxcnc::read(text, line_of(text, n)).unwrap();
    // two parts: after T1 M6 G43 M3 S12000, the rapid to the first part, the first arc.
    running_t1()
        .with_position([Some(38.605), Some(110.813), Some(5.0)])
        .check(
            &at(&two, "G1 Z-1 F300"),
            "two_parts before the first plunge",
        );
    Want {
        feed: Some(300.0),
        ..running_t1().with_position([Some(38.605), Some(110.813), Some(-1.0)])
    }
    .check(&at(&two, "G2 X41.396"), "two_parts before the first arc");
    // drill peck: before the first hole, inside the cycle (the second hole), after G80.
    running_t1()
        .with_position([Some(30.0), Some(110.0), Some(5.0)])
        .check(&at(&drill, "G98 G83 X30"), "drill_peck before the cycle");
    Want {
        feed: Some(300.0),
        cycle: Some((83, Some(0.5), Some(2.0))),
        ..running_t1().with_position([Some(30.0), Some(110.0), Some(5.0)])
    }
    .check(&at(&drill, "X60 Y110"), "drill_peck inside the hole row");
    Want {
        feed: Some(300.0),
        cycle: Some((83, Some(0.5), Some(2.0))),
        ..running_t1().with_position([Some(60.0), Some(110.0), Some(5.0)])
    }
    .check(&at(&drill, "X90 Y110"), "drill_peck at the last hole");
    Want {
        feed: Some(300.0),
        ..running_t1().with_position([Some(90.0), Some(110.0), Some(5.0)])
    }
    .check(
        &linuxcnc::read(&drill, line_of(&drill, "G80") + 1).unwrap(),
        "drill_peck after G80",
    );
    // tool change: tool 1, cycle, then T2 M6 G43 with the spindle spinning up.
    Want {
        feed: Some(300.0),
        ..Want {
            tool: Some(2),
            length_offset: true,
            spindle: Spindle::Constant,
            power: 12000.0,
            ..Want::new()
        }
        .with_position([Some(130.0), Some(110.0), Some(5.0)])
    }
    .check(
        &at(&tool, "G0 X71.588 Y100"),
        "tool_change before the second tool's first move",
    );
    // program lines: G54, G91 typed, still written (a relative start has no position).
    let modal = at(&lines, "G0 Z5");
    assert!(modal.incremental, "program_lines: G91 is in force");
    assert_eq!(
        modal.position, [None; 3],
        "program_lines: incremental from an unknown head"
    );
    assert_eq!(modal.tool, Some(1));
    assert_eq!(modal.work, 54);
}

impl Want {
    fn with_position(mut self, position: [Option<f64>; 3]) -> Self {
        self.position = position;
        self
    }
}

#[test]
fn words_the_reader_does_not_know_are_named() {
    let table = [
        ("G92 X0", "G92"),
        ("G10 L2 P1 X0", "G10"),
        ("G38.2 Z-5", "G38.2"),
        ("G28", "G28"),
        ("A10", "A10"),
        ("O100 sub", "O100"),
        ("M62 P0", "M62"),
        ("G84 X1 Y1 Z-1 R1", "G84"),
    ];
    for (line, cause) in table {
        let text = format!("G21 G90\nG0 X0 Y0\n{line}\nG0 X1\n");
        assert_eq!(
            linuxcnc::read(&text, 5).err(),
            Some(Unrebuildable::Word(cause.to_owned())),
            "{line}"
        );
    }
}

#[test]
fn a_restart_inside_a_hole_row_is_refused_and_a_named_motion_is_not() {
    let text = fixture("drill_peck");
    let inside = line_of(&text, "X60 Y110");
    let got = before_each_for(Reader::LinuxCnc, &text, &[inside], Scope::Strict);
    assert_eq!(got[0], Err(Unrebuildable::Word("G83".to_owned())));
    // The line after the cycle names its own motion.
    let after = line_of(&text, "G80") + 1;
    let got = before_each_for(Reader::LinuxCnc, &text, &[after], Scope::Strict);
    assert!(got[0].is_ok(), "{:?}", got[0]);
}

#[test]
fn g98_returns_to_the_higher_of_the_old_z_and_r_and_g99_to_r() {
    let up = linuxcnc::read("G90\nG0 X0 Y0 Z5\nG98 G81 X1 Y1 Z-3 R1\nG0\n", 5).unwrap();
    assert_eq!(up.position, [Some(1.0), Some(1.0), Some(5.0)]);
    let low = linuxcnc::read("G90\nG0 X0 Y0 Z0\nG98 G81 X1 Y1 Z-3 R2\nG0\n", 5).unwrap();
    assert_eq!(low.position[2], Some(2.0));
    let r = linuxcnc::read("G90\nG0 X0 Y0 Z5\nG99 G81 X1 Y1 Z-3 R1\nG0\n", 5).unwrap();
    assert_eq!(r.position[2], Some(1.0));
}
