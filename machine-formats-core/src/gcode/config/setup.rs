//! The tool-change description of the spindle section: scenarios A to D with their positions
//! (`specs/3q0n` slice 7, ADR 5r7c), in the fields of the profile record's `change_setup`.

use serde::{Deserialize, Serialize};

use super::coord::{Coord, WorkXy, Xy};
use crate::units::{PlateMm, ProbeFeedMmMin, SpinDownS};

/// How the new tool's length is learned (the scenarios A to D).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Measure {
    /// Not at all: the operator zeroes Z (scenario A).
    None,
    /// A touch plate of known thickness at a machine position (scenario B).
    Plate {
        /// Where the plate lies, machine X and Y.
        at_mm: Xy,
        /// Its thickness.
        thickness_mm: PlateMm,
    },
    /// A fixed tool length sensor at a machine position (scenario C).
    Sensor {
        /// Where the sensor is, machine X and Y.
        at_mm: Xy,
        /// The machine Z of its top.
        top_z_mm: Coord,
    },
    /// A plate on the stock's top (scenario D); `at_mm` `None` is the stock's centre.
    PlateOnStock {
        /// The touch point in work X and Y.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at_mm: Option<WorkXy>,
        /// The plate's thickness.
        thickness_mm: PlateMm,
    },
}

/// How a tool is changed on this machine, in machine coordinates (the profile's `ChangeSetup`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeDescription {
    /// The machine Z every XY move to the change, plate or sensor position is made at.
    pub safe_z_mm: Coord,
    /// Where the head stops for the change; absent stops where Z has retracted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_at_mm: Option<Xy>,
    /// The dwell after `M5` before anything moves.
    pub spin_down_s: SpinDownS,
    /// How the length is learned.
    pub measure: Measure,
    /// The probe's feed.
    pub probe_feed_mm_min: ProbeFeedMmMin,
    /// How far down a probe goes at most.
    pub max_probe_travel_mm: Coord,
    /// Waypoints at the safe Z between the change position and the plate or sensor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub route_mm: Vec<Xy>,
}
