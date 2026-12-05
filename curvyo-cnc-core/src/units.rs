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
    /// The spindle's spin-up dwell after a tool change in seconds, 0 to 30 (criterion 75),
    /// rounded to milliseconds.
    SpinUpS,
    0.0,
    30.0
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

/// A Pocket's step-over in percent of the tool diameter, 10 to 90 (criterion 36).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct StepOverPct(f64);

impl StepOverPct {
    /// The smallest value.
    pub const MIN: f64 = 10.0;
    /// The largest value.
    pub const MAX: f64 = 90.0;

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

    /// The step in mm on a tool of `diameter`.
    #[must_use]
    pub fn of(self, diameter: ToolDiameter) -> f64 {
        diameter.get() * self.0 / 100.0
    }
}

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
