//! A finite mm value of the machine config, alone or as a machine or work X/Y pair.

use serde::{Deserialize, Serialize};

/// A finite value in mm: a machine Z, a work or machine coordinate, a travel. The range of each
/// field is the connector's check (`SetMachineConfig`), not the type's.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct Coord(f64);

impl Coord {
    /// `mm` when it is finite.
    #[must_use]
    pub fn new(mm: f64) -> Option<Self> {
        mm.is_finite().then_some(Self(mm))
    }

    /// The value in mm.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

impl TryFrom<f64> for Coord {
    type Error = String;

    fn try_from(mm: f64) -> Result<Self, String> {
        Self::new(mm).ok_or_else(|| format!("{mm} is not a finite number"))
    }
}

impl From<Coord> for f64 {
    fn from(c: Coord) -> Self {
        c.0
    }
}

/// A machine position in X and Y in mm, stored as `[x, y]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "[f64; 2]", into = "[f64; 2]")]
pub struct Xy {
    /// X in mm.
    pub x: Coord,
    /// Y in mm.
    pub y: Coord,
}

impl Xy {
    /// The position, `None` unless both numbers are finite.
    #[must_use]
    pub fn new(x: f64, y: f64) -> Option<Self> {
        Some(Self {
            x: Coord::new(x)?,
            y: Coord::new(y)?,
        })
    }
}

impl TryFrom<[f64; 2]> for Xy {
    type Error = String;

    fn try_from([x, y]: [f64; 2]) -> Result<Self, String> {
        Self::new(x, y).ok_or_else(|| format!("[{x}, {y}] is not a finite position"))
    }
}

impl From<Xy> for [f64; 2] {
    fn from(p: Xy) -> Self {
        [p.x.get(), p.y.get()]
    }
}

/// A work position in X and Y in mm, stored as `[x, y]`; its own type so a work position never
/// stands where a machine position is meant.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "[f64; 2]", into = "[f64; 2]")]
pub struct WorkXy {
    /// Work X in mm.
    pub x: Coord,
    /// Work Y in mm.
    pub y: Coord,
}

impl WorkXy {
    /// The position, `None` unless both numbers are finite.
    #[must_use]
    pub fn new(x: f64, y: f64) -> Option<Self> {
        Some(Self {
            x: Coord::new(x)?,
            y: Coord::new(y)?,
        })
    }
}

impl TryFrom<[f64; 2]> for WorkXy {
    type Error = String;

    fn try_from([x, y]: [f64; 2]) -> Result<Self, String> {
        Self::new(x, y).ok_or_else(|| format!("[{x}, {y}] is not a finite position"))
    }
}

impl From<WorkXy> for [f64; 2] {
    fn from(p: WorkXy) -> Self {
        [p.x.get(), p.y.get()]
    }
}
