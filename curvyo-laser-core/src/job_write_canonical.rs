//! A laser job as a canonical program, then as a dialect's bytes (`specs/bkdk-canonical-machine-interface`
//! S1-C6): the typed program of [`crate::job_write_program`] as instructions, translated by the
//! GRBL writer.

use machine_formats_core::gcode::canonical::{Program, Unsupported};
use machine_formats_core::laser::{
    AirWord, LaserContext, Written, from_laser_program, mm_of_um, to_laser_program,
    write as write_program,
};

use crate::job_moves::Job;
use crate::job_write::dialect;
use crate::job_write_addon::AirOut;
use crate::job_write_outputs::{Pair, place_outputs};
use crate::job_write_program::program_of;
use crate::machine_profile::OutputFormat;

/// The canonical program of `job`; the flow of its blocks is an air add-on marker when the machine
/// has an air pump (`air`), the format-1 air choice. A job that homes first carries E8.
#[must_use]
pub fn canonical_program(job: &Job, air: Option<&AirOut>) -> Program {
    canonical_program_with(job, AirWord::marker_if(air.is_some()))
}

/// The canonical program of `job` with the air pump's flow carried as `air` says (S2-C8): the
/// marker, or `M68 E<n> Q<flow>` for a hook output and `M67 E<n> Q<flow>` for a pin output.
#[must_use]
pub fn canonical_program_with(job: &Job, air: AirWord) -> Program {
    built(&program_of(job), air, &[]).0
}

/// The program of `program` with its blocks' output words and where its marks stand in the body.
fn built(
    program: &machine_formats_core::laser::LaserProgram,
    air: AirWord,
    pairs: &[Option<Pair>],
) -> (Program, Option<[usize; 2]>) {
    let (mut out, marks) = from_laser_program(program, air);
    let (body, marks) = place_outputs(program, std::mem::take(&mut out.body), marks, pairs);
    out.body = body;
    (out, marks)
}

/// The canonical version `job`'s text needs (the program's own rule: 2 for a job that homes
/// first, E8, else 1).
#[must_use]
pub fn canonical_version(job: &Job) -> u32 {
    canonical_program(job, None).version()
}

/// A laser job as canonical text for a connector that translates it with its own config
/// (`specs/bkdk` S1b-C20, S1b-C36): the text and, for a job with reference marks, where they are.
#[derive(Debug, Clone, PartialEq)]
pub struct CanonicalJob {
    /// The canonical text.
    pub text: String,
    /// The reference marks, named in the lines of `text`; `None` without marks.
    pub marks: Option<CanonicalMarks>,
}

/// The two reference marks of a canonical job: the map a client sends (`SubmitJobMap`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanonicalMarks {
    /// The centres of the crosses in mm, as the dialect writer reports them (mirrors `MarkSpan.centres`).
    pub centres: [[f64; 2]; 2],
    /// The line of the job's first move and the line of its last mark move in the canonical text;
    /// the connector maps them to the lines of the text it writes.
    pub lines: [u32; 2],
}

/// The canonical text of `job` and its marks (`specs/bkdk` S1b-C20, S1b-C36).
#[must_use]
pub fn canonical_job(job: &Job, air: Option<&AirOut>) -> CanonicalJob {
    canonical_job_outputs(job, AirWord::marker_if(air.is_some()), &[])
}

/// [`canonical_job`] with the air pump's flow carried as `air` says (S2-C8: the marker, or `M68`/`M67`
/// for an air output) and each block's output words (S2b-C3, see `built`);
/// the marks' lines count them.
#[must_use]
pub fn canonical_job_outputs(job: &Job, air: AirWord, pairs: &[Option<Pair>]) -> CanonicalJob {
    let program = program_of(job);
    let (built, marks) = built(&program, air, pairs);
    let written = machine_formats_core::gcode::canonical::write(&built);
    // invariant: `from_laser_program` names instructions of `built`, and `write` gives every
    // instruction a line, so a mark's index is in `written.lines`
    let marks = program
        .marks
        .zip(marks)
        .map(|(centres, [first, last])| CanonicalMarks {
            centres: centres.map(|c| [mm_of_um(c.x), mm_of_um(c.y)]),
            lines: [written.lines[first], written.lines[last]],
        });
    CanonicalJob {
        text: written.text,
        marks,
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
    write_program(&typed, dialect(format), air.map(AirOut::drive).as_ref())
        .map_err(|lack| Unsupported::new(0, lack.to_string()))
}
