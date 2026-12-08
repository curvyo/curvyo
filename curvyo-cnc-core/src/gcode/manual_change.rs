//! The manual tool change (GRBL's, and the pause of Smoothie, Duet and Generic) (`specs/0161-cnc-output` criteria 75 and 76, `adrs.md` CN27): the
//! change steps as a pause with its comment, the optional probe and the spin-up dwell.

use super::Writer;
use super::number;
use super::rules::ChangeStyle;
use super::text::comment;
use crate::tool_change::{ChangeStep, ToolChange, change_steps};
use crate::tool_runs::ToolRun;

/// The words of the change to `run` with the profile's `change` values.
pub(super) fn write(w: &mut Writer, change: &ToolChange, run: &ToolRun, safe: f64) {
    let ChangeStyle::ManualPause { stop, probe } = w.rules.change else {
        return;
    };
    // A controller without GRBL's probe words writes no probe and no clip pauses, whatever the
    // profile stores (criterion 19).
    let change = ToolChange {
        probe: change.probe && probe,
        ..*change
    };
    for step in change_steps(&change, run.number, &run.tool) {
        match step {
            ChangeStep::SpindleOff => w.line("M5"),
            ChangeStep::Retract => w.motion(true, [None, None, Some(safe)], None),
            ChangeStep::ToChangeHeight(h) => {
                w.motion(true, [None, None, Some(h.as_mm())], None);
            }
            ChangeStep::Pause(text) => {
                w.line(&comment(w.rules.comment, &text));
                w.line(stop);
            }
            ChangeStep::Probe { distance, feed } => {
                let f = number(feed.get());
                w.line(&format!("G91 G38.2 Z-{} F{f}", number(distance.as_mm())));
                w.line("G90");
                // The probe leaves Z where it touched and the feed at the probe's.
                w.feed = Some(super::text::micrometres(feed.get()));
                w.at[2] = None;
            }
            ChangeStep::SetZ(plate) => {
                w.line(&format!("G10 L20 P0 Z{}", number(plate.get())));
                w.at[2] = Some(super::text::micrometres(plate.get()));
            }
            ChangeStep::SpindleOn(rpm) => w.line(&format!("M3 S{}", rpm.get())),
            ChangeStep::Dwell(s) => w.dwell(s.get()),
        }
    }
}
