//! The restart entry of a spindle job in RS274 words, and the order its families share.

use super::{
    Retract, SPIN_UP_SECONDS, coolant, coordinate, descent_feed, head, short, spindle, state,
    travel,
};
use crate::modal::{Modal, Spindle};

/// The lines of a spindle restart: the tool leaves the material straight up first. `M5`, `M9`,
/// the fixed modes; the retract alone in its block (`G53 G0 Z<z>` in machine coordinates, `G0 Z<z>` in work
/// coordinates for a machine that cannot home); the travel in X
/// and Y at that height; the coolant; `S` with `M3`/`M4`; `G4 P<spin-up>`; the descent to the
/// line's Z at the job's feed (`G1`, never rapid); then the rebuilt state. The spindle is
/// switched on above the material and the cut starts only after the dwell (`specs/0118` 38,
/// Frage zgx8 A). Not yet tried on a machine.
pub(crate) fn mill_entry(modal: &Modal, retract: Retract) -> Vec<String> {
    spindle_entry(modal, retract, None, true, |seconds| {
        format!("G4 P{}", short(seconds))
    })
}

/// [`mill_entry`]'s order with the pieces a family chooses: the `start` line it opens with, whether
/// the coolant words (`M9` and the state's) are written, and the dwell line of the spin-up.
pub(super) fn spindle_entry(
    modal: &Modal,
    retract: Retract,
    start: Option<String>,
    coolant_words: bool,
    dwell: impl Fn(f64) -> String,
) -> Vec<String> {
    let mut lines: Vec<String> = start.into_iter().collect();
    lines.extend(head(modal, coolant_words));
    lines.push(retract.line());
    lines.push(travel(modal));
    if coolant_words {
        lines.extend(coolant(modal));
    }
    lines.push(spindle(modal));
    if modal.spindle != Spindle::Off {
        lines.push(dwell(modal.spin_up.unwrap_or(SPIN_UP_SECONDS)));
    }
    if let Some(z) = modal.position[2] {
        lines.push(format!(
            "G1 Z{} F{}",
            coordinate(z),
            short(descent_feed(modal))
        ));
    }
    lines.extend(state(modal));
    lines
}
