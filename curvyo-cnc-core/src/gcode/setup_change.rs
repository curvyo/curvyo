//! The tool change written from a description (`specs/3q0n` slice 7, ADR 5r7c decision 4): the
//! lines of the steps of [`crate::change_sequence`], the holds with their line numbers for the
//! guide's plan, and the reference run of scenario C.

use std::fmt::Write as _;
use std::ops::RangeInclusive;

use super::Writer;
use super::number;
use super::text::comment;
use crate::change_sequence::{Approach, HoldKind, Occasion, StepKind, sequence};
use crate::change_setup::{ChangeSetup, Scenario, StockTop};
use crate::job_moves::Move;
use crate::tool_change::{REMOVE_CLIP, change_text};
use crate::tool_runs::ToolRun;
use crate::units::SpinUpS;

/// The header line of a job with a tool-change plan (S7-C23).
pub(super) const HOMED_NOTE: &str = "Tool change needs a homed machine";
/// The comment of the measure hold of scenario C in a file for another sender (S7-C6).
const SET_Z_AGAIN: &str = "Set Z again: no tool length offset without the Curvyo connector";

/// One `M0` hold of the written file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenHold {
    /// The 1-based line of the `M0`.
    pub line: u32,
    /// Which hold of a change it is.
    pub kind: HoldKind,
    /// The T number of the change (of the first tool for the reference run).
    pub tool: usize,
    /// For a measure or reference hold: the lines of the measuring, which a retry writes again.
    pub measure: Option<RangeInclusive<u32>>,
    /// Which hold of the change this is: 0 is the first.
    pub index: usize,
}

/// A job file written with a description.
#[derive(Debug, Clone, PartialEq)]
pub struct SetupWrite {
    /// The file's text.
    pub text: String,
    /// The holds in file order.
    pub holds: Vec<WrittenHold>,
    /// Per move of the job, the line that writes it (as [`super::move_lines`]).
    pub move_lines: Vec<usize>,
}

/// The description and what the writer collects while it runs.
pub(super) struct Ctx<'a> {
    pub setup: &'a ChangeSetup,
    /// The changer whose moves replace the manual change (path 1, slice 9); `setup` is then its
    /// sensor change, which writes the reference run of the first tool.
    pub changer: Option<&'a crate::changer_setup::ChangerSetup>,
    /// The safe Z the maker raised for a change of the changer, by the change's index (S9-C4).
    pub raised: &'a std::collections::BTreeMap<usize, crate::change_setup::MachineZ>,
    /// The highest machine Z a raised safe Z may take (the top of the Z travel).
    pub z_top: f64,
    /// How many changes of the changer are written so far.
    pub changes_done: usize,
    pub stock: Option<&'a StockTop>,
    pub spin_up: SpinUpS,
    pub holds: Vec<WrittenHold>,
}

pub(super) fn next_line(w: &Writer) -> u32 {
    // invariant: a job file has far fewer than 2^32 lines
    u32::try_from(w.out.matches('\n').count() + 1).unwrap_or(u32::MAX)
}

pub(super) fn g53(w: &mut Writer, x: Option<(f64, f64)>, z: Option<f64>) {
    let mut line = String::from("G53 G0");
    if let Some((x, y)) = x {
        let _ = write!(line, " X{} Y{}", number(x), number(y));
        w.at[0] = None;
        w.at[1] = None;
    }
    if let Some(z) = z {
        let _ = write!(line, " Z{}", number(z));
        w.at[2] = None;
    }
    w.line(&line);
}

/// The lines of the steps of one change (or reference run) of `run`; `first` is the move the cut
/// resumes with. The head ends at the first cut point at the work safe height `safe`.
pub(super) fn write_change(
    w: &mut Writer,
    ctx: &mut Ctx<'_>,
    occasion: Occasion,
    run: &ToolRun,
    first: Option<&Move>,
    safe: f64,
) {
    let setup = ctx.setup;
    let seq = sequence(setup, occasion, ctx.stock);
    let clipped = matches!(setup.scenario(), Scenario::Plate | Scenario::PlateOnStock);
    let (mut index, mut measure_start) = (0, next_line(w));
    for step in &seq.steps {
        match &step.kind {
            StepKind::SpindleOff => w.line("M5"),
            StepKind::SpinDown(s) => w.dwell(s.get()),
            StepKind::RetractSafe => g53(w, None, Some(setup.safe_z.get())),
            StepKind::ToChangeAt(at) => g53(w, Some((at.x(), at.y())), None),
            StepKind::Hold(kind) => {
                let text = match kind {
                    HoldKind::Change => change_text(run.number, &run.tool, clipped),
                    HoldKind::Measure if setup.scenario() == Scenario::Sensor => {
                        SET_Z_AGAIN.to_owned()
                    }
                    HoldKind::Measure => REMOVE_CLIP.to_owned(),
                    HoldKind::Reference | HoldKind::ToolOut | HoldKind::ToolIn => {
                        SET_Z_AGAIN.to_owned()
                    }
                };
                let measuring = *kind != HoldKind::Change || occasion == Occasion::Reference;
                let end = next_line(w).saturating_sub(1);
                w.line(&comment(w.rules.comment, &text));
                let line = next_line(w);
                w.line("M0");
                ctx.holds.push(WrittenHold {
                    line,
                    kind: *kind,
                    tool: run.number,
                    measure: measuring.then_some(measure_start..=end),
                    index,
                });
                index += 1;
                measure_start = next_line(w);
            }
            StepKind::Approach(Approach::Machine { route, to }) => {
                for p in route.iter().chain(std::iter::once(to)) {
                    g53(w, Some((p.x(), p.y())), None);
                }
            }
            StepKind::Approach(Approach::Work(p)) => {
                w.at[0] = None;
                w.at[1] = None;
                w.motion(true, [Some(p.x()), Some(p.y()), None], None);
            }
            StepKind::Probe(probe) => {
                let feed = number(probe.feed().get());
                w.line(&format!(
                    "G91 G38.2 Z-{} F{feed}",
                    number(probe.travel().as_mm())
                ));
                w.line("G90");
                w.feed = Some(super::text::micrometres(probe.feed().get()));
                w.at[2] = None;
            }
            StepKind::SetWorkZ(plate) => {
                w.line(&format!("G10 L20 P0 Z{}", number(plate.get())));
                w.at[2] = None;
            }
            StepKind::SpindleOn => w.line(&format!("M3 S{}", run.tool.rpm.get())),
            StepKind::SpinUp => w.dwell(ctx.spin_up.get()),
            StepKind::Return => {
                if let Some(to) = first.map(|m| m.to) {
                    return_to_cut(w, to.x(), to.y(), safe);
                }
            }
            _ => {}
        }
    }
    if occasion == Occasion::Reference {
        // The reference run ends before the spindle starts: the head goes back at the first cut.
        if let Some(to) = first.map(|m| m.to) {
            return_to_cut(w, to.x(), to.y(), safe);
        }
    }
}

/// XY of the first cut point at the machine safe Z the head is at, then Z down to the work safe
/// height (S7-C3).
pub(super) fn return_to_cut(w: &mut Writer, x: f64, y: f64, safe: f64) {
    w.at = [None; 3];
    w.motion(true, [Some(x), Some(y), None], None);
    w.motion(true, [None, None, Some(safe)], None);
}
