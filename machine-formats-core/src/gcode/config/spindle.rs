//! The spindle section: what a mill's jobs are translated with (ADR x7wr decision 1).

use serde::{Deserialize, Serialize};

use super::changer::Changer;
use super::key;
use super::lines;
use super::setup::ChangeDescription;
use crate::gcode::Dialect;
use crate::gcode::{DEFAULT_CHANGE_HEIGHT_MM, DEFAULT_SPIN_UP_S};
use crate::units::{ChangeHeightMm, PlateMm, ProbeDistance, ProbeFeedMmMin, SpinUpS};

/// The manual pause's probe fields (`specs/0161-cnc-output` criterion 76): whether each change
/// re-zeroes Z on a plate, the plate, the feed and the distance. The defaults are the profile's.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PauseProbe {
    /// Whether each change probes.
    pub on: bool,
    /// The plate's thickness.
    pub plate_mm: PlateMm,
    /// The probe's feed.
    pub feed_mm_min: ProbeFeedMmMin,
    /// How far the probe moves down at most.
    pub distance_mm: ProbeDistance,
}

impl Default for PauseProbe {
    /// Probe off, plate 10 mm, feed 50 mm/min, distance 25 mm.
    fn default() -> Self {
        // invariant: the defaults lie within the ranges of their units
        Self {
            on: false,
            plate_mm: PlateMm::new(10.0).unwrap_or_else(|| unreachable!()),
            feed_mm_min: ProbeFeedMmMin::new(50.0).unwrap_or_else(|| unreachable!()),
            distance_mm: ProbeDistance::new(25.0).unwrap_or_else(|| unreachable!()),
        }
    }
}

/// The default change height, 30 mm (ADR x7wr decision 9).
fn default_change_height() -> ChangeHeightMm {
    // invariant: the default lies within the unit's range
    ChangeHeightMm::new(DEFAULT_CHANGE_HEIGHT_MM).unwrap_or_else(|| unreachable!())
}

/// The default spin-up, 3 s.
fn default_spin_up() -> SpinUpS {
    // invariant: the default lies within the unit's range
    SpinUpS::new(DEFAULT_SPIN_UP_S).unwrap_or_else(|| unreachable!())
}

// serde's `skip_serializing_if` passes a reference
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_change_height(value: &ChangeHeightMm) -> bool {
    *value == default_change_height()
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_default_spin_up(value: &SpinUpS) -> bool {
    *value == default_spin_up()
}

/// The section of a mill's jobs. Not in it: the spindle range, tools and materials, which stay the
/// profile's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpindleSection {
    /// The dialect, a `mill-*` key.
    #[serde(with = "key::mill")]
    pub dialect: Dialect,
    /// The header lines of a CNC job, as typed.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "lines::spindle_header"
    )]
    pub header: Vec<String>,
    /// The footer lines of a CNC job, as typed.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "lines::spindle_footer"
    )]
    pub footer: Vec<String>,
    /// The tool-change description (scenarios A to D); absent writes the dialect's own change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<ChangeDescription>,
    /// The manual pause's probe fields; always written, so the canonical form holds them.
    #[serde(default)]
    pub probe: PauseProbe,
    /// The tool changer; absent writes as before it existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changer: Option<Changer>,
    /// The work Z above Z0 at which the head waits for the dialect's own (manual) change; the
    /// writer holds it at the program's safe height or above. Written only when not 30 mm.
    #[serde(
        default = "default_change_height",
        skip_serializing_if = "is_default_change_height"
    )]
    pub change_height_mm: ChangeHeightMm,
    /// The dwell after the spindle starts again at a change, in every change kind that writes
    /// one. Written only when not 3 s.
    #[serde(
        default = "default_spin_up",
        skip_serializing_if = "is_default_spin_up"
    )]
    pub spin_up_s: SpinUpS,
}

impl SpindleSection {
    /// A section of `dialect` with the kind's defaults: no lines, no description, no changer.
    #[must_use]
    pub fn new(dialect: Dialect) -> Self {
        Self {
            dialect,
            header: Vec::new(),
            footer: Vec::new(),
            change: None,
            probe: PauseProbe::default(),
            changer: None,
            change_height_mm: default_change_height(),
            spin_up_s: default_spin_up(),
        }
    }
}
