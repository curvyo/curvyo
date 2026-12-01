//! One manual tool change (`specs/0161-cnc-output` criteria 75 and 76, `adrs.md` CN26, CN27): the
//! profile's change and probe values and the steps of a change built from them, which the GRBL
//! writer turns into words and the Toolpath view into its stops.

use curvyo_document_core::Length;

use crate::tools::Tool;
use crate::units::{PlateMm, ProbeFeedMmMin, Rpm, SpinUpS};

/// The default Change height above Z = 0 in mm (criterion 75).
pub const DEFAULT_CHANGE_HEIGHT_MM: f64 = 30.0;
/// The default Spin-up in seconds.
pub const DEFAULT_SPIN_UP_S: f64 = 3.0;
/// The default Plate thickness in mm (criterion 76).
pub const DEFAULT_PLATE_MM: f64 = 10.0;
/// The default Probe feed in mm/min.
pub const DEFAULT_PROBE_FEED: f64 = 50.0;
/// The default Probe distance in mm.
pub const DEFAULT_PROBE_DISTANCE_MM: f64 = 25.0;
/// The smallest Probe distance in mm.
pub const MIN_PROBE_DISTANCE_MM: f64 = 1.0;
/// The comment before the second pause of a probed change.
pub const REMOVE_CLIP: &str = "Remove the probe clip.";

/// A CNC profile's tool change and probe values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolChange {
    /// Where Z waits for the change, above Z = 0: from the safe height to the Z travel.
    pub change_height: Length,
    /// The dwell after the spindle starts again.
    pub spin_up: SpinUpS,
    /// Whether each change re-zeroes Z on a probe plate.
    pub probe: bool,
    /// The plate's thickness.
    pub plate: PlateMm,
    /// The probe's feed.
    pub probe_feed: ProbeFeedMmMin,
    /// How far the probe moves down at most: 1 mm to the Z travel.
    pub probe_distance: Length,
}

impl ToolChange {
    /// The defaults on a machine with `safe` height and `z_travel` (criterion 82): Probe off,
    /// Spin-up 3 s, Change height 30 mm and Probe distance 25 mm, each held within its range.
    #[must_use]
    pub fn default_for(safe: Length, z_travel: Length) -> Self {
        let z = z_travel.as_mm();
        // invariant: the defaults lie within the ranges of their units
        Self {
            change_height: Length::from_mm(DEFAULT_CHANGE_HEIGHT_MM.min(z).max(safe.as_mm())),
            spin_up: SpinUpS::new(DEFAULT_SPIN_UP_S).unwrap_or_else(|| unreachable!()),
            probe: false,
            plate: PlateMm::new(DEFAULT_PLATE_MM).unwrap_or_else(|| unreachable!()),
            probe_feed: ProbeFeedMmMin::new(DEFAULT_PROBE_FEED).unwrap_or_else(|| unreachable!()),
            probe_distance: Length::from_mm(
                DEFAULT_PROBE_DISTANCE_MM.min(z).max(MIN_PROBE_DISTANCE_MM),
            ),
        }
    }

    /// Whether the change height lies from `safe` to `z_travel` and the probe distance from
    /// 1 mm to `z_travel`.
    #[must_use]
    pub fn is_valid(&self, safe: Length, z_travel: Length) -> bool {
        let z = z_travel.as_mm() + 1e-9;
        let h = self.change_height.as_mm();
        let d = self.probe_distance.as_mm();
        h >= safe.as_mm() - 1e-9 && h <= z && (MIN_PROBE_DISTANCE_MM..=z).contains(&d)
    }

    /// The values held within the ranges `safe` and `z_travel` give: what a Z travel or safe
    /// height edit leaves.
    #[must_use]
    pub fn clamped(self, safe: Length, z_travel: Length) -> Self {
        let z = z_travel.as_mm();
        Self {
            change_height: Length::from_mm(self.change_height.as_mm().min(z).max(safe.as_mm())),
            probe_distance: Length::from_mm(
                self.probe_distance
                    .as_mm()
                    .min(z)
                    .max(MIN_PROBE_DISTANCE_MM),
            ),
            ..self
        }
    }
}

/// One step of a tool change, in the order the machine runs it.
#[derive(Debug, Clone, PartialEq)]
pub enum ChangeStep {
    /// The spindle stops (`M5`).
    SpindleOff,
    /// A rapid up to the safe height.
    Retract,
    /// A rapid in Z only up to the Change height.
    ToChangeHeight(Length),
    /// A pause with its comment (`M0`).
    Pause(String),
    /// A probe move down by the distance at the feed (`G38.2`).
    Probe {
        /// How far down at most.
        distance: Length,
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

/// The comment of the change to tool `number` (`T<n>`) `tool`: "Tool change: T2 Drill 3 mm",
/// with ". Fit the probe clip." when it probes (criteria 75, 76).
#[must_use]
pub fn change_text(number: usize, tool: &Tool, probe: bool) -> String {
    let text = format!("Tool change: T{number} {}", tool.name());
    if probe {
        format!("{text}. Fit the probe clip.")
    } else {
        text
    }
}

/// The steps of the change to tool `number` `tool` with the profile's `change` values.
#[must_use]
pub fn change_steps(change: &ToolChange, number: usize, tool: &Tool) -> Vec<ChangeStep> {
    let mut steps = vec![
        ChangeStep::SpindleOff,
        ChangeStep::Retract,
        ChangeStep::ToChangeHeight(change.change_height),
        ChangeStep::Pause(change_text(number, tool, change.probe)),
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

/// The stick-out information line of a job with `changes` tool changes without a probe
/// (criterion 76); `None` without a change.
#[must_use]
pub fn stick_out_text(changes: usize) -> Option<String> {
    match changes {
        0 => None,
        1 => Some("1 tool change without probe: tools need the same stick-out.".to_owned()),
        n => Some(format!(
            "{n} tool changes without probe: tools need the same stick-out."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tool_builtins::builtin_tool;

    #[test]
    fn the_defaults_hold_within_a_short_z_travel() {
        let c = ToolChange::default_for(Length::from_mm(5.0), Length::from_mm(60.0));
        assert_eq!(c.change_height.as_mm(), 30.0);
        assert_eq!(c.spin_up.get(), 3.0);
        assert!(!c.probe);
        let short = ToolChange::default_for(Length::from_mm(5.0), Length::from_mm(20.0));
        assert_eq!(short.change_height.as_mm(), 20.0);
        assert_eq!(short.probe_distance.as_mm(), 20.0);
        assert!(short.is_valid(Length::from_mm(5.0), Length::from_mm(20.0)));
        assert!(!c.is_valid(Length::from_mm(5.0), Length::from_mm(20.0)));
    }

    #[test]
    fn a_probed_change_pauses_twice() {
        let tool = builtin_tool("builtin-drill-3").unwrap();
        let mut c = ToolChange::default_for(Length::from_mm(5.0), Length::from_mm(60.0));
        let plain = change_steps(&c, 2, &tool);
        assert_eq!(
            plain
                .iter()
                .filter(|s| matches!(s, ChangeStep::Pause(_)))
                .count(),
            1
        );
        c.probe = true;
        let probed = change_steps(&c, 2, &tool);
        assert_eq!(
            probed
                .iter()
                .filter(|s| matches!(s, ChangeStep::Pause(_)))
                .count(),
            2
        );
        assert!(matches!(&probed[3], ChangeStep::Pause(t) if t.ends_with(". Fit the probe clip.")));
        assert_eq!(
            stick_out_text(2).unwrap(),
            "2 tool changes without probe: tools need the same stick-out."
        );
    }
}
