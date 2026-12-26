//! The steps of the dialect's own tool change (`specs/0161-cnc-output` criteria 75 and 76,
//! `adrs.md` CN26, CN27): the profile's change and probe values and the steps built from them,
//! which the manual writer turns into words.

use super::program::{ChangeNumbers, JobTool, Mm};
use crate::units::{PlateMm, ProbeFeedMmMin, Rpm, SpinUpS};

/// The default Change height above Z = 0 in mm (`specs/0161` criterion 75): what a canonical job
/// is written with, raised to the safe height; the profile's own value is job data.
pub const DEFAULT_CHANGE_HEIGHT_MM: f64 = 30.0;
/// The default Spin-up in seconds, written the same way.
pub const DEFAULT_SPIN_UP_S: f64 = 3.0;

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
        feed: ProbeFeedMmMin,
    },
    /// The touched point becomes Z = the plate's top (`G10 L20 P0`).
    SetZ(PlateMm),
    /// The spindle starts at the new tool's speed.
    SpindleOn(Rpm),
    /// The spin-up dwell.
    Dwell(SpinUpS),
}

/// The comment of the change to tool `number` (`T<n>`) named `name`: "Tool change: T2 Drill 3 mm",
/// with ". Fit the probe clip." when it probes (criteria 75, 76).
#[must_use]
pub fn change_text(number: usize, name: &str, probe: bool) -> String {
    let text = format!("Tool change: T{number} {name}")
        .trim_end()
        .to_owned();
    if probe {
        format!("{text}. Fit the probe clip.")
    } else {
        text
    }
}

/// The steps of the change to tool `number` `tool` with the profile's `change` values.
#[must_use]
pub fn change_steps(change: &ChangeNumbers, number: usize, tool: &JobTool) -> Vec<ChangeStep> {
    let mut steps = vec![
        ChangeStep::SpindleOff,
        ChangeStep::Retract,
        ChangeStep::ToChangeHeight(change.change_height),
        ChangeStep::Pause(change_text(number, &tool.name, change.probe)),
    ];
    if change.probe {
        steps.extend([
            ChangeStep::Probe {
                distance: change.probe_distance,
                feed: change.probe_feed,
            },
            ChangeStep::SetZ(change.plate),
            ChangeStep::Retract,
            ChangeStep::Pause(REMOVE_CLIP.to_owned()),
        ]);
    }
    steps.extend([
        ChangeStep::SpindleOn(tool.rpm),
        ChangeStep::Dwell(change.spin_up),
        ChangeStep::Retract,
    ]);
    steps
}
