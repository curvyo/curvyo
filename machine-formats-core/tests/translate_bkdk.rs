//! `specs/bkdk-canonical-machine-interface` S1-C10, S1-C11, S1-C13, S1-C14, S1-C18: the translator
//! from canonical text to a dialect's text with its line map, against the goldens in
//! `tests/fixtures/canonical/` (`CURVYO_BLESS=1` rewrites them). The map file has one line per
//! output line: the canonical line of its block, or `-`.
#![allow(clippy::unwrap_used, missing_docs)]

use std::path::PathBuf;

use machine_formats_core::gcode::Dialect;
use machine_formats_core::gcode::canonical::{
    Facts, Family, JobMode, Reader, Refusal, Translation, default_key, parse, write_dialect,
};
use machine_formats_core::laser;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/canonical")
}

fn input(case: &str) -> String {
    std::fs::read_to_string(dir().join(format!("{case}.ngc"))).unwrap()
}

fn translate(text: &str, key: &str) -> Result<Translation, Refusal> {
    write_dialect(
        &parse(text).unwrap(),
        key,
        &Facts::default(),
        &machine_formats_core::gcode::canonical::Setup::default(),
    )
}

fn golden(name: &str, text: &str) {
    let path = dir().join(name);
    if std::env::var_os("CURVYO_BLESS").is_some() {
        std::fs::write(&path, text).unwrap();
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(want == text, "{name} differs from its golden:\n{text}");
}

fn map_text(t: &Translation) -> String {
    t.line_map
        .iter()
        .map(|&b| {
            if b == 0 {
                "-\n".to_owned()
            } else {
                format!("{b}\n")
            }
        })
        .collect()
}

fn words(refusal: &Refusal) -> String {
    refusal.text(Reader::Connector)
}

// ------------------------------------------------------------------ S1-C18 hello_mill

#[test]
fn s1_c18_hello_mill_translates_to_each_of_the_12_keys_equal_to_its_golden_and_map() {
    let text = input("hello_mill");
    for dialect in Dialect::ALL {
        let key = dialect.key();
        let t = translate(&text, key).unwrap_or_else(|r| panic!("{key}: {}", words(&r)));
        golden(&format!("hello_mill.{key}.gcode"), &t.text);
        golden(&format!("hello_mill.{key}.map"), &map_text(&t));
        assert_eq!(
            t.line_map.len(),
            t.text.matches('\n').count(),
            "{key}: one map entry per output line"
        );
    }
}

/// The 1-based lines of `needle` in the canonical text.
fn canonical_line(case: &str, starts: &str) -> u32 {
    let at = input(case)
        .lines()
        .position(|l| l.starts_with(starts))
        .unwrap();
    u32::try_from(at + 1).unwrap()
}

#[test]
fn s1_c18_the_map_names_each_blocks_lines_and_no_block_for_what_the_translator_adds() {
    let t = translate(&input("hello_mill"), "mill-linuxcnc").unwrap();
    let lines: Vec<&str> = t.text.lines().collect();
    let block_of = |needle: &str| {
        let k = lines.iter().position(|l| l.starts_with(needle)).unwrap();
        t.line_map[k]
    };
    // the header, the preamble and the end are the translator's own
    assert_eq!(block_of("(hello_mill"), 0, "the title comment");
    assert_eq!(block_of("G21"), 0, "preamble");
    assert_eq!(
        block_of("M30"),
        canonical_line("hello_mill", "M2"),
        "the dialect's end is the program's own M2"
    );
    // an instruction's line names its own line
    assert_eq!(
        block_of("G1 X30"),
        canonical_line("hello_mill", "G1 X30 Y10")
    );
    // the first tool's load names its `T1 M6`
    assert_eq!(block_of("T1 M6"), canonical_line("hello_mill", "T1 M6"));
    // a canned cycle's lines (`G98 G81`, the next hole, `G80`) all name the first hole's block
    let cycle = canonical_line("hello_mill", "G98 G81");
    for needle in ["G98 G81", "X25 Y15", "X20 Y22", "G80"] {
        assert_eq!(block_of(needle), cycle, "{needle}");
    }
    // every line of a change names the change: the pause lines of a manual dialect, the `M6` here
    let grbl = translate(&input("hello_mill"), "mill-grbl").unwrap();
    let change = canonical_line("hello_mill", "T2 M6");
    let named: Vec<&str> = grbl
        .text
        .lines()
        .zip(&grbl.line_map)
        .filter(|(_, b)| **b == change)
        .map(|(l, _)| l)
        .collect();
    assert!(
        named.iter().any(|l| l.contains("Tool change: T2")) && named.contains(&"M0"),
        "the manual pause is the change's: {named:?}"
    );
}

#[test]
fn s1_c18_expanded_holes_name_their_own_hole_and_a_raise_the_program_lacks_names_no_block() {
    // grbl has no canned cycle: each hole is its own block; the file has no final raise, so the
    // writer's `G0 Z5` after `M5` is its own
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S9000\nG0 Z5\n\
                G98 G81 X1 Y1 Z-2 R1 F100\nX2 Y1\nG80\nM5\nM2\n";
    let t = translate(text, "mill-grbl").unwrap();
    let lines: Vec<(&str, u32)> = t.text.lines().zip(t.line_map.iter().copied()).collect();
    let first = lines
        .iter()
        .find(|(l, _)| l.starts_with("G1 Z-2"))
        .unwrap()
        .1;
    let second = lines
        .iter()
        .rev()
        .find(|(l, _)| l.starts_with("G1 Z-2"))
        .unwrap()
        .1;
    assert_eq!((first, second), (6, 7), "one block per hole");
    let raise = lines
        .iter()
        .rev()
        .find(|(l, _)| l.starts_with("G0 Z5"))
        .unwrap();
    assert_eq!(raise.1, 0, "the writer's own raise names no block");
}

// ------------------------------------------------------------------ S1-C10 all_words

#[test]
fn s1_c10_all_words_translates_to_each_dialect_that_has_the_words_and_is_refused_by_the_others() {
    let text = input("all_words");
    let mut refused = Vec::new();
    for dialect in Dialect::ALL {
        let key = dialect.key();
        match translate(&text, key) {
            Ok(t) => {
                golden(&format!("all_words.{key}.gcode"), &t.text);
                golden(&format!("all_words.{key}.map"), &map_text(&t));
            }
            Err(r) => {
                golden(&format!("all_words.{key}.txt"), &format!("{}\n", words(&r)));
                refused.push(key);
            }
        }
    }
    assert_eq!(refused, ["mill-smoothie", "mill-duet"]);
}

#[test]
fn s1_c10_the_spindle_words_reach_the_text_in_their_own_spelling() {
    let t = translate(&input("all_words"), "mill-linuxcnc").unwrap();
    for want in [
        "G54", "M8", "G4 P0.5", "M0", "M9", "M5", "M4 S9000", "M7", "T2 M6", "G98 G83", "M30",
    ] {
        assert!(
            t.text.lines().any(|l| l.starts_with(want)),
            "{want} is missing:\n{}",
            t.text
        );
    }
    let no_offset = translate(&input("hello_mill"), "mill-linuxcnc").unwrap();
    assert!(
        !no_offset.text.lines().any(|l| l == "G54"),
        "without a G54 the text selects no offset"
    );
}

#[test]
fn s1_c10_the_output_words_parse_and_translation_refuses_them_until_slice_2() {
    let text = input("all_words_outputs");
    parse(&text).unwrap();
    let mut seen = String::new();
    for dialect in Dialect::ALL {
        let r = translate(&text, dialect.key()).unwrap_err();
        seen = words(&r);
        assert_eq!(seen, "Line 6: output 1 is not mapped on this machine");
    }
    golden("all_words_outputs.txt", &format!("{seen}\n"));
}

#[test]
fn s1_c10_a_pause_is_the_dialects_own_pause_word() {
    let t = translate(&input("all_words"), "mill-grbl").unwrap();
    assert!(t.text.lines().any(|l| l == "M0"));
    let text =
        "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\nM0\nG0 X1\nM5\nM2\n";
    let duet = translate(text, "mill-duet").unwrap();
    assert!(duet.text.lines().any(|l| l == "M226"), "{}", duet.text);
}

// ------------------------------------------------------------------ S1-C13 a word the dialect lacks

#[test]
fn s1_c13_a_dialect_without_a_word_the_job_uses_refuses_naming_dialect_word_and_line() {
    let text =
        "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\nM4 S9000\nG0 X1\nM5\nM2\n";
    let refused = translate(text, "mill-smoothie").unwrap_err();
    assert_eq!(
        words(&refused),
        "Line 5: M4 is not in the mill-smoothie dialect"
    );
    assert_eq!((refused.line, refused.word.as_str()), (5, "M4"));
    assert!(translate(text, "mill-linuxcnc").is_ok());
    let coolant = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nM7\nG0 Z5\nM5\nM2\n";
    assert_eq!(
        words(&translate(coolant, "mill-duet").unwrap_err()),
        "Line 4: M7 is not in the mill-duet dialect"
    );
}

#[test]
fn s1_c13_the_first_refusal_in_the_file_wins_between_a_missing_word_and_an_unmapped_output() {
    let early = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nM64 P1\nM4 S9000\nG0 Z5\nM5\nM2\n";
    assert_eq!(
        words(&translate(early, "mill-smoothie").unwrap_err()),
        "Line 4: output 1 is not mapped on this machine"
    );
    let late = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nM4 S9000\nM64 P1\nG0 Z5\nM5\nM2\n";
    assert_eq!(
        words(&translate(late, "mill-smoothie").unwrap_err()),
        "Line 4: M4 is not in the mill-smoothie dialect"
    );
}

#[test]
fn s1_c13_the_spindle_stays_off_between_m5_and_the_next_m3_and_a_move_with_it_off_is_refused() {
    let again = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\nM5\nM3 S9000\nG0 X1\nM5\nM2\n";
    let t = translate(again, "mill-grbl").unwrap();
    assert_eq!(
        t.text.matches("M3 S9000").count(),
        2,
        "the second M3 is written:\n{}",
        t.text
    );
    let off = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\nM5\nG0 X1\nM3 S9000\nM5\nM2\n";
    assert_eq!(
        words(&translate(off, "mill-grbl").unwrap_err()),
        "Line 6: a move with the spindle off cannot be translated yet"
    );
}

#[test]
fn s1_c13_an_m3_after_an_m4_is_written_even_at_the_same_speed() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\nM4 S9000\nG0 X1\nM3 S9000\nG0 X2\nM5\nM2\n";
    let t = translate(text, "mill-grbl").unwrap();
    let spindle: Vec<&str> = t
        .text
        .lines()
        .filter(|l| l.starts_with('M') && l.contains(" S"))
        .collect();
    assert_eq!(spindle, ["M3 S9000", "M4 S9000", "M3 S9000"]);
}

#[test]
fn s1_c13_a_job_that_starts_with_m4_starts_the_spindle_counter_clockwise() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM4 S9000\nG0 Z5\nM5\nM2\n";
    let t = translate(text, "mill-linuxcnc").unwrap();
    assert!(t.text.lines().any(|l| l == "M4 S9000"), "{}", t.text);
    assert!(!t.text.lines().any(|l| l.starts_with("M3 S")));
}

// ------------------------------------------------------------------ S1-C14 clear height from the program

#[test]
fn s1_c14_a_canned_cycle_returns_to_the_height_the_program_stood_at() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\nG0 Z20\n\
                G98 G81 X1 Y1 Z-2 R1 F100\nX2 Y1\nG80\nG0 Z5\nM5\nM2\n";
    let t = translate(text, "mill-linuxcnc").unwrap();
    let lines: Vec<&str> = t.text.lines().collect();
    let cycle = lines.iter().position(|l| l.starts_with("G98 G81")).unwrap();
    assert_eq!(
        lines[cycle - 1],
        "G0 X1 Y1",
        "over the first hole\n{}",
        t.text
    );
    assert_eq!(
        lines[cycle - 2],
        "G0 Z20",
        "at the height it stood at\n{}",
        t.text
    );
    assert_eq!(
        lines[cycle + 3],
        "G0 Z20",
        "the cycle ends there, not at a config's height:\n{}",
        t.text
    );
}

#[test]
fn s1_c14_a_return_height_above_the_head_is_refused_with_the_adr_text() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\n\
                G98 G81 X1 Y1 Z-2 R8 F100\nG0 Z5\nM5\nM2\n";
    assert_eq!(
        words(&translate(text, "mill-linuxcnc").unwrap_err()),
        "Line 5: R8 above the safe height cannot be translated yet"
    );
}

// ------------------------------------------------------------------ S1-C11, kinds' defaults, keys

#[test]
fn s1_c11_the_dropped_words_come_back_as_warnings_with_their_lines() {
    let t = translate(&input("hello_mill"), "mill-grbl").unwrap();
    let line = canonical_line("hello_mill", "G80");
    assert_eq!(
        t.warnings
            .iter()
            .map(|w| (w.line, w.word.as_str()))
            .collect::<Vec<_>>(),
        [(line, "G80")]
    );
}

#[test]
fn the_kinds_default_key_is_the_dialect_of_its_family_and_a_laser_has_none_on_linuxcnc() {
    assert_eq!(
        default_key(JobMode::Spindle, Family::Grbl),
        Some("mill-grbl")
    );
    assert_eq!(
        default_key(JobMode::Spindle, Family::GrblHal),
        Some("mill-grblhal")
    );
    assert_eq!(
        default_key(JobMode::Spindle, Family::LinuxCnc),
        Some("mill-linuxcnc")
    );
    assert_eq!(
        default_key(JobMode::Laser, Family::Grbl),
        Some("laser-grbl")
    );
    assert_eq!(
        default_key(JobMode::Laser, Family::GrblHal),
        Some("laser-grblhal")
    );
    assert_eq!(default_key(JobMode::Laser, Family::LinuxCnc), None);
    assert_eq!(
        default_key(JobMode::Spindle, Family::Smoothie),
        Some("mill-smoothie")
    );
    assert_eq!(
        default_key(JobMode::Spindle, Family::Duet),
        Some("mill-duet")
    );
    assert_eq!(
        default_key(JobMode::Laser, Family::Smoothie),
        Some("laser-smoothie")
    );
    assert_eq!(default_key(JobMode::Laser, Family::Duet), None);
    for mode in [JobMode::Spindle, JobMode::Laser] {
        for family in [
            Family::Grbl,
            Family::GrblHal,
            Family::LinuxCnc,
            Family::Smoothie,
            Family::Duet,
        ] {
            if let Some(key) = default_key(mode, family) {
                assert!(
                    Dialect::parse(key).is_some() || laser::Dialect::parse(key).is_some(),
                    "{key} is a key of the crate"
                );
            }
        }
    }
}

#[test]
fn an_unknown_key_and_a_key_of_the_other_mode_are_refused() {
    let mill = input("hello_mill");
    assert_eq!(
        words(&translate(&mill, "mill-foo").unwrap_err()),
        "the dialect mill-foo is not known here"
    );
    assert_eq!(
        words(&translate(&mill, "laser-grbl").unwrap_err()),
        "laser-grbl is not a dialect for a spindle job"
    );
    let laser = input("raster_line");
    assert_eq!(
        words(&translate(&laser, "mill-grbl").unwrap_err()),
        "mill-grbl is not a dialect for a laser job"
    );
}

#[test]
fn a_tool_without_a_name_gets_a_pause_text_without_a_trailing_space() {
    let t = translate(&input("hello_mill"), "mill-grbl").unwrap();
    assert!(
        t.text.lines().any(|l| l == "(Tool change: T2)"),
        "{}",
        t.text
    );
}

// ------------------------------------------------------------------ S1-C15, S1-C16 the laser map

#[test]
fn s1_c15_a_merged_raster_line_is_one_block_and_the_laser_header_names_none() {
    let facts = Facts {
        s_max: 255,
        air: None,
    };
    let t = write_dialect(
        &parse(&input("raster_line")).unwrap(),
        "laser-grbl",
        &facts,
        &machine_formats_core::gcode::canonical::Setup::default(),
    )
    .unwrap();
    let marker = canonical_line("raster_line", "(curvyo raster");
    let moves: Vec<(&str, u32)> = t
        .text
        .lines()
        .zip(t.line_map.iter().copied())
        .filter(|(l, _)| l.starts_with("G1 "))
        .collect();
    assert_eq!(moves.len(), 3, "{moves:?}");
    assert!(moves.iter().all(|(_, b)| *b == marker), "{moves:?}");
    assert_eq!(t.line_map[0], 0, "the header comment");
    assert_eq!(*t.line_map.last().unwrap(), 0, "the end");
    // the same text as the first cut's golden
    golden("raster_line.laser-grbl.s255.map", &map_text(&t));
    assert_eq!(
        t.text,
        std::fs::read_to_string(dir().join("raster_line.laser-grbl.s255.gcode")).unwrap()
    );
}

#[test]
fn s1_c13_a_laser_with_a_pump_maps_the_flow_and_without_one_refuses_the_marker() {
    let text = input("air_pump");
    let with = Facts {
        s_max: 1000,
        air: Some(laser::AirDrive::Analog { output: 3 }),
    };
    let t = write_dialect(
        &parse(&text).unwrap(),
        "laser-grbl",
        &with,
        &machine_formats_core::gcode::canonical::Setup::default(),
    )
    .unwrap();
    assert_eq!(
        t.text,
        std::fs::read_to_string(dir().join("air_pump.laser-grbl.gcode")).unwrap()
    );
    let refused = write_dialect(
        &parse(&text).unwrap(),
        "laser-grbl",
        &Facts::default(),
        &machine_formats_core::gcode::canonical::Setup::default(),
    )
    .unwrap_err();
    assert_eq!(
        words(&refused),
        "Line 5: add-on air is not mapped on this machine"
    );
}
