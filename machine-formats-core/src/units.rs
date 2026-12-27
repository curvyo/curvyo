//! The units the machine writers read: ranged CNC newtypes, plain wrappers and the micrometre grid.

/// A length or position in millimetres. No range: a foreign program may say any number.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Mm(pub f64);

/// A time in seconds, as a dwell. No range: a foreign `G4` may say any number.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Seconds(pub f64);

/// A feed in whole millimetres per minute, written as an integer `F`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MmPerMin(pub u32);

/// A length in whole micrometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Length(pub i64);

/// A laser power in whole per mille of the machine's maximum (tenths of a percent).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PerMille(pub u16);

/// Micrometres per millimetre: the grid the pass depths are counted on.
const UM: f64 = 1_000.0;

/// `value` in mm on the written micrometre grid (3 decimals), half away from zero.
pub(crate) fn micrometres(value: f64) -> i64 {
    // invariant: machine coordinates in µm are far below 2^53
    #[allow(clippy::cast_possible_truncation)]
    let um = (value * UM).round() as i64;
    um
}

/// `um` micrometres in millimetres.
#[must_use]
pub fn mm_of_um(um: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)] // invariant: coordinates are far below 2^53 µm
    let mm = um as f64 / UM;
    mm
}

/// A length in mm known to lie within `[min, max]`, rounded to whole micrometres.
fn within(mm: f64, min: f64, max: f64) -> Option<f64> {
    (mm.is_finite() && mm >= min - 1e-9 && mm <= max + 1e-9).then(|| (mm * UM).round() / UM)
}

macro_rules! mm_unit {
    ($(#[$doc:meta])* $name:ident, $min:expr, $max:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
        pub struct $name(f64);

        impl $name {
            /// The smallest value.
            pub const MIN: f64 = $min;
            /// The largest value.
            pub const MAX: f64 = $max;

            /// `mm` when it lies within the range, rounded to whole micrometres.
            #[must_use]
            pub fn new(mm: f64) -> Option<Self> {
                within(mm, Self::MIN, Self::MAX).map(Self)
            }

            /// The value.
            #[must_use]
            pub const fn get(self) -> f64 {
                self.0
            }

            /// The value in whole micrometres.
            #[must_use]
            #[allow(clippy::cast_possible_truncation)] // invariant: within the range, far below i64
            pub fn um(self) -> i64 {
                (self.0 * UM).round() as i64
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_f64(self.0)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let mm = <f64 as serde::Deserialize>::deserialize(deserializer)?;
                Self::new(mm).ok_or_else(|| {
                    serde::de::Error::custom(format!(
                        "{mm} is outside {} to {}",
                        Self::MIN,
                        Self::MAX
                    ))
                })
            }
        }
    };
}

mm_unit!(
    /// A cut depth below the top of the material in mm, 0.1 up to the Z travel (criterion 5).
    Depth,
    0.1,
    1_000.0
);

mm_unit!(
    /// A Drill's peck in mm: 0 for one plunge, else 0.1 up to the operation's depth
    /// (criterion 37); the operation checks the upper end and the gap between 0 and 0.1.
    Peck,
    0.0,
    1_000.0
);

mm_unit!(
    /// A feed or a rapid rate in mm/min, 1 to 50 000.
    FeedMmMin,
    1.0,
    50_000.0
);

mm_unit!(
    /// The probe plate's thickness in mm, 0 to 50 (criterion 76).
    PlateMm,
    0.0,
    50.0
);

mm_unit!(
    /// The probe's feed in mm/min, 10 to 500 (criterion 76).
    ProbeFeedMmMin,
    10.0,
    500.0
);

mm_unit!(
    /// The spindle's spin-down dwell after `M5` before the head moves in seconds, 0 to 30
    /// (`specs/3q0n` S7-C2), rounded to milliseconds.
    SpinDownS,
    0.0,
    30.0
);

mm_unit!(
    /// The spindle's spin-up dwell after a tool change in seconds, 0 to 30 (criterion 75),
    /// rounded to milliseconds.
    SpinUpS,
    0.0,
    30.0
);

mm_unit!(
    /// The work Z above Z0 at which the head waits for the dialect's own change in mm, 0.5 to
    /// 1 000 (the profile's smallest safe height to its largest Z travel), rounded to
    /// micrometres (ADR x7wr decision 9).
    ChangeHeightMm,
    0.5,
    1_000.0
);

mm_unit!(
    /// How far the manual pause's probe moves down at most in mm, 1 to 1 000 (criterion 76: from
    /// 1 mm to the Z travel, which is at most 1 000 mm).
    ProbeDistance,
    1.0,
    1_000.0
);

mm_unit!(
    /// The dwell after a drawbar word (`M7`, `M8` or `M9`) in seconds, 0 to 10 (`specs/3q0n` S9-C1),
    /// rounded to milliseconds.
    DrawbarDwellS,
    0.0,
    10.0
);

/// A spindle speed in whole revolutions per minute, 0 to 100 000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rpm(u32);

impl Rpm {
    /// The largest value.
    pub const MAX: u32 = 100_000;

    /// `n` when it is at most 100 000.
    #[must_use]
    pub fn new(n: u64) -> Option<Self> {
        u32::try_from(n).ok().filter(|n| *n <= Self::MAX).map(Self)
    }

    /// The value.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_keep_their_ranges_and_round_to_micrometres() {
        assert_eq!(Depth::new(1.000_000_1).unwrap().get(), 1.0);
        assert_eq!(Depth::new(3.175).unwrap().um(), 3_175);
        assert!(Depth::new(0.09).is_none() && Depth::new(f64::NAN).is_none());
        assert!(Rpm::new(100_001).is_none());
    }

    #[test]
    fn the_micrometre_rule_rounds_half_away_from_zero() {
        assert_eq!(micrometres(0.0005), 1);
        assert_eq!(micrometres(-0.0005), -1);
        assert_eq!(mm_of_um(-1500), -1.5);
    }
}
