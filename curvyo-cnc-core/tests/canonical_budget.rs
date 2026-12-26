//! `specs/bkdk-canonical-machine-interface` S1-C19: what the canonical text costs on the largest
//! CNC golden (`cnc_grbl_adaptive`): its size against the dialect text and the thread CPU time of
//! building, writing, parsing and translating it. The numbers are reported (`--no-capture`) for
//! the pull request; no value is a limit here, a large one is a `docs/technical-debt.md` entry.
//! The round trip itself is asserted: the translation is the dialect text byte for byte.
#![allow(clippy::unwrap_used)]

#[path = "cpu_time/mod.rs"]
mod cpu_time;

use cpu_time::cpu_time_of;
use curvyo_cnc_core::{
    GcodeHeader, OutputFormat, ToolChange, build_job, canonical_job_mapped, write_canonical,
    write_gcode,
};
use curvyo_document_core::Length;
use machine_formats_core::gcode::canonical;

use crate::slice13_clearing::golden_op;
use curvyo_cnc_core::Clearing;

#[test]
fn s1_c19_the_canonical_text_of_the_largest_golden_costs_what_the_report_says() {
    let ops = [golden_op(Clearing::Adaptive)];
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Budget",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let rpm = ops[0].tool.rpm;
    let format = OutputFormat::Grbl;

    let (dialect, t_dialect) = cpu_time_of(|| write_gcode(&job, &header, format, rpm));
    let (built, t_build) = cpu_time_of(|| {
        canonical_job_mapped(&job, &header, rpm, &curvyo_cnc_core::JobData::default()).0
    });
    let (written, t_write) = cpu_time_of(|| canonical::write(&built.program));
    let (parsed, t_parse) = cpu_time_of(|| canonical::parse(&written.text).unwrap());
    let back = curvyo_cnc_core::CanonicalJob {
        program: parsed.program,
        tools: built.tools.clone(),
    };
    let (out, t_translate) = cpu_time_of(|| write_canonical(&back, &header, format, None).unwrap());

    assert_eq!(out.text, dialect, "the translation is the dialect text");
    #[allow(clippy::cast_precision_loss)]
    let ratio = written.text.len() as f64 / dialect.len() as f64;
    eprintln!(
        "S1-C19 cnc_grbl_adaptive: canonical {} bytes, dialect {} bytes, ratio {ratio:.2}; \
         cpu dialect-write {t_dialect:?}, build {t_build:?}, write {t_write:?}, \
         parse {t_parse:?}, translate {t_translate:?}",
        written.text.len(),
        dialect.len(),
    );
}
