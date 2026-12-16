//! The change through the magazine written from a changer (`specs/3q0n` slice 9, ADR qyhc
//! decision 2): the lines of the steps of [`crate::changer_sequence`] in the order of S9-C2.
//! Every XY move is made at the safe Z, a pocket is entered by Z only, and the drawbar closes
//! (`M9`) before the sensor is touched.

use super::changer_sequence::{ChangerStep, changer_sequence};
use super::sequence::HoldKind;
use super::setup::MachineZ;
use super::setup_write::{Ctx, WrittenHold, g53, next_line};
use crate::cnc::number;
use crate::cnc::text::{comment, micrometres};
use crate::cnc::writer::Writer;
use crate::program::JobTool;

/// The comment of the first hold: the You row it carries.
pub const TOOL_OUT: &str = "Tool is out of the holder";
/// The comment of the second hold.
pub const TOOL_IN: &str = "Tool is in the holder";
/// The comment of the measure hold in a file for another sender (as scenario C's).
const SET_Z_AGAIN: &str = "Set Z again: no tool length offset without the Curvyo connector";

/// The lines of the change from `old`'s tool to `run`'s; `first` is the move the cut resumes
/// with. The head ends at the first cut point at the work safe height `safe`.
pub(crate) fn write_changer_change(
    w: &mut Writer,
    ctx: &mut Ctx<'_>,
    old: &JobTool,
    run: &JobTool,
    first: Option<(f64, f64)>,
    safe: f64,
) {
    let Some(base) = ctx.changer else { return };
    let raised = ctx.raised;
    // The writer's own limit: a raise above the Z travel's top is written at the top.
    let raised = raised.and_then(|z| MachineZ::new(z.get().min(ctx.z_top)));
    let local = raised.map(|z| base.with_safe_z(z));
    let changer = local.as_ref().unwrap_or(base);
    let pocket = |r: &JobTool| changer.pocket_of(r.number);
    let (Some((_, from)), Some((_, to))) = (pocket(old), pocket(run)) else {
        // invariant: the writer's entry checked every tool has a pocket
        return;
    };
    let seq = changer_sequence(changer, *from, *to);
    let (mut index, mut measure_start) = (0, next_line(w));
    for step in &seq.steps {
        match step {
            ChangerStep::SpindleOff => w.line("M5"),
            ChangerStep::SpinDown(s) => w.dwell(s.get()),
            ChangerStep::RetractSafe => g53(w, None, Some(changer.safe_z.get())),
            ChangerStep::ToPocket(p) => g53(w, Some((p.at.x(), p.at.y())), None),
            ChangerStep::PickHeight(p) => g53(w, None, Some(p.pick_z.get())),
            ChangerStep::DrawbarOpen(d) => {
                w.line(d.word.word());
                w.dwell(d.dwell.get());
            }
            ChangerStep::DrawbarClose(d) => {
                w.line("M9");
                w.dwell(d.dwell.get());
            }
            ChangerStep::Hold(kind) => {
                let text = match kind {
                    HoldKind::ToolOut => format!("{TOOL_OUT}: T{}", old.number),
                    HoldKind::ToolIn => format!("{TOOL_IN}: T{}", run.number),
                    _ => SET_Z_AGAIN.to_owned(),
                };
                let end = next_line(w).saturating_sub(1);
                w.line(&comment(w.rules.comment, &text));
                let line = next_line(w);
                w.line("M0");
                ctx.holds.push(WrittenHold {
                    line,
                    kind: *kind,
                    tool: run.number,
                    measure: (*kind == HoldKind::Measure).then_some(measure_start..=end),
                    index,
                });
                index += 1;
                measure_start = next_line(w);
            }
            ChangerStep::ToSensor { route, to } => {
                for p in route.iter().chain(std::iter::once(to)) {
                    g53(w, Some((p.x(), p.y())), None);
                }
            }
            ChangerStep::Probe(probe) => {
                let feed = number(probe.feed().get());
                w.line(&format!(
                    "G91 G38.2 Z-{} F{feed}",
                    number(probe.travel().as_mm())
                ));
                w.line("G90");
                w.feed = Some(micrometres(probe.feed().get()));
                w.at[2] = None;
            }
            ChangerStep::BackAlongRoute(route) => {
                for p in route {
                    g53(w, Some((p.x(), p.y())), None);
                }
            }
            ChangerStep::SpindleOn => w.line(&format!("M3 S{}", run.speed)),
            ChangerStep::SpinUp => w.dwell(ctx.spin_up),
            ChangerStep::Return => {
                if let Some((x, y)) = first {
                    super::setup_write::return_to_cut(w, x, y, safe);
                }
            }
            _ => {}
        }
    }
}
