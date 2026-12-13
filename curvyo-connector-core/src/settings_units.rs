//! The units of the controller's settings as newtypes, and a read value as the typed value its
//! catalogue entry names (ADR fv64 decision 7).

use serde::{Deserialize, Serialize};

use crate::axis_values::Acceleration;
use crate::jog::Feed;
use crate::millimetres::Millimetres;

/// Steps per millimetre (`$100` to `$105`).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StepsPerMm(pub f64);

/// Spindle revolutions per minute, or the S value of the same scale (`$30`, `$31`).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rpm(pub f64);

/// Milliseconds (`$1`, `$26`).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Milliseconds(pub f64);

/// Microseconds (`$0`).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Microseconds(pub f64);

/// A bit per axis: bit 0 is X, bit 1 is Y, bit 2 is Z, then A, B, C (`$2`, `$3`, `$23`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AxisMask(pub u8);

impl AxisMask {
    /// Whether axis `index` (0 for X) is set.
    #[must_use]
    pub fn has(self, index: u8) -> bool {
        index < 8 && self.0 & (1 << index) != 0
    }

    /// The mask with axis `index` set or cleared.
    #[must_use]
    pub fn with(self, index: u8, on: bool) -> Self {
        if index >= 8 {
            return self;
        }
        Self(if on {
            self.0 | (1 << index)
        } else {
            self.0 & !(1 << index)
        })
    }
}

/// A value of a setting with its unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingValue {
    /// Millimetres a minute.
    Feed(Feed),
    /// Millimetres per second squared.
    Acceleration(Acceleration),
    /// Millimetres.
    Millimetres(Millimetres),
    /// Steps per millimetre.
    StepsPerMm(StepsPerMm),
    /// Spindle speed.
    Rpm(Rpm),
    /// Milliseconds.
    Milliseconds(Milliseconds),
    /// Microseconds.
    Microseconds(Microseconds),
    /// A switch.
    Switch(bool),
    /// An axis mask.
    Mask(AxisMask),
    /// A number with no unit.
    Plain(f64),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mask_sets_and_clears_one_axis() {
        let m = AxisMask(0).with(0, true).with(2, true);
        assert_eq!(m, AxisMask(5));
        assert!(m.has(0) && !m.has(1) && m.has(2));
        assert_eq!(m.with(0, false), AxisMask(4));
        assert_eq!(m.with(9, true), m, "no such axis");
    }
}
