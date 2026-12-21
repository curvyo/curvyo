//! The controller's stored points as the connector sees them: the keys, the table `$#` and `$G`
//! fill, and the pure functions on them (`specs/3q0n` slice 4c, ADR sznq).

mod go;
mod line;
mod text;

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::millimetres::Millimetres;

pub use go::{FALLBACK_FEED, GoError, GoTarget, Head, go_legs, lower_leg, lower_legs};
pub use line::{PointError, line};
pub use text::read_points;

/// A row of the points list that lives in the controller: a stored position, a work zero or the
/// temporary offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum PointKey {
    /// The first stored position (`G28.1`).
    G28,
    /// The second stored position (`G30.1`).
    G30,
    /// Work zero 1.
    G54,
    /// Work zero 2.
    G55,
    /// Work zero 3.
    G56,
    /// Work zero 4.
    G57,
    /// Work zero 5.
    G58,
    /// Work zero 6.
    G59,
    /// The temporary offset.
    G92,
}

impl PointKey {
    /// Every key, in the order of the table.
    pub const ALL: [PointKey; 9] = [
        Self::G28,
        Self::G30,
        Self::G54,
        Self::G55,
        Self::G56,
        Self::G57,
        Self::G58,
        Self::G59,
        Self::G92,
    ];

    /// The G-code word, `G54`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::G28 => "G28",
            Self::G30 => "G30",
            Self::G54 => "G54",
            Self::G55 => "G55",
            Self::G56 => "G56",
            Self::G57 => "G57",
            Self::G58 => "G58",
            Self::G59 => "G59",
            Self::G92 => "G92",
        }
    }

    /// The `P` number of a work system (`G54` is 1), `None` for the other keys.
    #[must_use]
    pub const fn system(self) -> Option<u8> {
        match self {
            Self::G54 => Some(1),
            Self::G55 => Some(2),
            Self::G56 => Some(3),
            Self::G57 => Some(4),
            Self::G58 => Some(5),
            Self::G59 => Some(6),
            _ => None,
        }
    }

    /// The work system with `P` number `n`.
    #[must_use]
    pub fn of_system(n: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.system() == Some(n))
    }
}

/// A word that is no point key.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not G28, G30, G54 to G59 or G92")]
pub struct UnknownPoint(pub String);

impl FromStr for PointKey {
    type Err = UnknownPoint;

    fn from_str(text: &str) -> Result<Self, UnknownPoint> {
        let upper = text.trim().to_ascii_uppercase();
        Self::ALL
            .into_iter()
            .find(|k| k.name() == upper)
            .ok_or_else(|| UnknownPoint(text.to_owned()))
    }
}

impl TryFrom<String> for PointKey {
    type Error = UnknownPoint;

    fn try_from(text: String) -> Result<Self, UnknownPoint> {
        text.parse()
    }
}

impl From<PointKey> for String {
    fn from(key: PointKey) -> Self {
        key.name().to_owned()
    }
}

impl fmt::Display for PointKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Which axes a Set here writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxesPick {
    /// X.
    pub x: bool,
    /// Y.
    pub y: bool,
    /// Z.
    pub z: bool,
}

impl AxesPick {
    /// Every axis.
    pub const ALL: Self = Self {
        x: true,
        y: true,
        z: true,
    };
    /// X and Y (Zero X Y).
    pub const XY: Self = Self {
        x: true,
        y: true,
        z: false,
    };
    /// Z alone (Zero Z).
    pub const Z: Self = Self {
        x: false,
        y: false,
        z: true,
    };

    /// Whether no axis is picked.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        !(self.x || self.y || self.z)
    }
}

/// What a write on a point row does.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum PointSet {
    /// The head's place becomes the row's value: `0` on the picked axes (a stored position takes
    /// the head's machine position whole).
    Here {
        /// The picked axes.
        axes: AxesPick,
    },
    /// The head's place becomes these work coordinates (a work zero or the temporary offset).
    Values {
        /// The X coordinate, when written.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        x: Option<Millimetres>,
        /// The Y coordinate, when written.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        y: Option<Millimetres>,
        /// The Z coordinate, when written.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        z: Option<Millimetres>,
    },
    /// The same values as `Values` for the system the client takes for the active one (the
    /// probe's Apply): the connector reads `$G` first and writes nothing when another system is
    /// active.
    ActiveValues {
        /// The X coordinate, when written.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        x: Option<Millimetres>,
        /// The Y coordinate, when written.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        y: Option<Millimetres>,
        /// The Z coordinate, when written.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        z: Option<Millimetres>,
    },
    /// Makes a work system the active one.
    Activate,
    /// Clears the temporary offset.
    Clear,
}

/// What `$#` and `$G` answered: an unanswered row is absent, never guessed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PointsTable {
    /// The offsets and stored positions in machine millimetres; an axis the controller did not
    /// print is `None`.
    #[serde(default)]
    pub offsets: BTreeMap<PointKey, [Option<Millimetres>; 3]>,
    /// The active work system, from `$G`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<PointKey>,
    /// The tool length offset, from `$#`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tlo: Option<Millimetres>,
    /// Whether homing is enabled (`$22`), from the connector's cached table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homing: Option<bool>,
}

impl PointsTable {
    /// The row's three values when the controller answered all of them.
    #[must_use]
    pub fn row(&self, key: PointKey) -> Option<[f64; 3]> {
        let [x, y, z] = self.offsets.get(&key)?;
        Some([x.as_ref()?.0, y.as_ref()?.0, z.as_ref()?.0])
    }
}
