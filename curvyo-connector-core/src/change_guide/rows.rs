//! The rows of the tool-change guide (`specs/3q0n` slice 7, S7-C11, ADR bnmk decision 1): a closed
//! list, and who does each one is a `match`, never a setting.

use serde::{Deserialize, Serialize};

/// Who does a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    /// The controller's report decides.
    Automatic,
    /// An owner confirms it.
    You,
}

/// One row of the guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Row {
    /// Automatic: Idle with every line answered.
    Stopped,
    /// Automatic: Z at the safe height.
    ZSafe,
    /// Automatic: at the change position.
    AtChangePosition,
    /// Automatic: `[PRB:...:1]`.
    ProbeTouched,
    /// Automatic: the work Z offset equals the contact less the plate.
    ZSet,
    /// Automatic: `[TLO:]` equals the offset sent.
    LengthStored,
    /// You: the spindle is off.
    SpindleOff,
    /// You: the motors are held.
    MotorsHeld,
    /// You: the tool is in.
    ToolIn,
    /// You: the probe clip is on the tool.
    ClipOn,
    /// You: the plate is in place.
    PlateInPlace,
    /// You: Z is set (scenario A).
    ZIsSet,
    /// You: Measure, the Resume of the change hold.
    Measure,
    /// You: the probe clip is off.
    ClipOff,
    /// You: Release, the Resume of the last hold.
    Release,
}

impl Row {
    /// Who does the row.
    #[must_use]
    pub const fn actor(self) -> Actor {
        match self {
            Self::Stopped
            | Self::ZSafe
            | Self::AtChangePosition
            | Self::ProbeTouched
            | Self::ZSet
            | Self::LengthStored => Actor::Automatic,
            Self::SpindleOff
            | Self::MotorsHeld
            | Self::ToolIn
            | Self::ClipOn
            | Self::PlateInPlace
            | Self::ZIsSet
            | Self::Measure
            | Self::ClipOff
            | Self::Release => Actor::You,
        }
    }

    /// Whether the row is the Resume of its hold (Measure or Release).
    #[must_use]
    pub const fn resumes(self) -> bool {
        matches!(self, Self::Measure | Self::Release)
    }

    /// The row's name in `admin.log` and in the app's string table.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::ZSafe => "z_safe",
            Self::AtChangePosition => "at_change_position",
            Self::ProbeTouched => "probe_touched",
            Self::ZSet => "z_set",
            Self::LengthStored => "length_stored",
            Self::SpindleOff => "spindle_off",
            Self::MotorsHeld => "motors_held",
            Self::ToolIn => "tool_in",
            Self::ClipOn => "clip_on",
            Self::PlateInPlace => "plate_in_place",
            Self::ZIsSet => "z_is_set",
            Self::Measure => "measure",
            Self::ClipOff => "clip_off",
            Self::Release => "release",
        }
    }
}
