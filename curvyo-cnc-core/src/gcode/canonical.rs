//! The canonical program of a CNC job, in both directions (`specs/bkdk-canonical-machine-interface`
//! S1-C6, ADR bw87): the generator's typed program as instructions, the instructions translated
//! by the crate's writers.

use machine_formats_core::gcode::canonical::{self as c, Unsupported};
use machine_formats_core::gcode::{self as fm, ChangePlan, JobTool};

use super::{GcodeHeader, OutputFormat, Prepared, SetupWrite};
use crate::job_moves::CncJob;
use crate::units::Rpm;

/// A job as canonical text carries it: the program and, beside it, the tools it names (the
/// number, the tool's names and its speed; ADR 3vpj `SubmitJob.tools`).
#[derive(Debug, Clone, PartialEq)]
pub struct CanonicalJob {
    /// The instructions.
    pub program: c::Program,
    /// The job's tools by T number, first use first.
    pub tools: Vec<(usize, JobTool)>,
}

/// The canonical program of `job` with the spindle at `rpm` at the start.
#[must_use]
pub fn canonical_job(job: &CncJob, header: &GcodeHeader<'_>, rpm: Rpm) -> CanonicalJob {
    let prepared = Prepared::new(job, header);
    let program = c::from_spindle_job(&prepared.program, &prepared.title, prepared.safe, rpm);
    let mut tools: Vec<(usize, JobTool)> = Vec::new();
    for run in &prepared.program.runs {
        if !tools.iter().any(|(n, _)| *n == run.number) {
            tools.push((run.number, run.tool.clone()));
        }
    }
    CanonicalJob { program, tools }
}

/// The text of `job` in `format`, the header `header` and the change `plan`, translated from the
/// canonical program: the way a connector writes a job it was sent (S1-C6).
///
/// # Errors
/// [`Unsupported`] for an instruction the typed writers cannot write yet.
pub fn write_canonical(
    job: &CanonicalJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    plan: Option<&ChangePlan>,
) -> Result<SetupWrite, Unsupported> {
    let prepared = Prepared::of(fm::Program::default(), header);
    let spindle = c::to_spindle_job(&job.program, &job.tools, prepared.safe)?;
    let prepared = Prepared {
        program: spindle.program,
        ..prepared
    };
    Ok(prepared.write(format, spindle.rpm, plan))
}
