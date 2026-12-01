//! The option numbers of a plotter operation (`specs/0159-cutting-plotter` criteria 33 to 35,
//! `adrs.md` PL13): lengths in hundredths of a millimetre with their keys, ranges and defaults.

/// The `op_options` key of Perforate's Cut length.
pub const KEY_CUT_LENGTH: &str = "cut_length_mm";
/// The `op_options` key of Perforate's Gap length.
pub const KEY_GAP_LENGTH: &str = "gap_length_mm";
/// The `op_options` key of the Blade offset (Cut and Perforate).
pub const KEY_BLADE_OFFSET: &str = "blade_offset_mm";
/// The `op_options` key of the Overcut (Cut).
pub const KEY_OVERCUT: &str = "overcut_mm";

/// A length of a path option in whole hundredths of a millimetre (two decimals, criterion 33).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Hundredths(u32);

impl Hundredths {
    /// Zero.
    pub const ZERO: Self = Self(0);

    /// `n` hundredths of a millimetre.
    #[must_use]
    pub const fn new(n: u32) -> Self {
        Self(n)
    }

    /// The whole hundredths.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The length in mm.
    #[must_use]
    pub fn mm(self) -> f64 {
        f64::from(self.0) / 100.0
    }

    /// The length in µm.
    #[must_use]
    pub fn um(self) -> f64 {
        f64::from(self.0) * 10.0
    }

    /// `mm` to two decimals, `None` for a value that is not finite or below zero.
    pub(crate) fn of_mm(mm: f64) -> Option<Self> {
        let n = (mm * 100.0).round();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: `as` saturates; the value is used only once checked within the range
        let whole = n as u32;
        (mm.is_finite() && (0.0..=f64::from(u32::MAX)).contains(&n)).then_some(Self(whole))
    }
}

/// One option number: its key, its range in hundredths, its default and its field word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionRange {
    /// The `op_options` key.
    pub key: &'static str,
    /// The field's word in its message ("Cut length").
    pub word: &'static str,
    /// The lowest value.
    pub min: Hundredths,
    /// The highest value.
    pub max: Hundredths,
    /// The default.
    pub default: Hundredths,
}

impl OptionRange {
    /// `value` when it is within the range.
    #[must_use]
    pub fn check(self, value: Hundredths) -> Option<Hundredths> {
        (self.min..=self.max).contains(&value).then_some(value)
    }

    /// The field message: "Cut length is 0.20 to 50.00 mm." (`ux-notes.md` 19.4).
    #[must_use]
    pub fn message(self) -> String {
        format!(
            "{} is {:.2} to {:.2} mm.",
            self.word,
            self.min.mm(),
            self.max.mm()
        )
    }
}

/// Perforate's Cut length: 0.2 to 50 mm, default 2 mm (criterion 33, Proposal).
pub const CUT_LENGTH: OptionRange = OptionRange {
    key: KEY_CUT_LENGTH,
    word: "Cut length",
    min: Hundredths(20),
    max: Hundredths(5_000),
    default: Hundredths(200),
};
/// Perforate's Gap length: 0.2 to 50 mm, default 1 mm (criterion 33, Proposal).
pub const GAP_LENGTH: OptionRange = OptionRange {
    key: KEY_GAP_LENGTH,
    word: "Gap length",
    min: Hundredths(20),
    max: Hundredths(5_000),
    default: Hundredths(100),
};
/// The Blade offset: 0 to 2 mm, default 0 (criterion 34).
pub const BLADE_OFFSET: OptionRange = OptionRange {
    key: KEY_BLADE_OFFSET,
    word: "Blade offset",
    min: Hundredths(0),
    max: Hundredths(200),
    default: Hundredths(0),
};
/// The Overcut: 0 to 5 mm, default 0 (criterion 35).
pub const OVERCUT: OptionRange = OptionRange {
    key: KEY_OVERCUT,
    word: "Overcut",
    min: Hundredths(0),
    max: Hundredths(500),
    default: Hundredths(0),
};
