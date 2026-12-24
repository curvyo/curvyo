//! `specs/bkdk-canonical-machine-interface` S1-C4 (first half, debt "the change guide's rows"):
//! the guide's rows come from the strategy's typed steps and the lines that write them, never from
//! the comment text of the file. The holds of a written file are the `Hold` steps of the sequence,
//! in file order, each at an `M0` line, and no hold is found by reading a comment.
#![allow(clippy::unwrap_used)]

use curvyo_cnc_core::{
    HoldKind, Occasion, OutputFormat, Scenario, StepKind, WrittenHold, build_job, sequence,
};
use curvyo_document_core::Length;

use crate::slice7_goldens::tool_change;
use crate::tool_change_3q0n_s7::{setup, write_with};

fn hold_kinds(setup: &curvyo_cnc_core::ChangeSetup, occasion: Occasion) -> Vec<HoldKind> {
    sequence(setup, occasion, None)
        .steps
        .iter()
        .filter_map(|s| match s.kind {
            StepKind::Hold(kind) => Some(kind),
            _ => None,
        })
        .collect()
}

#[test]
fn s1_c4_the_holds_of_a_written_job_are_the_hold_steps_of_the_sequence_in_file_order() {
    let ops = tool_change();
    let job = build_job(&ops, Length::from_mm(150.0), Length::from_mm(5.0));
    let changes = job.changes();
    assert!(changes > 0);
    for scenario in [
        Scenario::Manual,
        Scenario::Plate,
        Scenario::Sensor,
        Scenario::PlateOnStock,
    ] {
        let setup = setup(scenario);
        let mut expected: Vec<HoldKind> = Vec::new();
        if scenario == Scenario::Sensor {
            expected.extend(hold_kinds(&setup, Occasion::Reference));
        }
        for _ in 0..changes {
            expected.extend(hold_kinds(&setup, Occasion::Change));
        }
        let written = write_with(&setup, OutputFormat::Grbl);
        let kinds: Vec<HoldKind> = written.holds.iter().map(|h| h.kind).collect();
        assert_eq!(kinds, expected, "{scenario:?}");
        let lines: Vec<&str> = written.text.lines().collect();
        for WrittenHold { line, .. } in &written.holds {
            assert_eq!(lines[*line as usize - 1], "M0", "{scenario:?}");
        }
        // Every `M0` of the file is a hold of the write: none is left for a reader of the text.
        assert_eq!(
            lines.iter().filter(|l| **l == "M0").count(),
            written.holds.len(),
            "{scenario:?}"
        );
    }
}
