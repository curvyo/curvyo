//! The tool change written from typed steps (`specs/3q0n` slices 7 and 9, ADR 5r7c decision 4,
//! ADR qyhc decision 2): the lines of the steps of a [`Block`], the holds with their line numbers
//! for the guide's plan, and the reference run of scenario C. The strategy that makes the steps
//! lives with the generator; here every step is written the same way whoever made it.

use std::fmt::Write as _;

use super::Writer;
use super::changer_write::hold_text;
use super::number;
use super::program::{Block, Move, Step, WrittenHold};
use super::text::comment;
use crate::units::SpinUpS;

/// The header line of a job with a tool-change plan (S7-C23).
pub(super) const HOMED_NOTE: &str = "Tool change needs a homed machine";

/// The steps' context: what the writer collects while it runs.
pub(super) struct Ctx {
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

/// The lines of the steps of one change (or reference run) of `block`; `first` is the move the cut
/// resumes with. The head ends at the first cut point at the work safe height `safe`.
pub(super) fn write_block(
    w: &mut Writer,
    ctx: &mut Ctx,
    block: &Block,
    first: Option<&Move>,
    safe: f64,
) {
    let (mut index, mut measure_start) = (0, next_line(w));
    for step in &block.steps {
        match step {
            Step::SpindleOff => w.line("M5"),
            Step::Dwell(s) => w.dwell(s.0),
            Step::MachineXy(x, y) => g53(w, Some((x.0, y.0)), None),
            Step::MachineZ(z) => g53(w, None, Some(z.0)),
            Step::DrawbarOpen { word, dwell } => {
                w.line(word.word());
                w.dwell(dwell.0);
            }
            Step::DrawbarClose { dwell } => {
                w.line("M9");
                w.dwell(dwell.0);
            }
            Step::Hold {
                kind,
                text,
                measuring,
            } => {
                let text = hold_text(*text, block.tool, &block.name, block.old_tool);
                let end = next_line(w).saturating_sub(1);
                w.line(&comment(w.rules.comment, &text));
                let line = next_line(w);
                w.line("M0");
                ctx.holds.push(WrittenHold {
                    line,
                    kind: *kind,
                    tool: block.tool,
                    measure: measuring.then_some(measure_start..=end),
                    index,
                });
                index += 1;
                measure_start = next_line(w);
            }
            Step::WorkXy(x, y) => {
                w.at[0] = None;
                w.at[1] = None;
                w.motion(true, [Some(x.0), Some(y.0), None], None);
            }
            Step::Probe { travel, feed } => {
                let feed = feed.get();
                w.line(&format!(
                    "G91 G38.2 Z-{} F{}",
                    number(travel.0),
                    number(feed)
                ));
                w.line("G90");
                w.feed = Some(super::text::micrometres(feed));
                w.at[2] = None;
            }
            Step::SetWorkZ(plate) => {
                w.line(&format!("G10 L20 P0 Z{}", number(plate.get())));
                w.at[2] = None;
            }
            Step::SpindleOn => w.line(&format!("M3 S{}", block.rpm.get())),
            Step::SpinUp => w.dwell(ctx.spin_up.get()),
            Step::Return => {
                if let Some(to) = first.map(|m| m.to) {
                    return_to_cut(w, to.x(), to.y(), safe);
                }
            }
        }
    }
    if block.reference {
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
