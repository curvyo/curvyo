//! `specs/t049-cnc-controllers` acceptance tests written by the tester from the spec (criteria 8,
//! 17, 18, 20, 27 and the edge cases of the brief): black box over `write`, which the goldens of
//! the other test files already pin byte for byte.
#![allow(clippy::unwrap_used)]

use crate::slice7_goldens::{drill_peck, scenarios, tool_change, write};
use curvyo_cnc_core::OutputFormat;

/// The dialects whose comments are `;` to the end of the line (criterion 18).
fn semicolon_comments(format: OutputFormat) -> bool {
    matches!(format, OutputFormat::Smoothie | OutputFormat::Duet)
}

/// Criterion 18 with the edge of the brief: a `;` or `(` in a tool name is cleaned, so no comment
/// line of any dialect carries a second comment character or unbalanced parentheses.
#[test]
fn t049_c18_a_semicolon_or_parenthesis_in_a_tool_name_is_cleaned_in_every_dialect() {
    for format in OutputFormat::ALL {
        let mut ops = tool_change();
        ops[0].tool.named = Some("Drill; (3) mm ; x".to_owned());
        let (_, text) = write(&ops, format);
        assert!(
            text.contains("Drill"),
            "{format:?}: the header names the tool"
        );
        for line in text.lines() {
            assert!(
                line.len() <= 79,
                "{format:?}: {} characters: {line}",
                line.len()
            );
            if semicolon_comments(format) {
                assert!(
                    line.matches(';').count() <= 1,
                    "{format:?}: a second ';' in: {line}"
                );
                assert!(!line.contains('('), "{format:?}: '(' in: {line}");
            } else if line.contains('(') {
                assert!(
                    line.starts_with('(') && line.ends_with(')'),
                    "{format:?}: comment not closed: {line}"
                );
                assert_eq!(line.matches('(').count(), 1, "{format:?}: {line}");
                assert_eq!(line.matches(')').count(), 1, "{format:?}: {line}");
            }
        }
    }
}

/// Criterion 13 of `0161` with the edge of the brief: a 150 character tool name keeps every line
/// of every dialect within 79 characters.
#[test]
fn t049_c18_a_long_tool_name_keeps_every_line_within_79_characters() {
    for format in OutputFormat::ALL {
        let mut ops = tool_change();
        ops[0].tool.named = Some(format!("{};({})", "Long tool ".repeat(15), "x"));
        let (_, text) = write(&ops, format);
        for line in text.lines() {
            assert!(
                line.len() <= 79,
                "{format:?}: {} characters: {line}",
                line.len()
            );
        }
    }
}

/// Criterion 17 (Duet / RRF, Masso, UCCNC, Generic): the tool change dwell is in the unit the
/// dialect reads, and no Drill writes a dwell in any dialect.
#[test]
fn t049_c17_the_tool_change_dwell_is_in_the_dialects_unit_and_a_drill_never_dwells() {
    for format in OutputFormat::ALL {
        let (_, drills) = write(&drill_peck(), format);
        assert!(
            drills
                .lines()
                .all(|l| !l.split_whitespace().any(|w| w == "G4")),
            "{format:?}: a drill dwells"
        );
    }
    for (format, want) in [
        (OutputFormat::Duet, "G4 P3000"),
        (OutputFormat::Uccnc, "G4 P3000"),
        (OutputFormat::Masso, "G4 P3000"),
        (OutputFormat::Generic, "G4 P3.0"),
    ] {
        let (_, text) = write(&tool_change(), format);
        let dwells: Vec<&str> = text
            .lines()
            .filter(|l| l.split_whitespace().any(|w| w == "G4"))
            .collect();
        assert_eq!(dwells.len(), 1, "{format:?}: {dwells:?}");
        assert_eq!(dwells[0], want, "{format:?}");
    }
}

/// Criterion 27 edge: a job with zero arcs (three plain Drill holes) on Generic writes no arc word
/// and still writes its plunges as `G1` moves.
#[test]
fn t049_c27_a_generic_job_with_zero_arcs_writes_only_g1_cuts() {
    let (job, text) = write(&drill_peck(), OutputFormat::Generic);
    assert!(
        job.moves.iter().all(|m| m.arc.is_none()),
        "the job has an arc"
    );
    assert!(
        text.lines()
            .all(|l| !l.split_whitespace().any(|w| w == "G2" || w == "G3")),
        "{text}"
    );
    assert!(
        text.lines().filter(|l| l.starts_with("G1 ")).count() >= 4,
        "{text}"
    );
}

/// Criterion 8: two exports of the same job are byte-identical in every dialect, the twins included.
#[test]
fn t049_c8_two_exports_are_byte_identical_in_every_dialect() {
    for format in OutputFormat::ALL {
        for (name, ops) in scenarios() {
            let first = write(&ops, format).1;
            let second = write(&ops, format).1;
            assert!(first == second, "{format:?} {name}");
        }
    }
}
