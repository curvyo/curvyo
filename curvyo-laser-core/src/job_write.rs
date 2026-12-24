//! The one entry point to every output format (ADR 0064 §12): `write(format, &job)` and the
//! format facts the UI needs, one `match` each over [`OutputFormat`].

use crate::job_frame::FrameShape;
use crate::job_moves::Job;
use machine_formats_core::laser::{Dialect, Written, write as write_program};

use crate::job_write_addon::AirOut;
use crate::job_write_frame::write_frame_grbl;
use crate::job_write_program::program_of;
use crate::machine_profile::OutputFormat;

/// The dialect key of the writer that spells `format`: `laser-grbl` or `laser-grblhal`.
#[must_use]
pub const fn dialect(format: OutputFormat) -> Dialect {
    match format {
        OutputFormat::Grbl => Dialect::Grbl,
        OutputFormat::GrblHal => Dialect::GrblHal,
    }
}

/// The bytes of `job` in `format`.
#[must_use]
pub fn write(format: OutputFormat, job: &Job) -> Vec<u8> {
    write_with_air(format, job, job.air.as_ref())
}

/// The bytes of `job` in `format` with the Air pump's flow written as `air` says, not as the
/// job's own [`Job::air`] (Send, `specs/qg91-machine-heads` adrs H15).
#[must_use]
pub fn write_with_air(format: OutputFormat, job: &Job, air: Option<&AirOut>) -> Vec<u8> {
    write_with_marks(format, job, air).bytes
}

/// [`write_with_air`] with where the two reference crosses lie in the bytes (`specs/x0k2-continue-job`
/// adrs X14), for the job map Send sends beside the text.
#[must_use]
pub fn write_with_marks(format: OutputFormat, job: &Job, air: Option<&AirOut>) -> Written {
    write_program(
        &program_of(job),
        dialect(format),
        air.map(AirOut::drive).as_ref(),
    )
}

/// The bytes of the frame of `job` in `format` (`specs/0118` 2b), laser off; `None` when no move
/// burns.
#[must_use]
pub fn write_frame(format: OutputFormat, job: &Job, shape: FrameShape) -> Option<Vec<u8>> {
    match format {
        OutputFormat::Grbl | OutputFormat::GrblHal => write_frame_grbl(job, shape),
    }
}

/// The format's name in the output group's machine line ("GRBL").
#[must_use]
pub const fn name(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Grbl => "GRBL",
        OutputFormat::GrblHal => "grblHAL",
    }
}

/// The job file's extension without the dot ("gcode").
#[must_use]
pub const fn extension(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Grbl | OutputFormat::GrblHal => "gcode",
    }
}

/// The save dialog's file type ("GRBL G-code").
#[must_use]
pub const fn file_type(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Grbl => "GRBL G-code",
        OutputFormat::GrblHal => "grblHAL G-code",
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
