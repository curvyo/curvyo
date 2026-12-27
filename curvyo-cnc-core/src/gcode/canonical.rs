//! The canonical program of a CNC job, in both directions (`specs/bkdk-canonical-machine-interface`
//! S1-C6, ADR bw87): the generator's typed program as instructions, the instructions translated
//! by the crate's writers.

use machine_formats_core::gcode::canonical::{self as c, Unsupported};

/// What a canonical job carries beyond its moves (E6, E7).
pub use c::JobData;
use machine_formats_core::gcode::{self as fm, ChangePlan, JobTool};

use std::collections::BTreeMap;

use super::canonical_outputs::{OutputPair, place_outputs};
use super::{GcodeHeader, OutputFormat, PassStart, Prepared, SetupWrite, pass_starts};
use crate::change_setup::{ChangeSetup, MachineZ, Measure, StockTop};
use crate::changer_setup::{ChangerPath, ChangerSetup};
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

/// How the page changes tools, as the job's Export reads it: the changer, else the description.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChangeSource<'a> {
    /// The page's changer.
    pub changer: Option<&'a ChangerSetup>,
    /// The page's description (written only when there is no changer).
    pub setup: Option<&'a ChangeSetup>,
    /// The stock's top on the page, scenario D's source of the touch point.
    pub stock: Option<&'a StockTop>,
}

/// The job data Export writes into the lines of the changes (E6, E7) and a canonical job must say
/// in its text, because the connector's config does not hold them (`specs/bkdk` S1b-C32, S1b-C34):
/// - a change raised over a fixture (`raised`, by the change's index, held to the Z travel's top
///   `z_top` as the writer holds it) where the changer writes moves and the raise lifts its safe Z;
/// - the centre of the stock for a plate on the workpiece with no stored touch point, where the
///   job changes tools and the description is what Export writes.
#[must_use]
pub fn canonical_data(
    job: &CncJob,
    source: ChangeSource<'_>,
    format: OutputFormat,
    (raised, z_top): (&BTreeMap<usize, MachineZ>, MachineZ),
) -> JobData {
    let um = |mm: f64| -> i64 {
        // invariant: machine coordinates in µm are far below 2^53
        #[allow(clippy::cast_possible_truncation)]
        let v = (mm * 1000.0).round() as i64;
        v
    };
    let mut data = JobData::default();
    if !format.uses_change_setup() || job.runs.len() < 2 {
        return data;
    }
    match (source.changer, source.setup) {
        (Some(changer), _) => {
            if changer.path != ChangerPath::Written {
                return data;
            }
            for (&change, z) in raised {
                if change + 1 >= job.runs.len() {
                    continue;
                }
                if let Some(z) = changer.raised_safe_z(*z, z_top) {
                    data.raises.insert(change, c::Length(um(z.get())));
                }
            }
        }
        (None, Some(setup)) => {
            if let (Measure::OnStock { at: None, .. }, Some(stock)) = (&setup.measure, source.stock)
            {
                let centre = stock.centre();
                data.stock_centre = Some([c::Length(um(centre.x())), c::Length(um(centre.y()))]);
            }
        }
        (None, None) => {}
    }
    data
}

/// The canonical program of `job` with the spindle at `rpm` at the start, `data` its raised changes and
/// the stock's centre (E6, E7) and, for each move of `job`, the index in the program's body of the
/// instruction the move starts as (`machine_formats_core::gcode::canonical::from_spindle_job_mapped`):
/// the block a pass of the job's map names (`SubmitJobMap`, `specs/bkdk` S1-C23, S1b-C20).
#[must_use]
pub fn canonical_job_mapped(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    rpm: Rpm,
    data: &JobData,
) -> (CanonicalJob, Vec<usize>) {
    canonical_job_mapped_outputs(job, header, rpm, data, &[])
}

/// [`canonical_job_mapped`] with each operation's output words: `pairs[i]` is the on word and the
/// off word of operation `i` (`None` for one without an output; S2b-C3, S2b-C7). The starts count
/// the inserted words.
#[must_use]
pub fn canonical_job_mapped_outputs(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    rpm: Rpm,
    data: &JobData,
    pairs: &[Option<OutputPair>],
) -> (CanonicalJob, Vec<usize>) {
    let prepared = Prepared::new(job, header);
    let (mut program, starts) =
        c::from_spindle_job_mapped(&prepared.program, &prepared.title, prepared.safe, rpm, data);
    let (body, starts) = place_outputs(
        &prepared.program.moves,
        std::mem::take(&mut program.body),
        starts,
        pairs,
    );
    program.body = body;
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
