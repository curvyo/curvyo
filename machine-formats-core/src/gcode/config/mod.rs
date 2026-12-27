//! The machine config the connector translates canonical jobs with (`specs/bkdk-canonical-machine-interface`
//! S1b-C1, ADR x7wr), as pure serde data of one optional section per job mode.

mod changer;
mod coord;
mod key;
mod laser;
mod lines;
mod outputs;
mod setup;
mod spindle;

use serde::{Deserialize, Serialize};

pub use changer::{Changer, ChangerPath, Drawbar, DrawbarWord, Pocket, Sensor};
pub use coord::{Coord, WorkXy, Xy};
pub use laser::{AirChoice, AirFlow, AirOutput, HookId, LaserSection};
pub use outputs::{
    MAX_OUTPUTS, OutputEntry, OutputKind, OutputName, OutputNo, OutputTarget, PinNo,
};
pub use setup::{ChangeDescription, Measure};
pub use spindle::{PauseProbe, SpindleSection};

/// The newest format this version reads and writes.
pub const FORMAT_NEWEST: u32 = 2;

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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    outputs: Vec<outputs::StoredEntry>,
}

impl TryFrom<Stored> for MachineConfig {
    /// The sentence that names the format or the dotted path of the rule that is broken.
    type Error = String;

    fn try_from(stored: Stored) -> Result<Self, String> {
        check_format(stored.format).map_err(|e| e.to_string())?;
        let air = stored.laser.as_ref().map(|l| &l.air);
        let outputs = outputs::read_list(&stored.outputs, air.unwrap_or(&AirChoice::None))?;
        Ok(Self {
            spindle: stored.spindle,
            laser: stored.laser,
            outputs,
        })
    }
}

impl From<MachineConfig> for Stored {
    fn from(config: MachineConfig) -> Self {
        Self {
            format: config.format(),
            outputs: outputs::to_stored(&config.outputs),
            spindle: config.spindle,
            laser: config.laser,
        }
    }
}

/// The machine config. A caller reads [`ConfigHeader`] first, so a newer file is refused as newer
/// and not for a field this version does not know. A job is translated with the section of its mode; a missing section means
/// the kind's defaults. It holds no laser maximum, no "home first" and
/// no peck re-entry; the output map is `outputs` (format 2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Stored", into = "Stored")]
pub struct MachineConfig {
    /// The mill's section.
    pub spindle: Option<SpindleSection>,
    /// The laser's section.
    pub laser: Option<LaserSection>,
    /// The machine's logical outputs (format 2), at most [`MAX_OUTPUTS`].
    pub outputs: Vec<OutputEntry>,
}

impl MachineConfig {
    /// The format this config is written at: the lowest that holds its content. Format 2 holds
    /// the `outputs` list and the air choice `Output`; everything else is format 1.
    #[must_use]
    pub fn format(&self) -> u32 {
        let air_output = matches!(
            self.laser.as_ref().map(|l| &l.air),
            Some(AirChoice::Output { .. })
        );
        if self.outputs.is_empty() && !air_output {
            1
        } else {
            2
        }
    }
}
