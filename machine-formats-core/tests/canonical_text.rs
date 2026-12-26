//! The canonical text (`specs/bkdk-canonical-machine-interface` S1-C7 to S1-C9, S1-C11, S1-C12,
//! S1-C15 to S1-C17, S1-C41, ADR bw87): the number grid, the E1 line, the extensions, the words
//! read and dropped, the raster line and one golden per refusal in `tests/fixtures/refuse/`.
#![allow(
    clippy::unwrap_used,
    clippy::redundant_closure_for_method_calls,
    missing_docs
)]

use std::fs;
use std::path::PathBuf;

use machine_formats_core::gcode::canonical::{
    Axes, Coolant, DrillHole, Feed, Instruction, JobMode, Length, PerMille, Program, RasterRun,
    Reader, Reason, Speed, ToolNo, parse, write,
};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

#[test]
fn s1_c41_every_refuse_golden_gives_its_text() {
    let dir = fixtures().join("refuse");
    let mut names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ngc"))
        .collect();
    names.sort();
    assert!(names.len() >= 40, "{} goldens", names.len());
    let mut wrong = Vec::new();
    for path in names {
        let text = fs::read_to_string(&path).unwrap();
        let expected = fs::read_to_string(path.with_extension("txt")).unwrap();
        let got = match parse(&text) {
            Ok(_) => "parsed".to_owned(),
            Err(r) => r.text(Reader::Connector),
        };
        if got != expected.trim_end() {
            wrong.push(format!(
                "{}: {got:?} not {:?}",
                path.display(),
                expected.trim_end()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn s1_c8_the_app_words_a_newer_version_as_a_newer_curvyo() {
    let r = parse("(curvyo canonical 3 laser)\nM2\n").unwrap_err();
    assert_eq!(r.line, 1);
    assert_eq!(r.reason, Reason::NewerVersion(3));
    assert_eq!(
        r.text(Reader::Connector),
        "Line 1: canonical 3 needs a newer connector"
    );
    assert_eq!(
        r.text(Reader::App("Curvyo")),
        "Line 1: canonical 3 needs a newer Curvyo"
    );
}

#[test]
fn s1_c8_the_mode_is_a_field_and_a_file_without_one_is_refused_not_guessed() {
    let laser = parse("(curvyo canonical 1 laser)\nM2\n").unwrap();
    assert_eq!(laser.program.mode, JobMode::Laser);
    let spindle = parse("\n%\n(curvyo canonical 1 spindle)\nM2\n%\n").unwrap();
    assert_eq!(spindle.program.mode, JobMode::Spindle);
    for text in ["M3 S100\n", "(a job)\nM2\n", "G21\nM2\n"] {
        let r = parse(text).unwrap_err();
        assert_eq!(r.reason, Reason::ModeMissing, "{text:?}");
    }
}

#[test]
fn s1_c41_a_crlf_line_end_is_read_as_a_newline() {
    let lf = parse("(curvyo canonical 1 spindle)\nG21\nG0 X1\nM2\n").unwrap();
    let crlf = parse("(curvyo canonical 1 spindle)\r\nG21\r\nG0 X1\r\nM2\r\n").unwrap();
    assert_eq!(lf.program, crlf.program);
    let lone = parse("(curvyo canonical 1 spindle)\rG0 X1\n").unwrap_err();
    assert_eq!(lone.reason, Reason::NotAscii);
}

#[test]
fn s1_c9_an_ordinary_comment_is_kept_and_an_unknown_extension_is_refused() {
    let p = parse("(curvyo canonical 1 spindle)\n(a title)\nG21\n(a note)\nG0 X1\nM2\n(done)\n")
        .unwrap()
        .program;
    assert_eq!(p.header, ["a title"]);
    assert_eq!(p.body[0], Instruction::Comment("a note".to_owned()));
    assert_eq!(
        p.body.last(),
        Some(&Instruction::Comment("done".to_owned()))
    );
    let known = parse("(curvyo canonical 1 laser)\n(curvyo addon air 40)\nM2\n").unwrap();
    assert_eq!(
        known.program.body[0],
        Instruction::Addon {
            id: "air".to_owned(),
            value: 40
        }
    );
    // the extension list is closed, also on a line with words
    let r = parse("(curvyo canonical 1 spindle)\nG0 X1 (curvyo foo)\n").unwrap_err();
    assert_eq!(
        r.text(Reader::Connector),
        "Line 2: (curvyo foo) is not a canonical extension"
    );
}

#[test]
fn s1_c7_f_and_s_are_written_only_when_they_change_and_every_motion_has_its_word() {
    let l = |v: i64| Length(v);
    let mut p = Program::new(JobMode::Laser);
    p.body = vec![
        Instruction::LaserArm { dynamic: true },
        Instruction::Traverse(Axes::xy(l(10_500), l(-1_250))),
        Instruction::Feed {
            to: Axes::xy(l(20_000), l(-1_250)),
            feed: Some(Feed(3_000_000)),
            power: Some(PerMille(500)),
        },
        Instruction::Feed {
            to: Axes::xy(l(30_000), l(-1_250)),
            feed: Some(Feed(3_000_000)),
            power: Some(PerMille(500)),
        },
        Instruction::Feed {
            to: Axes::xy(l(40_000), l(0)),
            feed: Some(Feed(1_500)),
            power: Some(PerMille(0)),
        },
        Instruction::Dwell(machine_formats_core::gcode::canonical::Dwell(1_250)),
        Instruction::SpindleOff,
        Instruction::End,
    ];
    let text = write(&p).text;
    assert_eq!(
        lines(&text),
        [
            "(curvyo canonical 1 laser)",
            "G21 G90 G17 G94",
            "M4 S0",
            "G0 X10.5 Y-1.25",
            "G1 X20 Y-1.25 F3000 S500",
            "G1 X30 Y-1.25",
            "G1 X40 Y0 F1.5 S0",
            "G4 P1.25",
            "M5",
            "M2",
        ]
    );
    assert_eq!(parse(&text).unwrap().program, p);
}

#[test]
fn s1_c7_a_foreign_number_is_rounded_once_and_then_writes_the_rounded_value() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nG0 X1.0004 Y1.0005 Z-1.0005\nM2\n";
    let parsed = parse(text).unwrap().program;
    assert_eq!(
        parsed.body[0],
        Instruction::Traverse(Axes::xyz(Length(1_000), Length(1_001), Length(-1_001)))
    );
    let written = write(&parsed).text;
    assert!(written.contains("G0 X1 Y1.001 Z-1.001\n"), "{written}");
    assert_eq!(parse(&written).unwrap().program, parsed);
}

#[test]
fn s1_c7_g91_is_spelled_as_differences_and_parses_back_to_the_absolute_program() {
    let l = Length;
    let mut p = Program::new(JobMode::Laser);
    p.relative = true;
    p.body = vec![
        Instruction::Traverse(Axes::xy(l(5_000), l(5_000))),
        Instruction::Feed {
            to: Axes::xy(l(8_000), l(1_000)),
            feed: Some(Feed(1_000)),
            power: Some(PerMille(0)),
        },
        Instruction::Arc {
            to: Axes::xy(l(10_000), l(3_000)),
            centre: [l(8_000), l(3_000)],
            clockwise: true,
            feed: Some(Feed(1_000)),
        },
    ];
    let text = write(&p).text;
    assert!(text.contains("G21 G91 G17 G94\n"));
    assert!(text.contains("G0 X5 Y5\n"));
    assert!(text.contains("G1 X3 Y-4 F1\n"), "{text}");
    assert!(text.contains("G2 X2 Y2 I0 J2\n"), "{text}");
    assert_eq!(parse(&text).unwrap().program, p);
}

#[test]
fn s1_c10_every_word_of_the_subset_parses() {
    let text = "(curvyo canonical 1 spindle)\n(all words)\nG21 G90 G17 G94 G91.1\nG54\nT1 M6\nM3 S12000\n\
                G0 Z5\nG0 X1 Y1\nG1 Z-1 F200\nG1 X10 Y1 F600\nG2 X12 Y3 I0 J2\nG3 X10 Y5 I-2 J0\n\
                G4 P0.5\nG98 G81 X5 Y5 Z-3 R0.5 F100\nX6 Y5\nG98 G83 X7 Y7 Z-6 R0.5 Q2 F100\nG0 Z5\n\
                M4 S9000\nM7\nM8\nM9\nM5\nM62 P1\nM63 P1\nM64 P2\nM65 P2\nM67 E0 Q40\nM68 E1 Q10\nM0\n\
                T2 M6\nM30\n";
    let parsed = parse(text).unwrap();
    let kinds = &parsed.program.body;
    assert!(parsed.program.work_offset);
    assert!(kinds.contains(&Instruction::ToolChange {
        tool: ToolNo(2),
        safe_z: None
    }));
    assert!(kinds.contains(&Instruction::Coolant(Coolant::Mist)));
    assert!(kinds.contains(&Instruction::SpindleOn {
        reverse: true,
        speed: Speed(9000)
    }));
    assert!(matches!(kinds[kinds.len() - 1], Instruction::End));
    let holes: Vec<&DrillHole> = kinds
        .iter()
        .filter_map(|i| {
            if let Instruction::Drill(h) = i {
                Some(h)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(holes.len(), 3, "the bare X6 Y5 line is a hole of the cycle");
    assert_eq!(holes[1].at, [Length(6_000), Length(5_000)]);
    assert!(holes[1].same_cycle(holes[0]));
    assert_eq!(holes[2].peck, Some(Length(2_000)));
    // written and parsed again: the same program
    let again = parse(&write(&parsed.program).text).unwrap();
    assert_eq!(again.program, parsed.program);
}

#[test]
fn s1_c11_the_words_to_drop_are_dropped_with_a_warning_naming_line_and_word() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nG40 G49\nG43 H1\nG64 P0.01\nG0 X1\nG80\nM2\n";
    let parsed = parse(text).unwrap();
    let got: Vec<(u32, &str)> = parsed
        .warnings
        .iter()
        .map(|w| (w.line, w.word.as_str()))
        .collect();
    assert_eq!(
        got,
        [(3, "G40"), (3, "G49"), (4, "G43"), (5, "G64"), (7, "G80")]
    );
    assert_eq!(parsed.program.body.len(), 2, "G0 X1 and M2 only");
}

#[test]
fn s1_c12_nothing_is_dropped_silently() {
    for (word, line) in [
        ("G38.2 Z-5 F10", "G38.2"),
        ("G10 L20 P0 Z0", "G10 L20"),
        ("G20", "G20"),
        ("G59", "G59"),
        ("M1", "M1"),
        ("M66 P1", "M66"),
        ("M150", "M150"),
        ("#5 = 3", "#5"),
    ] {
        let text = format!("(curvyo canonical 1 spindle)\nG21\n{word}\nM2\n");
        let r = parse(&text).unwrap_err();
        assert_eq!((r.line, r.word.as_str()), (3, line), "{word}");
        assert!(matches!(r.reason, Reason::NotTaken(_)), "{word}");
    }
}

#[test]
fn s1_c15_a_raster_line_is_one_instruction_and_its_blocks_share_its_line() {
    let text = "(curvyo canonical 1 laser)\nG21 G90 G17 G94\nM4 S0\nG0 X0 Y0\n(curvyo raster 3)\n\
                G1 X1 Y0 F1000 S100\nG1 X2 Y0 S300\nG1 X3 Y0.0004 S0\nG0 X0 Y1\nM2\n";
    let parsed = parse(text).unwrap();
    let Instruction::RasterLine { feed, runs } = &parsed.program.body[2] else {
        panic!("{:?}", parsed.program.body);
    };
    assert_eq!(*feed, Some(Feed(1_000_000)));
    assert_eq!(
        runs.iter().map(|r| r.power.0).collect::<Vec<_>>(),
        [100, 300, 0]
    );
    // the marker's line names the block; the next instruction is named by its own line
    assert_eq!(parsed.lines, [3, 4, 5, 9, 10]);
    let written = write(&parsed.program);
    assert_eq!(written.lines, [3, 4, 5, 9, 10]);
    assert_eq!(parse(&written.text).unwrap().program, parsed.program);
}

#[test]
fn s1_c17_the_same_blocks_without_the_marker_are_plain_moves_one_to_one() {
    let text = "(curvyo canonical 1 laser)\nG21 G90 G17 G94\nM4 S0\nG0 X0 Y0\n\
                G1 X1 Y0 F1000 S100\nG1 X2 Y0 S300\nG1 X1 Y5 S0\nM2\n";
    let body = parse(text).unwrap().program.body;
    let feeds: Vec<_> = body
        .iter()
        .filter(|i| matches!(i, Instruction::Feed { .. }))
        .collect();
    assert_eq!(
        feeds.len(),
        3,
        "each its own block, no merge and no check of the line"
    );
    assert!(
        body.iter()
            .all(|i| !matches!(i, Instruction::RasterLine { .. }))
    );
}

#[test]
fn s1_c17_a_raster_line_may_start_where_the_head_stands_and_runs_of_one_power_stay_runs() {
    let run = |x: i64, p: u16| RasterRun {
        to: [Length(x), Length(0)],
        power: PerMille(p),
    };
    let mut p = Program::new(JobMode::Laser);
    p.body = vec![
        Instruction::LaserArm { dynamic: false },
        Instruction::Traverse(Axes::xy(Length(0), Length(0))),
        Instruction::RasterLine {
            feed: Some(Feed(6_000_000)),
            runs: vec![run(1_000, 10), run(2_000, 10), run(3_000, 0)],
        },
    ];
    let text = write(&p).text;
    assert!(
        text.contains("(curvyo raster 3)\nG1 X1 Y0 F6000 S10\nG1 X2 Y0 S10\nG1 X3 Y0 S0\n"),
        "{text}"
    );
    assert_eq!(parse(&text).unwrap().program, p);
}

#[test]
fn a_written_spindle_program_with_a_cycle_a_change_and_an_arc_parses_back_equal() {
    let l = Length;
    let hole = |x: i64| DrillHole {
        at: [l(x), l(5_000)],
        bottom: l(-3_000),
        retract: l(500),
        peck: Some(l(1_000)),
        feed: Some(Feed(100_000)),
    };
    let mut p = Program::new(JobMode::Spindle);
    p.header = vec!["Curvyo CNC job: Page 1".to_owned()];
    p.work_offset = true;
    p.body = vec![
        Instruction::ToolChange {
            tool: ToolNo(1),
            safe_z: None,
        },
        Instruction::SpindleOn {
            reverse: false,
            speed: Speed(12_000),
        },
        Instruction::Traverse(Axes::z(l(5_000))),
        Instruction::Feed {
            to: Axes::xyz(l(1_000), l(2_000), l(-500)),
            feed: Some(Feed(500_000)),
            power: None,
        },
        Instruction::Arc {
            to: Axes::xyz(l(3_000), l(4_000), l(-500)),
            centre: [l(2_000), l(2_000)],
            clockwise: false,
            feed: Some(Feed(500_000)),
        },
        Instruction::Drill(hole(5_000)),
        Instruction::Drill(hole(6_000)),
        Instruction::Comment("between".to_owned()),
        Instruction::Drill(hole(7_000)),
        Instruction::Traverse(Axes::z(l(5_000))),
        Instruction::Coolant(Coolant::Off),
        Instruction::Pause,
        Instruction::SpindleOff,
        Instruction::End,
    ];
    let written = write(&p);
    assert!(
        written
            .text
            .contains("G98 G83 X5 Y5 Z-3 R0.5 Q1 F100\nX6 Y5\n(between)\nG98 G83 X7 Y5"),
        "{}",
        written.text
    );
    assert_eq!(parse(&written.text).unwrap().program, p);
}
