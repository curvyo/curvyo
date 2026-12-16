//! The `M6` tool change of grblHAL, Mach3, Mach4 and `LinuxCNC` (`specs/0161-cnc-output`
//! criterion 86): `T<n> M6` and the dialect's tool length offset; the controller moves the
//! machine for the change itself.

use super::Writer;
use super::rules::LengthOffset;
use crate::tool_change::ToolChange;
use crate::tool_runs::ToolRun;

/// `T<number> M6` and its offset: the first tool's load before the first cut.
pub(super) fn load(w: &mut Writer, number: usize, offset: LengthOffset) {
    w.line(&format!("T{number} M6"));
    match offset {
        LengthOffset::None => {}
        LengthOffset::Loaded => w.line("G43"),
        LengthOffset::Numbered => w.line(&format!("G43 H{number}")),
    }
}

/// The change to `run`: the spindle off, a rapid to safe height, the load, the spindle at the
/// new tool's speed, the profile's spin-up dwell and, since the controller may have moved Z for
/// the change, a rapid back to safe height.
pub(super) fn write(
    w: &mut Writer,
    change: &ToolChange,
    run: &ToolRun,
    safe: f64,
    offset: LengthOffset,
) {
    w.line("M5");
    w.motion(true, [None, None, Some(safe)], None);
    load(w, run.number, offset);
    w.line(&format!("M3 S{}", run.tool.rpm.get()));
    w.dwell(change.spin_up.get());
    w.at[2] = None;
    w.motion(true, [None, None, Some(safe)], None);
}
