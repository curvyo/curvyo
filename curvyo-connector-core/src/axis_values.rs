//! Values of the controller's three axes as `$$` reports them, each left out when the
//! controller did not report that axis (`specs/0174` J13).

use serde::{Deserialize, Serialize};

/// An acceleration in millimetres per second squared (GRBL `$120` to `$122`). The protocol
/// carries it as a plain JSON number.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Acceleration(pub f64);

/// A value per axis; an axis the controller did not report is absent, never zero.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AxisValues<T> {
    /// X (`$110`, `$120`).
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub x: Option<T>,
    /// Y (`$111`, `$121`).
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub y: Option<T>,
    /// Z (`$112`, `$122`).
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub z: Option<T>,
}

const fn none<T>() -> Option<T> {
    None
}

impl<T> AxisValues<T> {
    /// The axes, `None` when the controller reported none of them.
    #[must_use]
    pub fn of(x: Option<T>, y: Option<T>, z: Option<T>) -> Option<Self> {
        (x.is_some() || y.is_some() || z.is_some()).then_some(Self { x, y, z })
    }
}
