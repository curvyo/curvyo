//! The canonical program of a CNC job, in both directions (`specs/bkdk-canonical-machine-interface`
//! S1-C6, ADR bw87): the generator's typed program as instructions, the instructions translated
//! by the crate's writers.

use machine_formats_core::gcode::canonical::{self as c, Unsupported};
use machine_formats_core::gcode::{self as fm, ChangePlan, JobTool};

use super::{GcodeHeader, OutputFormat, PassStart, Prepared, SetupWrite, pass_starts};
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

/// The canonical program of `job` with the spindle at `rpm` at the start and, for each move of `job`, the index in the program's body of the
/// instruction the move starts as (`machine_formats_core::gcode::canonical::from_spindle_job_mapped`):
/// the block a pass of the job's map names (`SubmitJobMap`, `specs/bkdk` S1-C23, S1b-C20).
#[must_use]
pub fn canonical_job_mapped(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    rpm: Rpm,
) -> (CanonicalJob, Vec<usize>) {
    let prepared = Prepared::new(job, header);
    let (program, starts) =
        c::from_spindle_job_mapped(&prepared.program, &prepared.title, prepared.safe, rpm);
    let mut tools: Vec<(usize, JobTool)> = Vec::new();
    for run in &prepared.program.runs {
        if !tools.iter().any(|(n, _)| *n == run.number) {
            tools.push((run.number, run.tool.clone()));
        }
    }
    (CanonicalJob { program, tools }, starts)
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

/// The pass starts of `job` named by canonical blocks: `blocks` is, per move, the line of the
/// block the move starts as (`canonical_job_mapped`, then the line of that instruction). A Drill
/// is named once, at its first hole: a hole is one block, and a translation may write all the
/// holes of one operation as one canned cycle, so only the first block surely starts an output
/// line (`SubmitJobMap` refuses a block that starts none, S1-C23).
#[must_use]
pub fn canonical_pass_starts(job: &CncJob, blocks: &[usize]) -> Vec<PassStart> {
    let mut seen: Vec<usize> = Vec::new();
    pass_starts(&job.moves, blocks)
        .into_iter()
        .filter(|start| {
            let drills = job.drills.get(start.operation).copied().flatten().is_some();
            if !drills {
                return true;
            }
            let first = !seen.contains(&start.operation);
            seen.push(start.operation);
            first
        })
        .collect()
}
