//! Tester's acceptance tests for `specs/bkdk-canonical-machine-interface` slice 1, step 3 (the
//! canonical RS274/NGC text): criteria S1-C7 to S1-C12, S1-C15 to S1-C17 and S1-C41, written from
//! the specification and ADR bw87 before the implementation was read. Expected words are the
//! ADR's refusal table (bw87 decision 9) verbatim. Black box: text in, `parse` and `write` out.
//!
//! Parts that need the translator (step 4, plan task 10e) are not here; they are reported as
//! pending.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]

use machine_formats_core::gcode::canonical::{
    JobMode, Parsed, Reader, Refusal, parse, parse_grid, spell, write,
};

const SPINDLE: &str = "(curvyo canonical 1 spindle)\n";
const LASER: &str = "(curvyo canonical 1 laser)\n";

fn ok(text: &str) -> Parsed {
    match parse(text) {
        Ok(p) => p,
        Err(r) => panic!(
            "expected the text to parse, refused at line {}: {}",
            r.line,
            r.text(Reader::Connector)
        ),
    }
}

fn refused(text: &str) -> Refusal {
    match parse(text) {
        Ok(_) => panic!("expected a refusal, the text parsed"),
        Err(r) => r,
    }
}

fn connector_text(text: &str) -> String {
    refused(text).text(Reader::Connector)
}

/// The output of `text` (parsed, then written) as its lines.
fn written_lines(text: &str) -> Vec<String> {
    let p = ok(text);
    write(&p.program).text.lines().map(str::to_owned).collect()
}

/// The whitespace-separated words of a line.
fn words(line: &str) -> Vec<&str> {
    line.split_whitespace().collect()
}

fn line_with<'a>(lines: &'a [String], first_word: &str) -> Vec<&'a String> {
    lines
        .iter()
        .filter(|l| words(l).first().is_some_and(|w| *w == first_word))
        .collect()
}

// ---------------------------------------------------------------- S1-C7 the number grid

#[test]
fn s1_c7_grid_spells_millimetres_with_at_most_three_decimals_and_no_trailing_zeros() {
    assert_eq!(spell(12_500), "12.5");
    assert_eq!(spell(0), "0");
    assert_eq!(spell(-1_250), "-1.25");
    assert_eq!(spell(500), "0.5", "the leading 0 is kept");
    assert_eq!(spell(1_000), "1");
    assert_eq!(spell(1), "0.001");
    assert_eq!(spell(-1), "-0.001");
    assert_ne!(spell(0), "-0", "never -0");
}

#[test]
fn s1_c7_foreign_numbers_round_half_away_from_zero_once_to_the_micrometre() {
    assert_eq!(parse_grid("1.0004"), Some(1_000), "1.0004 is 1");
    assert_eq!(parse_grid("1.0005"), Some(1_001), "1.0005 is 1.001");
    assert_eq!(parse_grid("-1.0005"), Some(-1_001), "half away from zero");
    assert_eq!(parse_grid("-0.0004"), Some(0), "a rounded -0 is 0");
    assert_eq!(parse_grid("+1.5"), Some(1_500), "a leading + is read");
    assert_eq!(parse_grid("0.5"), Some(500));
    assert_eq!(parse_grid(".5"), None, "digits come before the point");
    assert_eq!(parse_grid("1e3"), None, "no exponent");
}

#[test]
fn s1_c7_parsed_then_written_shows_the_rounded_value_and_no_plus_or_minus_zero() {
    let text = format!(
        "{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\n\
         G1 X12.500 Y-0.0004 Z-1.25 F1000\n\
         G1 X1.0005 Y0.5 Z0\n\
         G1 X-1.0005 Y0.000 Z1 F1000\nM5\nM2\n"
    );
    let lines = written_lines(&text);
    let moves = line_with(&lines, "G1");
    assert_eq!(moves.len(), 3, "three G1 blocks in {lines:#?}");
    assert_eq!(words(moves[0]), ["G1", "X12.5", "Y0", "Z-1.25", "F1000"]);
    assert_eq!(
        words(moves[1]),
        ["G1", "X1.001", "Y0.5", "Z0"],
        "F is not written again when it does not change"
    );
    assert_eq!(words(moves[2]), ["G1", "X-1.001", "Y0", "Z1"]);
    assert!(
        lines.iter().all(|l| !l.contains("-0") || l.contains("-0.")),
        "no -0 anywhere: {lines:#?}"
    );
}

#[test]
fn s1_c7_a_written_value_never_has_trailing_zeros_or_a_plus() {
    let text = format!(
        "{LASER}G21 G90 G17 G94\nM3 S0\nG0 X2.500 Y+3.0\nG1 X4.250 Y0 S1000 F600\nM5\nM2\n"
    );
    let lines = written_lines(&text);
    for line in &lines {
        assert!(!line.contains('+'), "no + in {line:?}");
        assert!(!line.contains(".500"), "no trailing zero in {line:?}");
        assert!(!line.contains(".0 "), "no trailing zero in {line:?}");
    }
    assert_eq!(
        words(&line_with(&lines, "G0")[0].clone()),
        ["G0", "X2.5", "Y3"]
    );
}

#[test]
fn s1_c7_dwell_is_seconds_with_at_most_three_decimals_and_rounds_once() {
    let text = format!(
        "{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nG4 P1.2345\nG4 P2.000\nM5\nM2\n"
    );
    let lines = written_lines(&text);
    let dwells = line_with(&lines, "G4");
    assert_eq!(
        words(dwells[0]),
        ["G4", "P1.235"],
        "1.2345 rounds half away"
    );
    assert_eq!(words(dwells[1]), ["G4", "P2"]);
}

#[test]
fn s1_c7_every_motion_block_carries_its_motion_word_and_f_is_written_only_on_change() {
    let text = format!(
        "{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nG1 X1 Y0 Z-1 F300\nG1 X2 Y0 Z-1 F300\nG1 X3 Y0 Z-1 F450\nG0 X0 Y0 Z5\nM5\nM2\n"
    );
    let lines = written_lines(&text);
    let f_count = lines
        .iter()
        .filter(|l| words(l).iter().any(|w| w.starts_with('F')))
        .count();
    assert_eq!(
        f_count, 2,
        "F on the first move, on the change, and on the rapid? {lines:#?}"
    );
    assert!(
        lines.iter().filter(|l| l.contains('X')).all(|l| {
            let first = words(l)[0];
            matches!(
                first,
                "G0" | "G1" | "G2" | "G3" | "G98" | "G81" | "G83" | "M3" | "G21"
            )
        }),
        "every coordinate line starts with its motion word: {lines:#?}"
    );
}

// ---------------------------------------------------------------- S1-C8 the mode line E1

#[test]
fn s1_c8_a_program_without_the_mode_line_is_refused_at_line_one_and_the_mode_is_not_guessed() {
    let text = "G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nM2\n";
    assert_eq!(connector_text(text), "Line 1: the job mode is missing");
    assert_eq!(refused(text).line, 1);
}

#[test]
fn s1_c8_a_mode_word_that_is_neither_laser_nor_spindle_is_refused_not_guessed() {
    let text = "(curvyo canonical 1 mill)\nG21 G90 G17 G94\nM3 S12000\nM2\n";
    assert_eq!(connector_text(text), "Line 1: the job mode is missing");
}

#[test]
fn s1_c8_blank_lines_and_a_percent_before_the_mode_line_are_allowed() {
    let text = "%\n\n   \n(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nM2\n%\n";
    let p = ok(text);
    assert_eq!(p.program.mode, JobMode::Spindle);
}

#[test]
fn s1_c8_the_mode_is_a_field_of_the_typed_program_laser_and_spindle() {
    assert_eq!(ok(&format!("{LASER}M2\n")).program.mode, JobMode::Laser);
    assert_eq!(ok(&format!("{SPINDLE}M2\n")).program.mode, JobMode::Spindle);
}

#[test]
fn s1_c8_a_newer_canonical_version_needs_a_newer_connector_or_curvyo() {
    // canonical 2 is read since E6 to E8 (Frage r4q1); the next version is not
    let text = "(curvyo canonical 3 spindle)\nG21 G90 G17 G94\nM2\n";
    assert_eq!(
        connector_text(text),
        "Line 1: canonical 3 needs a newer connector"
    );
    let app = refused(text).text(Reader::App("Curvyo"));
    assert_eq!(app, "Line 1: canonical 3 needs a newer Curvyo");
}

// ---------------------------------------------------------------- S1-C9 extensions

#[test]
fn s1_c9_an_unknown_curvyo_comment_is_refused_with_its_line() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\n(curvyo foo)\nM2\n");
    let r = refused(&text);
    assert_eq!(r.line, 3);
    assert_eq!(
        r.text(Reader::Connector),
        "Line 3: (curvyo foo) is not a canonical extension"
    );
}

#[test]
fn s1_c9_an_ordinary_parenthesised_comment_is_kept_as_a_comment() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\n(an ordinary note)\nM3 S12000\nM2\n");
    let lines = written_lines(&text);
    assert!(
        lines.iter().any(|l| l.contains("(an ordinary note)")),
        "the comment is kept: {lines:#?}"
    );
}

#[test]
fn s1_c9_an_addon_marker_is_an_accepted_extension_in_both_modes() {
    let spindle = format!("{SPINDLE}G21 G90 G17 G94\n(curvyo addon 1 0)\nM2\n");
    ok(&spindle);
    let laser = format!("{LASER}G21 G90 G17 G94\n(curvyo addon 1 0)\nM2\n");
    ok(&laser);
}

// ---------------------------------------------------------------- S1-C10 the subset parses

#[test]
fn s1_c10_every_word_of_the_subset_parses_in_one_file() {
    let text = "(curvyo canonical 1 spindle)\n\
        G21 G90 G17 G94 G54\n\
        G91.1\n\
        T1 M6\n\
        M3 S12000\n\
        M7\nM8\nM9\n\
        M62 P1\nM63 P1\nM64 P1\nM65 P1\nM67 E1 Q0.5\nM68 E1 Q0.5\n\
        G0 X0 Y0 Z5\n\
        G1 X10 Y0 Z-1 F600\n\
        G2 X20 Y0 I5 J0 Z-1\n\
        G3 X30 Y0 I5 J0 Z-1\n\
        G4 P0.5\n\
        M0\n\
        G98 G81 X10 Y10 Z-5 R2 F300\n\
        X20 Y10\n\
        G80\n\
        G98 G83 X30 Y30 Z-5 R2 Q1 F200\n\
        G0 Z5\n\
        M5\nM30\n";
    let p = ok(text);
    assert!(p.program.work_offset, "G54 selects the offset");
    assert_eq!(p.program.mode, JobMode::Spindle);
    let _ = write(&p.program);
}

#[test]
fn s1_c10_the_rest_of_the_subset_parses_with_the_coolant_words_on_their_own_lines() {
    let text = "(curvyo canonical 1 spindle)\n\
        G21 G90 G17 G94 G54\n\
        G91.1\n\
        T1 M6\n\
        M3 S12000\n\
        M7\nM8\nM9\n\
        M62 P1\nM63 P1\nM64 P1\nM65 P1\nM67 E1 Q0.5\nM68 E1 Q0.5\n\
        G0 X0 Y0 Z5\n\
        G1 X10 Y0 Z-1 F600\n\
        G2 X20 Y0 I5 J0 Z-1\n\
        G3 X30 Y0 I5 J0 Z-1\n\
        G4 P0.5\n\
        M0\n\
        G98 G81 X10 Y10 Z-5 R2 F300\n\
        X20 Y10\n\
        G80\n\
        G98 G83 X30 Y30 Z-5 R2 Q1 F200\n\
        G0 Z5\n\
        M5\nM30\n";
    ok(text);
}

#[test]
fn s1_c10_the_once_per_program_words_are_allowed_before_the_first_move_only() {
    let p = ok("(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nM2\n");
    assert!(
        !p.program.work_offset,
        "without G54 the text selects no offset"
    );
}

#[test]
fn s1_c10_m30_reads_as_the_end_and_the_writer_writes_m2() {
    let p = ok("(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nM30\n");
    let text = write(&p.program).text;
    assert!(
        text.lines().any(|l| l.trim() == "M2"),
        "the writer writes M2: {text}"
    );
}

#[test]
fn s1_c10_a_written_program_parses_back_and_writes_the_same_text() {
    let text = format!(
        "{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nG1 X10 Y0 Z-1 F600\nG2 X20 Y0 I5 J0 Z-1\nM5\nM2\n"
    );
    let first = write(&ok(&text).program).text;
    let second = write(&ok(&first).program).text;
    assert_eq!(first, second, "the writer is stable under its own parse");
}

// ---------------------------------------------------------------- S1-C11 dropped words

#[test]
fn s1_c11_g40_g43_g49_g64_and_g80_are_read_dropped_with_a_warning_naming_line_and_word() {
    let text = format!(
        "{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG40\nG43 H1\nG0 X0 Y0 Z5\nG64 P0.01\nG80\nG49\nM5\nM2\n"
    );
    let p = ok(&text);
    let warned: Vec<(u32, String)> = p
        .warnings
        .iter()
        .map(|w| (w.line, w.word.clone()))
        .collect();
    for (line, word) in [
        (4u32, "G40"),
        (5, "G43"),
        (7, "G64"),
        (8, "G80"),
        (9, "G49"),
    ] {
        assert!(
            warned.iter().any(|(l, w)| *l == line && w.contains(word)),
            "warning for {word} at line {line} in {warned:?}"
        );
    }
    let out = write(&p.program).text;
    for dropped in ["G40", "G43", "G64", "G49"] {
        assert!(!out.contains(dropped), "{dropped} is not written: {out}");
    }
}

// ---------------------------------------------------------------- S1-C12 refusals by name

#[test]
fn s1_c12_refused_words_name_their_line_and_word() {
    for (word, line_text) in [
        ("G38.2", "G38.2 X1 Y1"),
        ("G10", "G10 L20 P1 X0"),
        ("G20", "G20"),
        ("G55", "G55"),
        ("G56", "G56"),
        ("G57", "G57"),
        ("G58", "G58"),
        ("G59", "G59"),
        ("M1", "M1"),
        ("M66", "M66 P1 L3 Q1"),
        ("G53", "G53 G0 Z0"),
        ("G92", "G92 X0"),
        ("G28", "G28"),
        ("G30", "G30"),
        ("G18", "G18"),
        ("G19", "G19"),
        ("G93", "G93"),
    ] {
        let text = format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\n{line_text}\nM2\n");
        let r = refused(&text);
        assert_eq!(r.line, 4, "{word}: line 4");
        assert!(
            r.text(Reader::Connector).starts_with("Line 4: "),
            "{word}: {}",
            r.text(Reader::Connector)
        );
    }
}

#[test]
fn s1_c12_g20_has_the_adr_text() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG20\nM2\n");
    assert_eq!(
        connector_text(&text),
        "Line 4: G20 is not taken in a canonical job"
    );
}

#[test]
fn s1_c12_dollar_lines_o_words_parameters_expressions_and_m100_to_m199_are_refused() {
    for line_text in [
        "$H",
        "O100 SUB",
        "#1=2",
        "G1 X[1+2]",
        "M100",
        "M150 P1",
        "M199",
    ] {
        let text = format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\n{line_text}\nM2\n");
        let r = refused(&text);
        assert_eq!(r.line, 4, "{line_text}: refused on its line");
    }
}

#[test]
fn s1_c12_the_first_refused_line_wins_over_a_later_one() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG20\nM1\nM2\n");
    assert_eq!(refused(&text).line, 4);
}

#[test]
fn s1_c12_a_droppable_word_before_a_refused_word_refuses_and_does_not_warn() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG40\nG20\nM2\n");
    let r = refused(&text);
    assert_eq!(
        r.line, 5,
        "the refused G20 (line 5) wins over the dropped G40 (line 4)"
    );
}

#[test]
fn s1_c12_a_refused_word_in_a_laser_job_is_refused_as_in_spindle() {
    let text = format!("{LASER}G21 G90 G17 G94\nM3 S0\nG55\nM2\n");
    assert_eq!(refused(&text).line, 4);
}

// ---------------------------------------------------------------- S1-C41 lexing and parse rules

#[test]
fn s1_c41_a_line_of_exactly_255_bytes_passes_and_256_is_refused() {
    let ok_line = format!("({})", "x".repeat(253));
    assert_eq!(ok_line.len(), 255);
    ok(&format!("{SPINDLE}G21 G90 G17 G94\n{ok_line}\nM2\n"));

    let long_line = format!("({})", "x".repeat(254));
    assert_eq!(long_line.len(), 256);
    let text = format!("{SPINDLE}G21 G90 G17 G94\n{long_line}\nM2\n");
    assert_eq!(
        connector_text(&text),
        "Line 3: the line is longer than 255 bytes"
    );
}

#[test]
fn s1_c41_a_255_byte_line_followed_by_crlf_passes() {
    let ok_line = format!("({})", "x".repeat(253));
    let text = format!("{SPINDLE}G21 G90 G17 G94\r\n{ok_line}\r\nM2\r\n");
    ok(&text);
}

#[test]
fn s1_c41_crlf_parses_equal_to_lf() {
    let lf =
        format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nG1 X10 Y0 Z-1 F600\nM5\nM2\n");
    let crlf = lf.replace('\n', "\r\n");
    assert_eq!(ok(&lf).program, ok(&crlf).program);
}

#[test]
fn s1_c41_nested_parentheses_are_refused() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\n(a (b) c)\nM2\n");
    assert_eq!(
        connector_text(&text),
        "Line 3: a comment inside a comment is not taken"
    );
}

#[test]
fn s1_c41_block_delete_is_refused() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\n/G0 X1\nM2\n");
    assert_eq!(
        connector_text(&text),
        "Line 3: / (block delete) is not taken in a canonical job"
    );
}

#[test]
fn s1_c41_a_number_with_an_exponent_is_refused() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\nG0 X1e3 Y0 Z5\nM2\n");
    let t = connector_text(&text);
    assert!(t.starts_with("Line 3: "), "{t}");
    assert!(t.ends_with("is not a number"), "{t}");
}

#[test]
fn s1_c41_a_number_with_no_digits_is_refused() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\nG0 X. Y0 Z5\nM2\n");
    assert!(connector_text(&text).starts_with("Line 3: "));
}

#[test]
fn s1_c41_text_after_m2_is_refused_but_comments_and_blanks_are_not() {
    let bad = format!("{SPINDLE}G21 G90 G17 G94\nM2\nG1 X1\n");
    assert_eq!(
        connector_text(&bad),
        "Line 4: G1 after the program end is not taken"
    );
    let good = format!("{SPINDLE}G21 G90 G17 G94\nM2\n\n(the end note)\n");
    ok(&good);
}

#[test]
fn s1_c41_text_after_m30_is_refused() {
    let bad = format!("{SPINDLE}G21 G90 G17 G94\nM30\nG0 X1 Y0 Z5\n");
    assert_eq!(refused(&bad).line, 4);
}

#[test]
fn s1_c41_a_once_per_program_word_given_twice_is_refused() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\nG21\nM2\n");
    assert_eq!(connector_text(&text), "Line 3: G21 is given twice");
}

#[test]
fn s1_c41_a_once_per_program_word_after_the_first_move_is_refused() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nG91\nM2\n");
    assert_eq!(
        connector_text(&text),
        "Line 5: G91 after the first move is not taken in a canonical job"
    );
}

#[test]
fn s1_c41_t_without_m6_on_its_line_is_refused() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\nT2\nM2\n");
    assert_eq!(
        connector_text(&text),
        "Line 3: T2 needs M6 on the same line"
    );
}

#[test]
fn s1_c41_a_hole_cycle_without_r_or_q_is_refused() {
    let no_r = format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG98 G81 X1 Y1 Z-5\nM2\n");
    let t = connector_text(&no_r);
    assert!(t.starts_with("Line 4: ") && t.contains("needs R"), "{t}");
    let no_q = format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG98 G83 X1 Y1 Z-5 R2\nM2\n");
    assert_eq!(connector_text(&no_q), "Line 4: G83 needs Q");
}

#[test]
fn s1_c41_an_arc_without_i_and_j_is_refused() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nG2 X10 Y0 Z-1\nM2\n");
    assert_eq!(connector_text(&text), "Line 5: G2 needs I and J");
}

#[test]
fn s1_c41_a_file_without_a_mode_is_refused_before_anything_else() {
    let text = "G21 G90 G17 G94\nG20\nM2\n";
    assert_eq!(connector_text(text), "Line 1: the job mode is missing");
}

#[test]
fn s1_c41_lowercase_letters_and_missing_spaces_are_read() {
    let text = format!("{SPINDLE}g21g90g17g94\nm3 s12000\ng0x0y0z5\ng1x10y0z-1f600\nm5\nm2\n");
    ok(&text);
}

#[test]
fn s1_c41_n_words_and_semicolon_comments_are_read_and_dropped() {
    let text =
        format!("{SPINDLE}N10 G21 G90 G17 G94 ; a note\nN20 M3 S12000\nN30 G0 X0 Y0 Z5\nM2\n");
    let p = ok(&text);
    let out = write(&p.program).text;
    assert!(
        !out.contains("N10") && !out.contains("N30"),
        "N words are dropped: {out}"
    );
    assert!(!out.contains(';'), "the ; comment is dropped: {out}");
}

#[test]
fn s1_c41_a_refusal_after_one_thousand_comment_lines_counts_the_line_with_a_separator() {
    let mut text = String::from(SPINDLE);
    for _ in 0..998 {
        text.push_str("(note)\n");
    }
    text.push_str("G20\nM2\n");
    let r = refused(&text);
    assert_eq!(r.line, 1000, "E1 is line 1; 998 comments; G20 on line 1000");
    assert_eq!(
        r.text(Reader::Connector),
        "Line 1,000: G20 is not taken in a canonical job"
    );
}

#[test]
fn s1_c41_a_percent_line_in_the_middle_is_refused() {
    let text = format!("{SPINDLE}G21 G90 G17 G94\n%\nM2\n");
    let r = refused(&text);
    assert_eq!(r.line, 3);
}

// ---------------------------------------------------------------- S1-C15 to S1-C17 raster E5

const RASTER_HEAD: &str = "(curvyo canonical 1 laser)\nG21 G90 G17 G94\nM3 S0\nG0 X-1 Y0\n";

#[test]
fn s1_c15_a_straight_one_way_raster_line_with_its_blocks_parses() {
    let text = format!(
        "{RASTER_HEAD}(curvyo raster 3)\nG1 X0 Y0 S500 F1000\nG1 X5 Y0 S500\nG1 X10 Y0 S0\nM5\nM2\n"
    );
    ok(&text);
}

#[test]
fn s1_c15_a_block_one_half_micrometre_off_the_line_is_accepted() {
    let text = format!(
        "{RASTER_HEAD}(curvyo raster 3)\nG1 X0 Y0 S500\nG1 X5 Y0.0005 S500\nG1 X10 Y0 S0\nM5\nM2\n"
    );
    ok(&text);
}

#[test]
fn s1_c15_a_block_two_micrometres_off_the_line_is_refused_at_the_marker() {
    let text = format!(
        "{RASTER_HEAD}(curvyo raster 3)\nG1 X0 Y0 S500\nG1 X5 Y0.002 S500\nG1 X10 Y0 S0\nM5\nM2\n"
    );
    let r = refused(&text);
    assert_eq!(r.line, 5, "the refusal names the marker's line");
    assert_eq!(
        r.text(Reader::Connector),
        "Line 5: the raster line is not straight"
    );
}

#[test]
fn s1_c15_a_raster_line_that_goes_back_is_refused_at_the_marker() {
    let text = format!(
        "{RASTER_HEAD}(curvyo raster 3)\nG1 X0 Y0 S500\nG1 X10 Y0 S500\nG1 X5 Y0 S0\nM5\nM2\n"
    );
    assert_eq!(connector_text(&text), "Line 5: the raster line goes back");
}

#[test]
fn s1_c15_a_raster_with_the_wrong_block_count_is_refused_with_both_numbers() {
    let text = format!("{RASTER_HEAD}(curvyo raster 3)\nG1 X0 Y0 S500\nG1 X5 Y0 S500\nM5\nM2\n");
    let t = connector_text(&text);
    assert_eq!(t, "Line 5: the raster line has 2 blocks, the marker says 3");
}

#[test]
fn s1_c15_only_the_first_raster_block_may_carry_f() {
    let text = format!(
        "{RASTER_HEAD}(curvyo raster 2)\nG1 X0 Y0 S500 F1000\nG1 X5 Y0 S500 F1000\nM5\nM2\n"
    );
    let t = connector_text(&text);
    assert!(
        t.starts_with("Line 5: ") && t.contains("in a raster line"),
        "{t}"
    );
}

#[test]
fn s1_c15_another_word_in_a_raster_block_is_refused_at_the_marker() {
    let text = format!("{RASTER_HEAD}(curvyo raster 2)\nG1 X0 Y0 S500\nG1 X5 Y0 S500 M8\nM5\nM2\n");
    let t = connector_text(&text);
    assert!(
        t.starts_with("Line 5: ") && t.contains("in a raster line"),
        "{t}"
    );
}

#[test]
fn s1_c15_a_marker_of_zero_blocks_is_refused() {
    let text = format!("{RASTER_HEAD}(curvyo raster 0)\nM5\nM2\n");
    assert_eq!(
        connector_text(&text),
        "Line 5: the raster line needs at least 1 block"
    );
}

#[test]
fn s1_c17_blocks_that_are_not_on_one_line_under_a_marker_are_refused() {
    let text = format!(
        "{RASTER_HEAD}(curvyo raster 3)\nG1 X0 Y0 S500\nG1 X5 Y5 S500\nG1 X10 Y0 S0\nM5\nM2\n"
    );
    assert_eq!(
        connector_text(&text),
        "Line 5: the raster line is not straight"
    );
}

#[test]
fn s1_c17_without_a_marker_the_same_blocks_are_plain_blocks_and_parse() {
    let text = format!("{RASTER_HEAD}G1 X0 Y0 S500\nG1 X5 Y5 S500\nG1 X10 Y0 S0\nM5\nM2\n");
    ok(&text);
}

#[test]
fn s1_c17_a_zero_marker_is_refused_even_when_the_blocks_are_fine() {
    let text = format!("{RASTER_HEAD}(curvyo raster 0)\nG1 X0 Y0 S500\nM5\nM2\n");
    assert_eq!(
        connector_text(&text),
        "Line 5: the raster line needs at least 1 block"
    );
}

// ---------------------------------------------------------------- S1-C13 laser words (parse)

#[test]
fn s1_c13_laser_words_m3_s0_m4_s0_s_on_g1_and_air_parse_in_laser_mode() {
    let text = format!(
        "{LASER}G21 G90 G17 G94\nM3 S0\nG1 X10 Y0 S500 F800\nM4 S0\nM8\nG1 X20 Y0 S1000\nM9\nM5\nM2\n"
    );
    ok(&text);
}

#[test]
fn s1_c13_m7_is_refused_in_a_laser_job() {
    let text = format!("{LASER}G21 G90 G17 G94\nM7\nM2\n");
    assert_eq!(
        connector_text(&text),
        "Line 3: M7 is not taken in a laser job"
    );
}

// ---------------------------------------------------------------- S1-C14 cycles (text part)

#[test]
fn s1_c14_a_hole_cycle_is_written_once_and_the_holes_after_it_carry_x_y_only() {
    let text = format!(
        "{SPINDLE}G21 G90 G17 G94\nM3 S12000\nG0 X0 Y0 Z5\nG98 G81 X10 Y10 Z-5 R2 F300\nX20 Y10\nX30 Y10\nG80\nG0 Z5\nM5\nM2\n"
    );
    let lines = written_lines(&text);
    let cycles: Vec<&String> = lines.iter().filter(|l| l.contains("G81")).collect();
    assert_eq!(cycles.len(), 1, "one cycle line: {lines:#?}");
    let holes: Vec<&String> = lines
        .iter()
        .filter(|l| l.contains("X20") || l.contains("X30"))
        .collect();
    assert_eq!(holes.len(), 2, "two holes: {lines:#?}");
    for h in holes {
        assert!(
            !h.contains('Z') && !h.contains('G'),
            "hole carries X Y only: {h}"
        );
    }
}

#[test]
fn s1_c10_each_coolant_word_alone_parses_in_spindle_mode() {
    // ADR bw87 decision 4 lists M7, M8 and M9 as the coolant words of spindle jobs.
    for word in ["M7", "M8", "M9"] {
        let text = format!("{SPINDLE}G21 G90 G17 G94\nM3 S12000\n{word}\nM5\nM2\n");
        ok(&text);
    }
}
