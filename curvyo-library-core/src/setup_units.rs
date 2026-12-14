//! The units of the setup assistant's class table and the tolerance of its comparisons.

/// Two values closer than this are the same (the controller prints three decimals).
pub const TOLERANCE: f64 = 0.0005;

macro_rules! unit {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
        pub struct $name(pub f64);

        impl $name {
            /// The plain number.
            #[must_use]
            pub const fn get(self) -> f64 {
                self.0
            }
        }
    };
}

unit!(
    /// An optical power in watts.
    Watts
);
unit!(
    /// A rate in mm/min.
    RateMmMin
);
unit!(
    /// An acceleration in mm/s2.
    AccelMmS2
);
unit!(
    /// A junction deviation in mm.
    DeviationMm
);
unit!(
    /// A length in mm.
    LengthMm
);
unit!(
    /// Steps per mm of one axis (`$100` to `$102` on GRBL).
    StepsPerMm
);

/// Start, typical and cap of one setting in one class (S1): the assistant proposes `start`, a
/// test run may raise a value up to `cap`, never above it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triple<T> {
    /// What the assistant proposes: at most half of `typical`.
    pub start: T,
    /// What a well built machine of the class does.
    pub typical: T,
    /// The highest value the assistant ever steps to.
    pub cap: T,
}

impl<T: Copy> Triple<T> {
    /// The three numbers of the triple, mapped.
    pub fn map<U>(self, f: impl Fn(T) -> U) -> Triple<U> {
        Triple {
            start: f(self.start),
            typical: f(self.typical),
            cap: f(self.cap),
        }
    }
}

/// A plain number with a unit: what the table's tests and the assistant compare.
pub trait Number: Copy {
    /// The number.
    fn number(self) -> f64;
}

macro_rules! number {
    ($($name:ident),*) => {$(
        impl Number for $name {
            fn number(self) -> f64 {
                self.0
            }
        }
    )*};
}
number!(RateMmMin, AccelMmS2, DeviationMm, LengthMm, StepsPerMm);
