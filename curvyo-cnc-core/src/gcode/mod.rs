//! The G-code of a CNC job (`specs/0161-cnc-output`, `specs/bkdk-canonical-machine-interface`
//! S1-C1 to S1-C3): the generator's job is turned into the typed program of
//! `machine-formats-core`, which writes it in the dialect's spelling. This module holds what the
//! writers must not: the product's header, the tool-change strategies that make the typed steps
//! (a described change, the changer) and the frame writer.

mod canonical;
mod canonical_outputs;
mod dialects;
mod frame;
mod plan;

pub(crate) use frame::arc_extremes;
pub use frame::{FRAME_FEED_MM_MIN, FrameHeader, FrameShape, frame_outline, write_frame};
pub use machine_formats_core::gcode::{
    CHORD_TOLERANCE, MAX_LINE, PassStart, WrittenHold, number, pass_starts, written,
};

use std::collections::BTreeMap;

use curvyo_document_core::Length;
use curvyo_library_core::ProgramLines;
use machine_formats_core::gcode as fm;

use crate::change_setup::{ChangeSetup, MachineZ, StockTop};
use crate::changer_setup::{ChangerError, ChangerPath, ChangerSetup};
use crate::job_moves::CncJob;
use crate::tool_change::ToolChange;
use crate::tools::{Tool, ToolKind};
use crate::units::Rpm;

pub use canonical::{
    CanonicalJob, ChangeSource, JobData, canonical_data, canonical_job_mapped,
    canonical_job_mapped_outputs, canonical_pass_starts, write_canonical,
};
pub use canonical_outputs::OutputPair;
pub use dialects::OutputFormat;
pub use plan::{changer as change_plan_changer, described as change_plan_described};

/// The profile's header values of a G-code file.
#[derive(Debug, Clone, Copy)]
pub struct GcodeHeader<'a> {
    /// The page's name.
    pub page: &'a str,
    /// The job's tool when it runs one (a job of several names each run's).
    pub tool: &'a Tool,
    /// The safe height above the top of the material.
    pub safe: Length,
    /// The profile's tool change and probe values.
    pub change: &'a ToolChange,
    /// The profile's header and footer lines (ADR hg07); none writes today's file.
    pub program: &'a ProgramLines,
}

/// A job file written with a description.
#[derive(Debug, Clone, PartialEq)]
pub struct SetupWrite {
    /// The file's text.
    pub text: String,
    /// The holds in file order.
    pub holds: Vec<WrittenHold>,
    /// Per move of the job, the line that writes it (as [`move_lines`]).
    pub move_lines: Vec<usize>,
}

/// How the header describes `tool`.
fn tool_text(tool: &Tool) -> String {
    match tool.kind {
        ToolKind::Flat | ToolKind::Ball => {
            format!("{}, {} flutes", tool.name(), tool.flutes.get())
        }
        ToolKind::Drill => tool.name(),
        // The degree sign is no plain ASCII: the header spells it out.
        ToolKind::VBit => format!(
            "V-bit {} deg, {} mm, tip {} mm",
            tool.angle.get(),
            tool.diameter.get(),
            number(tool.tip.get())
        ),
    }
}

impl Tool {
    /// The tool as the writer needs it: its names and its speed.
    #[must_use]
    pub fn job_tool(&self) -> fm::JobTool {
        fm::JobTool {
            name: self.name(),
            description: tool_text(self),
            rpm: self.rpm,
        }
    }
}

/// The typed program of `job`.
#[must_use]
pub fn program_of(job: &CncJob) -> fm::Program {
    fm::Program {
        moves: job.moves.clone(),
        runs: job
            .runs
            .iter()
            .map(|run| fm::ToolRun {
                number: run.number,
                first_move: run.first_move,
                tool: run.tool.job_tool(),
            })
            .collect(),
        drills: job.drills.clone(),
        speeds: job.speeds.clone(),
        marks: job.marks,
        ..fm::Program::default()
    }
}

/// What a file says besides the moves, owned so the writer can borrow it.
struct Prepared {
    program: fm::Program,
    title: String,
    tool: fm::JobTool,
    safe: fm::Mm,
    change: fm::ChangeNumbers,
    header_lines: Vec<String>,
    footer_lines: Vec<String>,
}

impl Prepared {
    fn new(job: &CncJob, header: &GcodeHeader<'_>) -> Self {
        Self::of(program_of(job), header)
    }

    fn of(program: fm::Program, header: &GcodeHeader<'_>) -> Self {
        Self {
            program,
            title: format!("Curvyo CNC job: {}", header.page),
            tool: header.tool.job_tool(),
            safe: fm::Mm(header.safe.as_mm()),
            change: header.change.numbers(),
            header_lines: header.program.header.clone(),
            footer_lines: header.program.footer.clone(),
        }
    }

    fn header(&self) -> fm::Header<'_> {
        fm::Header {
            title: &self.title,
            tool: &self.tool,
            safe: self.safe,
            change: self.change,
            header_lines: &self.header_lines,
            footer_lines: &self.footer_lines,
        }
    }

    fn write(&self, format: OutputFormat, rpm: Rpm, plan: Option<&fm::ChangePlan>) -> SetupWrite {
        let out = fm::write(&self.program, &self.header(), format.dialect(), rpm, plan);
        SetupWrite {
            text: out.text,
            holds: out.holds,
            move_lines: out.move_lines,
        }
    }
}

/// The G-code of `job` in `format` with the header `header` and the spindle at `rpm` at the
/// start; each tool change and Drill as the dialect's rules say (criteria 75, 76, 86, 87). The
/// same job writes the same bytes (criterion 14); a GRBL job of one tool writes what slice 1
/// wrote, arcs aside (criteria 81, 88).
#[must_use]
pub fn write_gcode(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
) -> String {
    Prepared::new(job, header).write(format, rpm, None).text
}

/// The G-code of `job` written with the tool-change description `setup` (`specs/3q0n` slice 7,
/// ADR 5r7c): the change of each tool and, for a sensor, the reference run of the first tool, as
/// [`crate::sequence`] says. A format outside the GRBL family ignores the description and writes
/// [`write_gcode`]'s text (S7-C21). `stock` gives scenario D its touch point. The holds name the
/// `M0` lines for the guide's plan.
#[must_use]
pub fn write_gcode_setup(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    setup: &ChangeSetup,
    stock: Option<&StockTop>,
    format: OutputFormat,
    rpm: Rpm,
) -> SetupWrite {
    let prepared = Prepared::new(job, header);
    if !format.uses_change_setup() {
        return prepared.write(format, rpm, None);
    }
    let plan = plan::described(job, setup, stock);
    prepared.write(format, rpm, Some(&plan))
}

/// The G-code of `job` written through the changer `changer` (`specs/3q0n` slice 9, ADR qyhc):
/// path 1 writes the moves of S9-C2 for each change and the first tool's reference run on the
/// sensor; path 2 (the controller's macro) and a format outside the GRBL family write
/// [`write_gcode`]'s text, whose `T<n> M6` the controller runs (S9-C8).
///
/// # Errors
/// [`ChangerError::NoPocket`] naming the first tool of the job that no pocket holds; nothing is
/// written then (a position is never invented).
pub fn write_gcode_changer(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    changer: &ChangerSetup,
    stock: Option<&StockTop>,
    format: OutputFormat,
    rpm: Rpm,
) -> Result<SetupWrite, ChangerError> {
    write_gcode_changer_raised(job, header, changer, stock, &BTreeMap::new(), format, rpm)
}

/// [`write_gcode_changer`] with the safe Z of some changes raised (`raised`, by the change's index,
/// 0 is the first change; S9-C4): that change's XY moves, pocket approach and probe start use the
/// higher Z, and its probe may go as much further down. A raise never goes above Z 0, the top
/// of GRBL's machine space; [`write_gcode_changer_within`] names another top.
///
/// # Errors
/// As [`write_gcode_changer`].
pub fn write_gcode_changer_raised(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    changer: &ChangerSetup,
    stock: Option<&StockTop>,
    raised: &BTreeMap<usize, MachineZ>,
    format: OutputFormat,
    rpm: Rpm,
) -> Result<SetupWrite, ChangerError> {
    write_gcode_changer_within(job, header, changer, stock, (raised, 0.0), format, rpm)
}

/// [`write_gcode_changer_raised`] with the machine's `z_top` (the Z travel's highest machine Z): a
/// raised safe Z above it is written at `z_top` (the editor offers none, a hand-made one is
/// clamped rather than sent to a controller that would refuse the move, S9-C4).
///
/// # Errors
/// As [`write_gcode_changer`].
pub fn write_gcode_changer_within(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    changer: &ChangerSetup,
    stock: Option<&StockTop>,
    (raised, z_top): (&BTreeMap<usize, MachineZ>, f64),
    format: OutputFormat,
    rpm: Rpm,
) -> Result<SetupWrite, ChangerError> {
    let prepared = Prepared::new(job, header);
    if changer.path == ChangerPath::ControllerMacro || !format.uses_change_setup() {
        return Ok(prepared.write(format, rpm, None));
    }
    let tools: Vec<u32> = job
        .runs
        .iter()
        .map(|r| u32::try_from(r.number).unwrap_or(u32::MAX))
        .collect();
    changer.check_tools(&tools)?;
    let plan = plan::changer(job, changer, stock, raised, z_top);
    Ok(prepared.write(format, rpm, Some(&plan)))
}

/// Per move of `job`, the line of [`write_gcode`]'s text (from 1) that writes it: a move that
/// writes nothing reads the line before, a canned cycle's moves its cycle line (the warnings of
/// `specs/0161-cnc-output` criterion 110).
#[must_use]
pub fn move_lines(
    job: &CncJob,
    header: &GcodeHeader<'_>,
    format: OutputFormat,
    rpm: Rpm,
) -> Vec<usize> {
    Prepared::new(job, header)
        .write(format, rpm, None)
        .move_lines
}
