//! The steps of one manual tool change (`specs/0161-cnc-output` criteria 75 and 76, `adrs.md` CN26,
//! CN27), built from the config's change numbers and the job tool.

use crate::program::{JobTool, Mm, MmMin, ProbeNumbers};

/// The numbers of the manual-pause strategy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChangeNumbers {
    /// Where Z waits for the change.
    pub change_height: Mm,
    /// The spin-up dwell, seconds.
    pub spin_up: f64,
    /// The probe, when on.
    pub probe: Option<ProbeNumbers>,
}

/// The comment before the second pause of a probed change.
pub const REMOVE_CLIP: &str = "Remove the probe clip.";

/// One step of a tool change, in the order the machine runs it.
#[derive(Debug, Clone, PartialEq)]
pub enum ChangeStep {
    /// The spindle stops (`M5`).
    SpindleOff,
    /// A rapid up to the safe height.
    Retract,
    /// A rapid in Z only up to the Change height.
    ToChangeHeight(Mm),
    /// A pause with its comment (`M0`).
    Pause(String),
    /// A probe move down by the distance at the feed (`G38.2`).
    Probe {
        /// How far down at most.
        distance: Mm,
        /// The feed.
        feed: MmMin,
    },
    /// The touched point becomes Z = the plate's top (`G10 L20 P0`).
    SetZ(Mm),
    /// The spindle starts at the new tool's speed.
    SpindleOn(u32),
    /// The spin-up dwell.
    Dwell(f64),
}

/// The comment of the change to `tool`: "Tool change: T2 Drill 3 mm", with ". Fit the probe
/// clip." when it probes (criteria 75, 76).
#[must_use]
pub fn change_text(tool: &JobTool, probe: bool) -> String {
    let text = format!("Tool change: T{} {}", tool.number, tool.description);
    if probe {
        format!("{text}. Fit the probe clip.")
    } else {
        text
    }
}

/// The steps of the change to `tool` with the config's `change` numbers.
#[must_use]
pub fn change_steps(change: &ChangeNumbers, tool: &JobTool) -> Vec<ChangeStep> {
    let mut steps = vec![
        ChangeStep::SpindleOff,
        ChangeStep::Retract,
        ChangeStep::ToChangeHeight(change.change_height),
        ChangeStep::Pause(change_text(tool, change.probe.is_some())),
    ];
    if let Some(probe) = change.probe {
        steps.extend([
            ChangeStep::Probe {
                distance: probe.distance,
                feed: probe.feed,
            },
            ChangeStep::SetZ(probe.plate),
            ChangeStep::Retract,
            ChangeStep::Pause(REMOVE_CLIP.to_owned()),
        ]);
    }
    steps.extend([
        ChangeStep::SpindleOn(tool.speed),
        ChangeStep::Dwell(change.spin_up),
        ChangeStep::Retract,
    ]);
    steps
}
