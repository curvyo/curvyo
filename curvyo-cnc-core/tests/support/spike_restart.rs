//! SPIKE (bkdk stage 2, K4): a CNC job's restart at canonical candidates against today's.

use curvyo_cnc_core::{
    CncJob, GcodeHeader, OutputFormat, StrategySource, canonical_config, to_program, write_gcode,
};
use curvyo_connector_core::spike_restart::{Counts, View, compare};
use machine_formats_core::program::Instruction;
use machine_formats_core::{cnc, restart};

/// The comparison for `job` written for GRBL with the dialect's own change.
pub fn counts(job: &CncJob, header: &GcodeHeader<'_>, rpm: curvyo_cnc_core::Rpm) -> Counts {
    let c = to_program(job, header, rpm);
    let config = canonical_config(OutputFormat::Grbl, header, StrategySource::Dialect);
    let written = cnc::write(&c.program, &c.tools, &config).unwrap();
    assert_eq!(
        written.text,
        write_gcode(job, header, OutputFormat::Grbl, rpm)
    );
    let candidates = restart::candidates(&c.program);
    let states = restart::states(&c.program, &c.tools, &config);
    compare(
        &written.text,
        &written.blocks,
        &candidates,
        |b| {
            let s = &states[b];
            Some(View {
                position: s.position,
                feed: s.feed,
                power: s.power,
                spindle: s.spindle,
                coolant: s.coolant,
            })
        },
        |b| match &c.program.body[b] {
            Instruction::Drill(_) => "drill",
            Instruction::RasterLine { .. } => "raster line",
            Instruction::ToolChange { .. } => "tool change",
            Instruction::Traverse(_) | Instruction::Feed { .. } | Instruction::Arc { .. } => {
                "motion"
            }
            _ => "other",
        },
    )
}
