//! The one entry point to every output format (ADR 0064 §12): `write(format, &job)` and the
//! format facts the UI needs, one `match` each over [`OutputFormat`].

use crate::job_frame::FrameShape;
use crate::job_moves::Job;
use crate::job_write_addon::AirOut;
use crate::job_write_frame::write_frame_grbl;
use crate::job_write_grbl::{Written, write_grbl, write_grbl_air, write_grbl_marked};
use crate::machine_profile::OutputFormat;

/// The bytes of `job` in `format`.
#[must_use]
pub fn write(format: OutputFormat, job: &Job) -> Vec<u8> {
    match format {
        OutputFormat::Grbl | OutputFormat::GrblHal => write_grbl(job),
    }
}

/// The bytes of `job` in `format` with the Air pump's flow written as `air` says, not as the
/// job's own [`Job::air`] (Send, `specs/qg91-machine-heads` adrs H15).
#[must_use]
pub fn write_with_air(format: OutputFormat, job: &Job, air: Option<&AirOut>) -> Vec<u8> {
    match format {
        OutputFormat::Grbl | OutputFormat::GrblHal => write_grbl_air(job, air),
    }
}

/// [`write_with_air`] with where the two reference crosses lie in the bytes (`specs/x0k2-continue-job`
/// adrs X14), for the job map Send sends beside the text.
#[must_use]
pub fn write_with_marks(format: OutputFormat, job: &Job, air: Option<&AirOut>) -> Written {
    match format {
        OutputFormat::Grbl | OutputFormat::GrblHal => write_grbl_marked(job, air),
    }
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
