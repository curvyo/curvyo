//! Tester's acceptance test for `specs/bkdk-canonical-machine-interface` S1-C6 (CNC half), step 3:
//! the typed program of a CNC job, written as canonical text and parsed, parses back equal with no
//! tolerance, and translated to each of the twelve dialects gives the same bytes as the direct
//! writer. DECIDED 2026-12-25 (lead; S1-C6 amended): exact in every dialect but one place, the `G1`
//! chord lines of the `generic` dialect, where a coordinate may differ by at most 1 micrometre.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_cnc_core::{
    CanonicalJob, Clearing, GcodeHeader, OutputFormat, ToolChange, build_job, canonical_job_mapped,
    write_canonical, write_gcode,
};
use curvyo_document_core::Length;
use curvyo_library_core::ProgramLines;
use machine_formats_core::gcode::canonical;

use crate::slice13_clearing::golden_op;

fn first_difference(a: &str, b: &str) -> String {
    let at = a
        .lines()
        .zip(b.lines())
        .position(|(x, y)| x != y)
        .unwrap_or_else(|| a.lines().count().min(b.lines().count()));
    format!(
        "line {}: got {:?}, want {:?}",
        at + 1,
        a.lines().nth(at),
        b.lines().nth(at)
    )
}

/// Whether the numbers of two lines differ by at most one micrometre each and nothing else differs.
fn within_a_micrometre(a: &str, b: &str) -> bool {
    let numbers = |line: &str| -> Vec<i64> {
        line.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .filter_map(|t| t.parse::<f64>().ok())
            .map(|v| {
                // invariant: coordinates are far below i64 range.
                #[allow(clippy::cast_possible_truncation)]
                let micrometres = (v * 1000.0).round() as i64;
                micrometres
            })
            .collect()
    };
    let words = |line: &str| -> String {
        line.chars()
            .filter(|c| !(c.is_ascii_digit() || *c == '.' || *c == '-'))
            .collect()
    };
    let (na, nb) = (numbers(a), numbers(b));
    a.starts_with("G1 ")
        && words(a) == words(b)
        && na.len() == nb.len()
        && na.iter().zip(&nb).all(|(p, q)| (p - q).abs() <= 1)
}

/// The amended S1-C6: byte equal, or, in `generic` only, equal but for 1 micrometre on `G1` lines.
fn same_text(format: OutputFormat, a: &str, b: &str) -> bool {
    a == b
        || (format == OutputFormat::Generic
            && a.lines().count() == b.lines().count()
            && a.lines()
                .zip(b.lines())
                .all(|(x, y)| x == y || within_a_micrometre(x, y)))
}

#[test]
fn s1_c6_cnc_job_round_trips_strictly_in_all_twelve_dialects() {
    let mut failures: Vec<String> = Vec::new();
    for clearing in [Clearing::Rings, Clearing::Adaptive] {
        let ops = [golden_op(clearing)];
        let safe = Length::from_mm(5.0);
        let job = build_job(&ops, Length::from_mm(150.0), safe);
        let change = ToolChange::default_for(safe, Length::from_mm(60.0));
        let header = GcodeHeader {
            page: "Tester",
            tool: &ops[0].tool,
            safe,
            change: &change,
            program: &ProgramLines::default(),
        };
        let rpm = ops[0].tool.rpm;
        assert_eq!(OutputFormat::ALL.len(), 12, "twelve dialects");

        for format in OutputFormat::ALL {
            let direct = write_gcode(&job, &header, format, rpm);
            let built =
                canonical_job_mapped(&job, &header, rpm, &curvyo_cnc_core::JobData::default()).0;
            let written = canonical::write(&built.program);
            let parsed = canonical::parse(&written.text).unwrap_or_else(|r| {
                panic!(
                    "{clearing:?} {format:?}: refused at line {}: {}",
                    r.line,
                    r.text(canonical::Reader::Connector)
                )
            });
            assert_eq!(
                parsed.program, built.program,
                "{clearing:?} {format:?}: the canonical text parses back unequal"
            );
            let back = CanonicalJob {
                program: parsed.program,
                tools: built.tools.clone(),
            };
            let out = write_canonical(&back, &header, format, None)
                .unwrap_or_else(|u| panic!("{clearing:?} {format:?}: not translated: {u:?}"));
            if !same_text(format, &out.text, &direct) {
                failures.push(format!(
                    "{clearing:?} {format:?}: {}",
                    first_difference(&out.text, &direct)
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "strict mismatches:\n{}",
        failures.join("\n")
    );
}
