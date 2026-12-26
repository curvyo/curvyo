//! The unit newtypes of CNC milling (`specs/0161-cnc-output` `adrs.md` CN1): every value a
//! number with its unit and its allowed range.

/// One micrometre in mm: the grid the pass depths are counted on.
const UM: f64 = 1_000.0;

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
    /// An end mill's diameter in mm, 0.1 to 25 (UX 11).
    ToolDiameter,
    0.1,
    25.0
);
mm_unit!(
    /// A cut depth below the top of the material in mm, 0.1 up to the Z travel (criterion 5).
    Depth,
    0.1,
    1_000.0
);
mm_unit!(
    /// The depth of one pass in mm, 0.1 to 25 (criterion 8).
    StepDown,
    0.1,
    25.0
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
    /// An axis acceleration in mm/s², 1 to 10 000.
    AccelMmS2,
    1.0,
    10_000.0
);

mm_unit!(
    /// A tab's width in mm, 1 to 50: the bridge left in the material along the outline
    /// (criterion 49).
    TabWidth,
    1.0,
    50.0
);
mm_unit!(
    /// A tab's height above the bottom in mm, 0.1 up to the operation's depth (criterion 49);
    /// the operation checks the upper end.
    TabHeight,
    0.1,
    1_000.0
);
mm_unit!(
    /// A V-bit's tip diameter in mm, 0 to 1 (criterion 48).
    TipMm,
    0.0,
    1.0
);

mm_unit!(
    /// What a Pocket leaves on its walls and floor in mm, 0 to 1 (criteria 137, 138).
    LeaveMm,
    0.0,
    1.0
);
mm_unit!(
    /// A Chamfer's width in mm, 0.1 to 12.5: the widest a bit of 25 mm and a sharp tip takes.
    ChamferWidth,
    0.1,
    12.5
);
mm_unit!(
    /// A Pocket's signed offset of its area in mm, -50 to 50 (criterion 147).
    PocketOffset,
    -50.0,
    50.0
);
mm_unit!(
    /// A V-bit's cutting length in mm, 0.1 to 100: how deep its flute cuts (criterion 132).
    CuttingLength,
    0.1,
    100.0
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

/// A V-bit's included angle in whole degrees, 20 to 150 (criterion 48).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AngleDeg(u8);

impl AngleDeg {
    /// The smallest value.
    pub const MIN: u8 = 20;
    /// The largest value.
    pub const MAX: u8 = 150;

    /// `deg` when it is a whole number of degrees from 20 to 150.
    #[must_use]
    pub fn new(deg: f64) -> Option<Self> {
        let whole = deg.round();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: checked to lie within 20 to 150 first
        ((deg - whole).abs() < 1e-9
            && (f64::from(Self::MIN)..=f64::from(Self::MAX)).contains(&whole))
        .then_some(Self(whole as u8))
    }

    /// The value.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// The tangent of half the angle.
    #[must_use]
    pub fn half_tan(self) -> f64 {
        (f64::from(self.0).to_radians() / 2.0).tan()
    }
}

/// The number of automatic tabs per path, 0 to 20 (criterion 49).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TabCount(u8);

impl TabCount {
    /// The largest value.
    pub const MAX: u8 = 20;

    /// `n` when it is 0 to 20.
    #[must_use]
    pub fn new(n: u64) -> Option<Self> {
        u8::try_from(n).ok().filter(|n| *n <= Self::MAX).map(Self)
    }

    /// The value.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

macro_rules! pct_unit {
    ($(#[$doc:meta])* $name:ident, $min:expr, $max:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
        pub struct $name(f64);

        impl $name {
            /// The smallest value.
            pub const MIN: f64 = $min;
            /// The largest value.
            pub const MAX: f64 = $max;

            /// `pct` when it lies within the range, rounded to 0.1 %.
            #[must_use]
            pub fn new(pct: f64) -> Option<Self> {
                (pct.is_finite() && (Self::MIN - 1e-9..=Self::MAX + 1e-9).contains(&pct))
                    .then(|| Self((pct * 10.0).round() / 10.0))
            }

            /// The value.
            #[must_use]
            pub const fn get(self) -> f64 {
                self.0
            }

            /// The share in mm of a tool of `diameter`.
            #[must_use]
            pub fn of(self, diameter: ToolDiameter) -> f64 {
                diameter.get() * self.0 / 100.0
            }
        }
    };
}

pct_unit!(
    /// A Pocket's step-over in percent of the tool diameter, 10 to 90 (criterion 36).
    StepOverPct,
    10.0,
    90.0
);
pct_unit!(
    /// An Adaptive Pocket's engagement in percent of the tool diameter, 5 to 50 (criterion 137).
    EngagementPct,
    5.0,
    50.0
);
pct_unit!(
    /// A Plunge Pocket's grid spacing in percent of the tool diameter, 50 to 100 (criterion 138).
    SpacingPct,
    50.0,
    100.0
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

/// The number of flutes of an end mill, 1 to 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Flutes(u8);

impl Flutes {
    /// `n` when it is 1 to 8.
    #[must_use]
    pub fn new(n: u64) -> Option<Self> {
        u8::try_from(n)
            .ok()
            .filter(|n| (1..=8).contains(n))
            .map(Self)
    }

    /// The value.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A cutting speed in whole metres per minute, 1 to 2 000 (CM2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CuttingSpeed(u16);

impl CuttingSpeed {
    /// The smallest value.
    pub const MIN: u16 = 1;
    /// The largest value.
    pub const MAX: u16 = 2_000;

    /// `n` when it is 1 to 2 000.
    #[must_use]
    pub fn new(n: u64) -> Option<Self> {
        u16::try_from(n)
            .ok()
            .filter(|n| (Self::MIN..=Self::MAX).contains(n))
            .map(Self)
    }

    /// The value.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// A feed per tooth in whole micrometres per tooth and turn, 1 to 2 000 (0.001 to 2 mm,
/// `specs/hhhm-cnc-materials` criterion 1, `adrs.md` MR2); also called chip load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FeedPerTooth(u16);

impl FeedPerTooth {
    /// The smallest value in micrometres.
    pub const MIN: u16 = 1;
    /// The largest value in micrometres.
    pub const MAX: u16 = 2_000;

    /// `mm` when it is a whole number of micrometres (three decimals, within 1e-6 um of one)
    /// from 0.001 to 2.
    #[must_use]
    pub fn from_mm(mm: f64) -> Option<Self> {
        let um = mm * 1_000.0;
        let whole = um.round();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: checked to lie within 1 to 2 000 first
        ((um - whole).abs() < 1e-6
            && (f64::from(Self::MIN)..=f64::from(Self::MAX)).contains(&whole))
        .then_some(Self(whole as u16))
    }

    /// `um` when it lies within 1 to 2 000.
    #[must_use]
    pub fn from_um(um: u64) -> Option<Self> {
        u16::try_from(um)
            .ok()
            .filter(|n| (Self::MIN..=Self::MAX).contains(n))
            .map(Self)
    }

    /// The value in micrometres.
    #[must_use]
    pub const fn um(self) -> u16 {
        self.0
    }

    /// The value in nanometres.
    #[must_use]
    pub const fn nm(self) -> i64 {
        self.0 as i64 * 1_000
    }

    /// The value in mm.
    #[must_use]
    pub fn mm(self) -> f64 {
        f64::from(self.0) / 1_000.0
    }
}

/// A validated pair `min <= max` of one unit: the range a material holds (criterion 1). Two
/// concrete uses, `Span<CuttingSpeed>` and `Span<FeedPerTooth>`, justify the generic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span<T> {
    min: T,
    max: T,
}

impl<T: Copy + PartialOrd> Span<T> {
    /// The pair when `min` is at most `max`.
    #[must_use]
    pub fn new(min: T, max: T) -> Option<Self> {
        (min <= max).then_some(Self { min, max })
    }

    /// The lower end.
    #[must_use]
    pub const fn min(&self) -> T {
        self.min
    }

    /// The upper end.
    #[must_use]
    pub const fn max(&self) -> T {
        self.max
    }
}

/// The safe-range position: a whole percent from 0 to 100 (criterion 12). The slider moves in steps
/// of 5; a typed whole percent is kept as typed (UX D4, M7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SafeRange(u8);

impl SafeRange {
    /// A page's position until it is moved: 25 % (Frage 16j2 A).
    pub const DEFAULT: Self = Self(25);

    /// `n` when it is 0 to 100.
    #[must_use]
    pub fn new(n: u64) -> Option<Self> {
        u8::try_from(n).ok().filter(|n| *n <= 100).map(Self)
    }

    /// The position in percent.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl Default for SafeRange {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_keep_their_ranges_and_round_to_micrometres() {
        assert!(ToolDiameter::new(0.09).is_none());
        assert_eq!(ToolDiameter::new(3.175).unwrap().um(), 3_175);
        assert!(ToolDiameter::new(25.1).is_none());
        assert!(StepDown::new(f64::NAN).is_none());
        assert_eq!(Depth::new(1.000_000_1).unwrap().get(), 1.0);
        assert!(Rpm::new(100_001).is_none());
        assert!(Flutes::new(0).is_none());
        assert_eq!(Flutes::new(2).unwrap().get(), 2);
        assert!(StepOverPct::new(9.9).is_none() && StepOverPct::new(90.1).is_none());
        let d = ToolDiameter::new(3.175).unwrap();
        assert!((StepOverPct::new(40.0).unwrap().of(d) - 1.27).abs() < 1e-12);
        assert!(AngleDeg::new(19.0).is_none() && AngleDeg::new(90.5).is_none());
        assert!((AngleDeg::new(90.0).unwrap().half_tan() - 1.0).abs() < 1e-12);
        assert!(TabWidth::new(0.9).is_none() && TabCount::new(21).is_none());
        assert!(TipMm::new(1.01).is_none());
    }
}
