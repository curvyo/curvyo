//! `specs/bkdk-canonical-machine-interface` S1b-C20: a job of one tool writes no move to the
//! change height, so a profile whose change height or spin-up is not the default still sends as
//! canonical text and the connector's translation is the dialect text byte for byte.
#![allow(clippy::unwrap_used)]

use curvyo_cnc_core::{
    Clearing, GcodeHeader, OutputFormat, SpinUpS, ToolChange, build_job, canonical_job_mapped,
    write_canonical, write_gcode,
};
use curvyo_document_core::Length;
use machine_formats_core::gcode::canonical;

use crate::slice13_clearing::golden_op;

#[test]
fn s1b_c20_a_one_tool_job_with_another_change_height_and_spin_up_round_trips() {
    let ops = [golden_op(Clearing::Adaptive)];
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let mut change = ToolChange::default_for(safe, Length::from_mm(60.0));
    change.change_height = Length::from_mm(47.0);
    change.spin_up = SpinUpS::new(9.0).unwrap();
    change.probe = true;
    let header = GcodeHeader {
        page: "One tool",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let rpm = ops[0].tool.rpm;
    let dialect = write_gcode(&job, &header, OutputFormat::Grbl, rpm);
    assert!(!dialect.contains("Z47"), "no move to the change height");
    assert!(!dialect.contains("G4 P9"), "no spin-up dwell");
    let built = canonical_job_mapped(&job, &header, rpm, &curvyo_cnc_core::JobData::default()).0;
    let written = canonical::write(&built.program);
    let back = curvyo_cnc_core::CanonicalJob {
        program: canonical::parse(&written.text).unwrap().program,
        tools: built.tools.clone(),
    };
    let out = write_canonical(&back, &header, OutputFormat::Grbl, None).unwrap();
    assert_eq!(out.text, dialect);
}
