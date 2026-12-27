//! S3j-C7 and C13: the state before a line, read from the four `cnc_smoothie_*` and four
//! `cnc_duet_*` fixtures, against a hand-written table. The expectations come from the words of
//! the job text read by hand (units, distance, plane, work system, spindle, feed, position,
//! the dwell); what a real board does with them is not run here (ADR fmbs).

use super::{Modal, Reader, Scope, Spindle, Unrebuildable, before_each_for};

fn fixture(reader: Reader, name: &str) -> String {
    let (dir, prefix, ext) = match reader {
        Reader::Smoothie => ("smoothie_jobs", "cnc_smoothie", "gcode"),
        _ => ("duet_jobs", "cnc_duet", "g"),
    };
    let path = format!(
        "{}/tests/fixtures/{dir}/{prefix}_{name}.{ext}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The first line (1-based) that contains `needle` after the line `after`.
fn line_of(text: &str, needle: &str, after: usize) -> u32 {
    let at = text
        .lines()
        .enumerate()
        .skip(after)
        .find(|(_, l)| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle}"))
        .0;
    u32::try_from(at + 1).unwrap()
}

fn read(reader: Reader, text: &str, line: u32) -> Result<Modal, Unrebuildable> {
    before_each_for(reader, text, &[line], Scope::Strict).remove(0)
}

fn at(reader: Reader, text: &str, needle: &str) -> Modal {
    read(reader, text, line_of(text, needle, 0)).unwrap()
}

/// What one row of the table says.
struct Want {
    incremental: bool,
    spindle: Spindle,
    power: f64,
    feed: Option<f64>,
    spin_up: Option<f64>,
    position: [Option<f64>; 3],
}

impl Want {
    fn running(position: [Option<f64>; 3]) -> Self {
        Self {
            incremental: false,
            spindle: Spindle::Constant,
            power: 12000.0,
            feed: None,
            spin_up: None,
            position,
        }
    }

    fn feed(self, feed: f64) -> Self {
        Self {
            feed: Some(feed),
            ..self
        }
    }

    fn check(&self, got: &Modal, case: &str) {
        // the groups every row of the table shares: millimetres, plane XY, work system G54, no coolant
        assert!(!got.inches, "{case}: units");
        assert_eq!(got.plane, 17, "{case}: plane");
        assert_eq!(got.work, 54, "{case}: work system");
        assert!(!got.mist && !got.flood, "{case}: coolant");
        assert_eq!(got.incremental, self.incremental, "{case}: distance");
        assert_eq!(got.spindle, self.spindle, "{case}: spindle");
        assert!((got.power - self.power).abs() < 1e-9, "{case}: S");
        assert_eq!(got.feed, self.feed, "{case}: feed");
        assert_eq!(got.spin_up, self.spin_up, "{case}: dwell");
        for (axis, (got, want)) in got.position.iter().zip(self.position).enumerate() {
            match (got, want) {
                (Some(g), Some(w)) => assert!((g - w).abs() < 1e-9, "{case}: axis {axis}"),
                (None, None) => {}
                other => panic!("{case}: axis {axis}: {other:?}"),
            }
        }
    }
}

fn p(x: f64, y: f64, z: f64) -> [Option<f64>; 3] {
    [Some(x), Some(y), Some(z)]
}

/// The table of the four fixtures: the Duet's text is the Smoothie's but for the start-up line,
/// the pause word and the dwell unit, so one table checks both readers.
fn table(reader: Reader) {
    let two = fixture(reader, "two_parts");
    let tool = fixture(reader, "tool_change");
    let drill = fixture(reader, "drill_peck");
    let lines = fixture(reader, "program_lines");
    // two parts: spindle on and the rapid to the first part; the plunge; the first arc
    Want::running(p(38.605, 110.813, 5.0)).check(
        &at(reader, &two, "G1 Z-1 F300"),
        "two_parts before the plunge",
    );
    Want::running(p(38.605, 110.813, -1.0)).feed(300.0).check(
        &at(reader, &two, "G2 X41.396"),
        "two_parts before the first arc",
    );
    // drill peck, plain drills: each hole is moves, so the state is the moves'
    Want::running(p(30.0, 110.0, 0.5)).check(
        &at(reader, &drill, "G1 Z-2 F300"),
        "drill_peck before the first plunge",
    );
    let inside = line_of(&drill, "G1 Z-4", 0);
    Want::running(p(30.0, 110.0, -1.8)).feed(300.0).check(
        &read(reader, &drill, inside).unwrap(),
        "drill_peck inside a hole",
    );
    let second = line_of(&drill, "G0 X60", 0);
    Want::running(p(30.0, 110.0, 5.0)).feed(300.0).check(
        &read(reader, &drill, second).unwrap(),
        "drill_peck at the second hole",
    );
    // tool change: the line after the pause has the spindle off, the one after the spin-up dwell
    // has it running with the dwell the text waits for
    let pause = line_of(
        &tool,
        if reader == Reader::Smoothie {
            "M600"
        } else {
            "M226"
        },
        0,
    );
    let after_pause = read(reader, &tool, pause + 1).unwrap();
    Want {
        spindle: Spindle::Off,
        ..Want::running(p(130.0, 110.0, 30.0)).feed(300.0)
    }
    .check(&after_pause, "tool_change the line after the pause");
    Want {
        spin_up: Some(3.0),
        ..Want::running(p(130.0, 110.0, 5.0)).feed(300.0)
    }
    .check(
        &at(reader, &tool, "G0 X71.588 Y100"),
        "tool_change after the spin-up",
    );
    // program lines: G91 typed, still written; a relative start has no position, so no restart
    // line of it can be rebuilt (S1-C33's way)
    let from = line_of(&lines, "G0 X0 Y0 Z5", 0);
    assert_eq!(
        read(reader, &lines, from),
        Err(Unrebuildable::HeadPosition),
        "program_lines under G91"
    );
}

#[test]
fn smoothie_state_before_a_line_of_the_four_fixtures_is_the_hand_table() {
    table(Reader::Smoothie);
}

#[test]
fn duet_state_before_a_line_of_the_four_fixtures_is_the_hand_table() {
    table(Reader::Duet);
}

#[test]
fn the_dwell_word_of_each_controller_is_read_in_its_own_unit() {
    let smoothie = "G21 G90\nG0 X0 Y0 Z5\nM3 S1000\nG4 S3\nG0 X1\n";
    let got = read(Reader::Smoothie, smoothie, 5).unwrap();
    assert_eq!(got.spin_up, Some(3.0));
    assert!(
        (got.power - 1000.0).abs() < 1e-9,
        "the dwell's S is not the spindle's"
    );
    let duet = "M453\nG21 G90\nG0 X0 Y0 Z5\nM3 S1000\nG4 P2500\nG0 X1\n";
    let got = read(Reader::Duet, duet, 6).unwrap();
    assert_eq!(got.spin_up, Some(2.5));
    assert!((got.power - 1000.0).abs() < 1e-9);
}

#[test]
fn a_dwell_in_the_other_controllers_unit_is_refused_by_its_word() {
    let smoothie = "G21 G90\nG0 X0 Y0 Z5\nM3 S1000\nG4 P2\nG0 X1\n";
    assert_eq!(
        read(Reader::Smoothie, smoothie, 5).err(),
        Some(Unrebuildable::Word("G4 P".to_owned()))
    );
    assert_eq!(
        Unrebuildable::Word("G4 P".to_owned()).text(5),
        "Cannot rebuild the state before line 5: G4 P"
    );
    let duet = "G21 G90\nG0 X0 Y0 Z5\nM3 S1000\nG4 S2\nG0 X1\n";
    assert_eq!(
        read(Reader::Duet, duet, 5).err(),
        Some(Unrebuildable::Word("G4 S".to_owned()))
    );
}

#[test]
fn words_the_readers_do_not_know_are_named() {
    for reader in [Reader::Smoothie, Reader::Duet] {
        for (line, cause) in [
            ("G92 X0", "G92"),
            ("M62 P0", "M62"),
            ("G28", "G28"),
            ("M8", "M8"),
            ("M7", "M7"),
        ] {
            let text = format!("G21 G90\nG0 X0 Y0\n{line}\nG0 X1\n");
            assert_eq!(
                read(reader, &text, 5).err(),
                Some(Unrebuildable::Word(cause.to_owned())),
                "{reader:?}: {line}"
            );
        }
    }
}

#[test]
fn the_start_up_and_pause_words_are_each_controllers_own() {
    // `M453` is the Duet's, `M600` the Smoothie's, `M226` the Duet's: on the other reader they are
    // words it does not know
    let with = |word: &str| format!("G21 G90\nG0 X0 Y0\n{word}\nG0 X1\n");
    for (reader, word) in [
        (Reader::Duet, "M453"),
        (Reader::Duet, "M226"),
        (Reader::Smoothie, "M600"),
    ] {
        assert!(read(reader, &with(word), 5).is_ok(), "{reader:?}: {word}");
    }
    for (reader, word) in [
        (Reader::Smoothie, "M453"),
        (Reader::Smoothie, "M226"),
        (Reader::Duet, "M600"),
    ] {
        assert_eq!(
            read(reader, &with(word), 5).err(),
            Some(Unrebuildable::Word(word.to_owned())),
            "{reader:?}: {word}"
        );
    }
}
