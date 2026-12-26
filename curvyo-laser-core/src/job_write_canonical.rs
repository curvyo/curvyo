//! A laser job as a canonical program, then as a dialect's bytes (`specs/bkdk-canonical-machine-interface`
//! S1-C6): the typed program of [`crate::job_write_program`] as instructions, translated by the
//! GRBL writer.

use machine_formats_core::gcode::canonical::{Program, Unsupported};
use machine_formats_core::laser::{
    LaserContext, Written, from_laser_program, to_laser_program, write as write_program,
};

use crate::job_moves::Job;
use crate::job_write::dialect;
use crate::job_write_addon::AirOut;
use crate::job_write_program::program_of;
use crate::machine_profile::OutputFormat;

/// The canonical program of `job`; the flow of its blocks is an air add-on marker when the machine
/// has an air pump (`air`).
#[must_use]
pub fn canonical_program(job: &Job, air: Option<&AirOut>) -> Program {
    from_laser_program(&program_of(job), air.is_some())
}

/// The canonical text of `job` for a connector that translates it with its own config
/// (`specs/bkdk` S1b-C20); `None` for a job the config cannot say as the profile does, one that
/// homes first.
#[must_use]
pub fn canonical_text(job: &Job, air: Option<&AirOut>) -> Option<String> {
    if canonical_context(job, air).homes {
        return None;
    }
    Some(machine_formats_core::gcode::canonical::write(&canonical_program(job, air)).text)
}

/// What the program does not say: the machine's `S` range, the maker's lines, whether it homes.
#[must_use]
pub fn canonical_context(job: &Job, air: Option<&AirOut>) -> LaserContext {
    let program = program_of(job);
    LaserContext {
        max_power: program.max_power,
        homes: program.homes,
        header_lines: program.header_lines,
        footer_lines: program.footer_lines,
        air_pump: air.is_some(),
    }
}

/// The bytes of `program` in `format`, translated the way a connector writes a job it was sent.
///
/// # Errors
/// [`Unsupported`] for an instruction the writer cannot write yet or an output the machine does
/// not map.
pub fn write_canonical(
    program: &Program,
    context: &LaserContext,
    format: OutputFormat,
    air: Option<&AirOut>,
) -> Result<Written, Unsupported> {
    let typed = to_laser_program(program, context)?;
    Ok(write_program(
        &typed,
        dialect(format),
        air.map(AirOut::drive).as_ref(),
    ))
}
