//! The machine config the connector translates canonical jobs with (`specs/bkdk-canonical-machine-interface`
//! S1b-C1, ADR x7wr), as pure serde data of one optional section per job mode.

mod changer;
mod coord;
mod key;
mod laser;
mod lines;
mod setup;
mod spindle;

use serde::{Deserialize, Serialize};

pub use changer::{Changer, ChangerPath, Drawbar, DrawbarWord, Pocket, Sensor};
pub use coord::{Coord, WorkXy, Xy};
pub use laser::{AirChoice, AirFlow, AirOutput, HookId, LaserSection};
pub use setup::{ChangeDescription, Measure};
pub use spindle::{PauseProbe, SpindleSection};

/// The newest format this version reads and writes.
pub const FORMAT_NEWEST: u32 = 1;

/// Why a config's format is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FormatError {
    /// A format above the newest this version reads.
    #[error("format: {found} was written by a newer version (this one reads 1 to {FORMAT_NEWEST})")]
    Newer {
        /// The number the file holds.
        found: u32,
    },
    /// Format 0, which no version wrote.
    #[error("format: 0 is no format (this one reads 1 to {FORMAT_NEWEST})")]
    Zero,
}

/// `format` as one this version reads.
///
/// # Errors
/// [`FormatError::Newer`] above [`FORMAT_NEWEST`], [`FormatError::Zero`] for 0.
pub const fn check_format(format: u32) -> Result<(), FormatError> {
    match format {
        0 => Err(FormatError::Zero),
        1..=FORMAT_NEWEST => Ok(()),
        found => Err(FormatError::Newer { found }),
    }
}

/// The format number alone, read from a config of any format: the caller checks it before it
/// reads the rest, so a newer file is refused as newer and not for a field it does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct ConfigHeader {
    /// The file's format number.
    pub format: u32,
}

impl ConfigHeader {
    /// Whether this version reads the file's format.
    ///
    /// # Errors
    /// As [`check_format`].
    pub const fn check(self) -> Result<(), FormatError> {
        check_format(self.format)
    }
}

/// The stored form: the `format` number beside the sections. Unknown fields are refused by name.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stored {
    format: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    spindle: Option<SpindleSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    laser: Option<LaserSection>,
}

impl TryFrom<Stored> for MachineConfig {
    type Error = FormatError;

    fn try_from(stored: Stored) -> Result<Self, FormatError> {
        check_format(stored.format)?;
        Ok(Self {
            spindle: stored.spindle,
            laser: stored.laser,
        })
    }
}

impl From<MachineConfig> for Stored {
    fn from(config: MachineConfig) -> Self {
        Self {
            format: config.format(),
            spindle: config.spindle,
            laser: config.laser,
        }
    }
}

/// The machine config. A caller reads [`ConfigHeader`] first, so a newer file is refused as newer
/// and not for a field this version does not know. A job is translated with the section of its mode; a missing section means
/// the kind's defaults. It holds no laser maximum, no output map (format 2), no "home first" and
/// no peck re-entry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Stored", into = "Stored")]
pub struct MachineConfig {
    /// The mill's section.
    pub spindle: Option<SpindleSection>,
    /// The laser's section.
    pub laser: Option<LaserSection>,
}

impl MachineConfig {
    /// The format this config is written at: the lowest that holds its content. Format 1 holds
    /// everything there is today; a later format's fields raise it.
    #[must_use]
    pub const fn format(&self) -> u32 {
        1
    }
}
