//! The spindle section: what a mill's jobs are translated with (ADR x7wr decision 1).

use serde::{Deserialize, Serialize};

use super::changer::Changer;
use super::key;
use super::lines;
use super::setup::ChangeDescription;
use crate::gcode::Dialect;
use crate::units::{PlateMm, ProbeDistance, ProbeFeedMmMin};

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

/// The section of a mill's jobs. Not in it: the work-Z Change height, the spin-up, the spindle
/// range, tools and materials, which stay the profile's.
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
        }
    }
}
