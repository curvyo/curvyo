//! `specs/t049-cnc-controllers` (criteria 2, 3, 7, 11, 17 to 22, 26, 27, `adrs.md` CC1, CC3,
//! CC5): the words of the seven new controllers, read from the documentation recorded in
//! `plan.md`. The goldens themselves are written by `slice7_goldens` (`CURVYO_BLESS=1`).
#![allow(clippy::unwrap_used, clippy::float_cmp)]

#[allow(dead_code)]
#[path = "support/one_tool.rs"]
mod one_tool;

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::{GcodeHeader, OutputFormat, Side, SpinUpS, ToolChange, build_job};
use curvyo_document_core::Length;
use round_trip::write_gcode;

use crate::slice7_goldens::dialects;
use crate::slice7_goldens::{
    circle, drill_peck, profile, scenarios, tool_change, two_parts, write,
};
use one_tool::gcode_read::{Seg, read};

/// Whether the dialect writes a Drill as a canned cycle (test data from the table of the spec).
pub(crate) const fn canned(format: OutputFormat) -> bool {
    match format {
        OutputFormat::GrblHal
        | OutputFormat::Mach3
        | OutputFormat::Mach4
        | OutputFormat::LinuxCnc
        | OutputFormat::Uccnc
        | OutputFormat::Masso => true,
        OutputFormat::Grbl
        | OutputFormat::GrblM3
        | OutputFormat::GrblStm
        | OutputFormat::Smoothie
        | OutputFormat::Duet
        | OutputFormat::Generic => false,
    }
}

/// Every code each dialect writes, from its documentation (`plan.md`; criterion 7).
const GRBL_WORDS: &[&str] = &[
    "G0", "G1", "G2", "G3", "G4", "G10", "G17", "G21", "G38.2", "G90", "G91", "G94", "M0", "M3",
    "M5", "M30", "X", "Y", "Z", "I", "J", "F", "S", "P", "L",
];
const MACH_WORDS: &[&str] = &[
    "G0", "G1", "G2", "G3", "G4", "G17", "G21", "G40", "G43", "G49", "G64", "G80", "G81", "G83",
    "G90", "G91.1", "G94", "G98", "M3", "M5", "M6", "M30", "T", "H", "X", "Y", "Z", "I", "J", "F",
    "S", "P", "R", "Q",
];

pub(crate) fn documented(format: OutputFormat) -> &'static [&'static str] {
    match format {
        OutputFormat::Grbl | OutputFormat::GrblM3 | OutputFormat::GrblStm => GRBL_WORDS,
        OutputFormat::GrblHal => &[
            "G0", "G1", "G2", "G3", "G4", "G17", "G21", "G40", "G49", "G80", "G81", "G83", "G90",
            "G94", "G98", "M3", "M5", "M6", "M30", "T", "X", "Y", "Z", "I", "J", "F", "S", "P",
            "R", "Q",
        ],
        OutputFormat::Mach3 | OutputFormat::Mach4 => MACH_WORDS,
        OutputFormat::LinuxCnc => &[
            "G0", "G1", "G2", "G3", "G4", "G17", "G21", "G40", "G43", "G49", "G64", "G80", "G81",
            "G83", "G90", "G94", "G98", "M3", "M5", "M6", "M30", "T", "X", "Y", "Z", "I", "J", "F",
            "S", "P", "R", "Q",
        ],
        OutputFormat::Uccnc => &[
            "G0", "G1", "G2", "G3", "G4", "G17", "G21", "G40", "G43", "G49", "G80", "G81", "G83",
            "G90", "G94", "G98", "M3", "M5", "M6", "M30", "T", "H", "X", "Y", "Z", "I", "J", "F",
            "S", "P", "R", "Q",
        ],
        OutputFormat::Masso => &[
            "G0", "G1", "G2", "G3", "G4", "G17", "G21", "G40", "G80", "G81", "G83", "G90", "G94",
            "G98", "M3", "M5", "M6", "M30", "T", "X", "Y", "Z", "I", "J", "F", "S", "P", "R", "Q",
        ],
        OutputFormat::Smoothie => &[
            "G0", "G1", "G2", "G3", "G4", "G10", "G17", "G21", "G38.2", "G90", "G91", "G94",
            "M600", "M3", "M5", "X", "Y", "Z", "I", "J", "F", "S", "P", "L",
        ],
        OutputFormat::Duet => &[
            "G0", "G1", "G2", "G3", "G4", "G17", "G21", "G90", "G94", "M453", "M226", "M3", "M5",
            "X", "Y", "Z", "I", "J", "F", "S", "P",
        ],
        OutputFormat::Generic => &[
            "G0", "G1", "G4", "G17", "G21", "G90", "G94", "M0", "M3", "M5", "M30", "X", "Y", "Z",
            "F", "S", "P",
        ],
    }
}

/// The text of `ops` in `format` with the profile's probe switched on and a spin-up of `spin_up` s.
fn text_with(ops: &[curvyo_cnc_core::JobOperation], format: OutputFormat, spin_up: f64) -> String {
    let safe = Length::from_mm(5.0);
    let job = build_job(ops, Length::from_mm(150.0), safe);
    let mut change = ToolChange::default_for(safe, Length::from_mm(60.0));
    change.probe = true;
    change.spin_up = SpinUpS::new(spin_up).unwrap();
    let header = GcodeHeader {
        page: "T049",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    write_gcode(&job, &header, format, job.runs[0].tool.rpm)
}

#[test]
fn c7_c27_every_word_written_is_in_the_dialects_documented_list() {
    for format in OutputFormat::ALL {
        for (_, ops) in scenarios() {
            for word in read(&text_with(&ops, format, 3.0)).words {
                assert!(
                    documented(format).contains(&word.as_str()),
                    "{format:?} writes {word}"
                );
            }
        }
    }
}

#[test]
fn c2_c3_the_grbl_twins_write_grbls_bytes_for_every_scenario() {
    for (name, ops) in scenarios() {
        let (_, grbl) = write(&ops, OutputFormat::Grbl);
        for twin in [OutputFormat::GrblM3, OutputFormat::GrblStm] {
            assert!(write(&ops, twin).1 == grbl, "{twin:?} {name}");
        }
    }
}

#[test]
fn c11_uccnc_and_masso_write_t_m6_canned_drills_and_a_millisecond_dwell() {
    for (format, offset) in [
        (OutputFormat::Uccnc, Some("G43 H2")),
        (OutputFormat::Masso, None),
    ] {
        let (_, text) = write(&tool_change(), format);
        let lines: Vec<&str> = text.lines().collect();
        let at = lines.iter().position(|l| *l == "T2 M6").unwrap();
        let mut next = at + 1;
        if let Some(offset) = offset {
            assert_eq!(lines[next], offset, "{format:?}");
            next += 1;
        }
        assert_eq!(
            &lines[next..=next + 1],
            ["M3 S12000", "G4 P3000"],
            "{format:?}"
        );
        assert!(text.contains("G98 G83"), "{format:?}");
        assert!(text.ends_with("M5\nG0 Z5\nM30\n"), "{format:?}");
        assert_eq!(
            text.contains("G49"),
            format == OutputFormat::Uccnc,
            "{format:?}"
        );
        assert!(
            !text.contains("G91.1") && !text.contains("G64"),
            "{format:?}"
        );
    }
    let (_, uccnc) = write(&two_parts(), OutputFormat::Uccnc);
    assert!(
        uccnc.contains("(Dwell P in milliseconds: UCCNC's default"),
        "{uccnc}"
    );
}

/// Criterion 17: the dwell of a tool change per dialect, as the controller reads it.
#[test]
fn c17_the_tool_change_dwell_is_in_the_unit_of_the_controller() {
    let want = [
        (OutputFormat::Smoothie, 3.0, "G4 S3"),
        (OutputFormat::Smoothie, 2.5, "G4 S3"),
        (OutputFormat::Duet, 3.0, "G4 P3000"),
        (OutputFormat::Duet, 2.5, "G4 P2500"),
        (OutputFormat::Masso, 3.0, "G4 P3000"),
        (OutputFormat::Uccnc, 3.0, "G4 P3000"),
        (OutputFormat::Generic, 3.0, "G4 P3.0"),
        (OutputFormat::Generic, 2.5, "G4 P2.5"),
    ];
    for (format, spin_up, dwell) in want {
        let text = text_with(&tool_change(), format, spin_up);
        let r = read(&text);
        assert_eq!(r.dwells.len(), 1, "{format:?}");
        assert!(
            text.lines().any(|l| l == dwell),
            "{format:?} {spin_up}: {text}"
        );
    }
}

#[test]
fn c18_smoothie_and_duet_comment_with_a_semicolon_and_never_a_parenthesis() {
    for format in [OutputFormat::Smoothie, OutputFormat::Duet] {
        for (_, ops) in scenarios() {
            let text = text_with(&ops, format, 3.0);
            assert!(text.starts_with(";Curvyo CNC job: T049\n"), "{format:?}");
            assert!(!text.contains(['(', ')']), "{format:?}");
            assert!(text.lines().all(|l| l.len() <= 79), "{format:?}");
        }
    }
}

#[test]
fn c19_the_pause_word_and_the_probe_follow_the_controllers_words() {
    let probe = |format| text_with(&tool_change(), format, 3.0);
    let smoothie = probe(OutputFormat::Smoothie);
    assert_eq!(
        smoothie.matches("\nM600\n").count(),
        2,
        "pause and clip pause"
    );
    assert!(
        smoothie.contains("G91 G38.2 Z-25 F50\nG90\nG10 L20 P0 Z10\n"),
        "{smoothie}"
    );
    assert!(!smoothie.contains("M0\n") && !smoothie.contains("M6\n"));
    for (format, stop) in [(OutputFormat::Duet, "M226"), (OutputFormat::Generic, "M0")] {
        let text = probe(format);
        assert_eq!(
            text.matches(&format!("\n{stop}\n")).count(),
            1,
            "{format:?}: one pause"
        );
        assert!(!text.contains("G38") && !text.contains("G10"), "{format:?}");
        assert!(
            !text.to_lowercase().contains("probe"),
            "{format:?}: no clip pauses"
        );
        assert!(!text.contains("M6"), "{format:?}");
    }
}

#[test]
fn c20_c21_the_end_the_drill_and_the_cnc_mode_line() {
    for format in [OutputFormat::Smoothie, OutputFormat::Duet] {
        let (_, text) = write(&drill_peck(), format);
        assert!(
            text.ends_with("M5\nG0 Z5\n"),
            "{format:?}: no M30 (it deletes a file)"
        );
        assert!(!text.contains("M30") && !text.contains("G8"), "{format:?}");
        // Plain drills: the pecks are G1 plunges.
        assert!(text.contains("\nG1 Z-"), "{format:?}");
    }
    let (_, duet) = write(&two_parts(), OutputFormat::Duet);
    let lines: Vec<&str> = duet.lines().collect();
    let at = lines.iter().position(|l| *l == "M453").unwrap();
    assert_eq!(lines[at + 1], "G21 G90 G17 G94");
    assert!(
        lines[..at].iter().all(|l| l.starts_with(';')) && lines[at - 1].contains("CNC mode"),
        "{duet}"
    );
}

#[test]
fn c13_smoothie_never_starts_a_line_with_an_axis_letter() {
    for (_, ops) in scenarios() {
        let (_, text) = write(&ops, OutputFormat::Smoothie);
        assert!(
            text.lines()
                .all(|l| !l.starts_with(['X', 'Y', 'Z', 'I', 'J'])),
            "Smoothie needs the G word on every motion line"
        );
    }
}

#[test]
fn c22_the_reader_reads_the_dwell_of_every_new_golden_as_written() {
    let want = [
        (OutputFormat::Smoothie, "S3"),
        (OutputFormat::Duet, "P3000"),
        (OutputFormat::Masso, "P3000"),
        (OutputFormat::Uccnc, "P3000"),
        (OutputFormat::Generic, "P3.0"),
    ];
    for (format, dwell) in want {
        let name = format!("cnc_{}_tool_change.{}", format.key(), format.extension());
        let r = read(&crate::slice7_goldens::fixture(&name));
        assert_eq!(r.dwells, [dwell], "{name}");
    }
    assert_eq!(
        dialects().count(),
        11,
        "every dialect but GRBL has its goldens"
    );
}

/// Criterion 26 and 27: Generic cuts an arc into `G1` chords within the flattening tolerance and
/// writes no arc, no tool length offset, no canned cycle, no `M6` and no `M4`.
#[test]
fn c26_c27_generic_writes_an_arc_as_chords_on_its_circle() {
    let ops = [profile(
        Side::Inside,
        3.0,
        vec![vec![circle(50.0, 50.0, 10.0)]],
    )];
    let (job, text) = write(&ops, OutputFormat::Generic);
    assert!(
        job.moves.iter().any(|m| m.arc.is_some()),
        "the job keeps its arcs"
    );
    for word in ["G2", "G3", "G43", "G81", "G82", "G83", "M6", "M4"] {
        assert!(
            !text
                .lines()
                .any(|l| l.split_whitespace().any(|w| w == word)),
            "{word}"
        );
    }
    let r = read(&text);
    // The circle is the tool path at 50, 100 (Y is flipped on the 150 mm page); every vertex of a
    // cutting pass lies on one circle and no chord sags more than the tolerance.
    let pts: Vec<[f64; 3]> = r
        .segs
        .iter()
        .filter(|(s, _)| matches!(s, Seg::Line { rapid: false, .. }))
        .map(|(s, _)| s.to())
        .filter(|p| libm::hypot(p[0] - 50.0, p[1] - 100.0) > 1.0)
        .collect();
    assert!(pts.len() > 60, "{} chord ends", pts.len());
    // The 10 mm circle inside, less the tool's 1.5875 mm radius.
    let radius = 10.0 - 3.175 / 2.0;
    for p in &pts {
        assert!(
            (libm::hypot(p[0] - 50.0, p[1] - 100.0) - radius).abs() < 0.004,
            "{p:?}"
        );
    }
    for pair in pts.windows(2) {
        let mid = [
            f64::midpoint(pair[0][0], pair[1][0]),
            f64::midpoint(pair[0][1], pair[1][1]),
        ];
        let sag = radius - libm::hypot(mid[0] - 50.0, mid[1] - 100.0);
        assert!(sag <= 0.004 + 0.002, "sag {sag}");
    }
}
