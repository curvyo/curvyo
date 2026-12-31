//! The one entry point to every output format (ADR 0064 §12): `write(format, &job)` and the
//! format facts the UI needs, one `match` each over [`OutputFormat`].

use crate::job_frame::FrameShape;
use crate::job_moves::Job;
use machine_formats_core::laser::{CannotWrite, Dialect, Written, write as write_program};

use crate::job_write_addon::AirOut;
use crate::job_write_program::program_of;
use crate::machine_profile::OutputFormat;

/// The dialect key of the writer that spells `format`: `laser-grbl`, `laser-grblhal`,
/// `laser-smoothie`, `laser-fluidnc` or `laser-marlin`.
#[must_use]
pub const fn dialect(format: OutputFormat) -> Dialect {
    match format {
        OutputFormat::Grbl => Dialect::Grbl,
        OutputFormat::GrblHal => Dialect::GrblHal,
        OutputFormat::Smoothie => Dialect::Smoothie,
        OutputFormat::FluidNc => Dialect::FluidNc,
        OutputFormat::Marlin => Dialect::Marlin,
    }
}

/// The bytes of `job` in `format`.
///
/// # Errors
/// [`CannotWrite`] when the format's dialect lacks something the job needs (see `job_refusals`):
/// nothing is written in a changed form.
pub fn write(format: OutputFormat, job: &Job) -> Result<Vec<u8>, CannotWrite> {
    write_with_air(format, job, job.air.as_ref())
}

/// The bytes of `job` in `format` with the Air pump's flow written as `air` says, not as the
/// job's own [`Job::air`] (Send, `specs/qg91-machine-heads` adrs H15).
///
/// # Errors
/// As [`write()`].
pub fn write_with_air(
    format: OutputFormat,
    job: &Job,
    air: Option<&AirOut>,
) -> Result<Vec<u8>, CannotWrite> {
    write_with_marks(format, job, air).map(|written| written.bytes)
}

/// [`write_with_air`] with where the two reference crosses lie in the bytes (`specs/x0k2-continue-job`
/// adrs X14), for the job map Send sends beside the text.
///
/// # Errors
/// As [`write()`].
pub fn write_with_marks(
    format: OutputFormat,
    job: &Job,
    air: Option<&AirOut>,
) -> Result<Written, CannotWrite> {
    write_program(
        &program_of(job),
        dialect(format),
        air.map(AirOut::drive).as_ref(),
    )
}

/// The bytes of the frame of `job` in `format` (`specs/0118` 2b), laser off; `None` when no move
/// burns. Only the GRBL protocol frames (`FluidNC` speaks it); Smoothieware and Marlin have no
/// frame yet (`None`, S4-C8).
#[must_use]
pub fn write_frame(format: OutputFormat, job: &Job, shape: FrameShape) -> Option<Vec<u8>> {
    write_frame_at(
        format,
        job,
        shape,
        crate::machine_profile::FramePermille::default(),
    )
}

/// [`write_frame`] at the frame power `power` (`specs/0140` criterion 2, adrs P1): GRBL dialects
/// only; at 0 % the bytes of [`write_frame`].
#[must_use]
pub fn write_frame_at(
    format: OutputFormat,
    job: &Job,
    shape: FrameShape,
    power: crate::machine_profile::FramePermille,
) -> Option<Vec<u8>> {
    match format {
        OutputFormat::Grbl | OutputFormat::GrblHal | OutputFormat::FluidNc => {
            crate::job_write_frame::write_frame_grbl_at(job, shape, power)
        }
        OutputFormat::Smoothie | OutputFormat::Marlin => None,
    }
}

/// The format's name in the output group's machine line ("GRBL").
#[must_use]
pub const fn name(format: OutputFormat) -> &'static str {
    dialect(format).name()
}

/// Whether the format's dialect reaches a connector add-on by the marker hook: the `hooks` column of its table row.
#[must_use]
pub const fn takes_hook(format: OutputFormat) -> bool {
    dialect(format).takes_hook()
}

/// The job file's extension without the dot ("gcode").
#[must_use]
pub const fn extension(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Grbl
        | OutputFormat::GrblHal
        | OutputFormat::Smoothie
        | OutputFormat::FluidNc
        | OutputFormat::Marlin => "gcode",
    }
}

/// The save dialog's file type ("GRBL G-code").
#[must_use]
pub const fn file_type(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Grbl => "GRBL G-code",
        OutputFormat::GrblHal => "grblHAL G-code",
        OutputFormat::Smoothie => "Smoothieware G-code",
        OutputFormat::FluidNc => "FluidNC G-code",
        OutputFormat::Marlin => "Marlin G-code",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grbl_names_its_file() {
        assert_eq!(name(OutputFormat::Grbl), "GRBL");
        assert_eq!(extension(OutputFormat::Grbl), "gcode");
        assert_eq!(file_type(OutputFormat::Grbl), "GRBL G-code");
    }
}
