//! The tool changer of the spindle section (`specs/3q0n` slice 9, ADR qyhc), in the fields of the
//! profile record's `changer`.

use serde::{Deserialize, Serialize};

use super::coord::{Coord, Xy};
use crate::units::{DrawbarDwellS, ProbeFeedMmMin, SpinDownS};

/// Who runs the change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangerPath {
    /// Curvyo writes the moves.
    Written,
    /// The controller's own changer runs `T<n> M6`.
    ControllerMacro,
}

/// The output that opens the drawbar; `M9` closes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawbarWord {
    /// `M7`: mist.
    M7,
    /// `M8`: flood.
    M8,
}

impl DrawbarWord {
    /// The controller's word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::M7 => "M7",
            Self::M8 => "M8",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawbar_words_are_mist_and_flood() {
        assert_eq!(DrawbarWord::M7.word(), "M7");
        assert_eq!(DrawbarWord::M8.word(), "M8");
    }
}

/// One magazine pocket: the tool it holds and where the head picks it up.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pocket {
    /// The T number of the tool that lives here.
    pub tool: u32,
    /// The pocket's machine X and Y.
    pub at_mm: Xy,
    /// The machine Z at which the drawbar lets go of or takes the tool.
    pub pick_z_mm: Coord,
}

/// The drawbar.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drawbar {
    /// The word that opens it.
    pub word: DrawbarWord,
    /// The dwell after each drawbar word.
    pub dwell_s: DrawbarDwellS,
}

/// The fixed tool length sensor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sensor {
    /// Where it is, machine X and Y.
    pub at_mm: Xy,
    /// The machine Z of its top.
    pub top_z_mm: Coord,
}

/// The changer of a machine (the profile's `ChangerSetup`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changer {
    /// Who runs the change.
    pub path: ChangerPath,
    /// The magazine, one row per pocket.
    pub pockets: Vec<Pocket>,
    /// The drawbar.
    pub drawbar: Drawbar,
    /// The length sensor.
    pub sensor: Sensor,
    /// The machine Z every XY move of the change is made at.
    pub safe_z_mm: Coord,
    /// The dwell after `M5` before anything moves.
    pub spin_down_s: SpinDownS,
    /// The probe's feed.
    pub probe_feed_mm_min: ProbeFeedMmMin,
    /// How far down the probe goes at most.
    pub max_probe_travel_mm: Coord,
    /// Waypoints at the safe Z between the pockets and the sensor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub route_mm: Vec<Xy>,
}
