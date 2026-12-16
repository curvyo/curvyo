//! The plain number types the moved tool-change code reads (spike: stand-ins for the CNC crate's units).

/// A length in mm.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Length(f64);

impl Length {
    /// From mm.
    #[must_use]
    pub const fn from_mm(mm: f64) -> Self {
        Self(mm)
    }

    /// In mm.
    #[must_use]
    pub const fn as_mm(self) -> f64 {
        self.0
    }
}

macro_rules! number {
    ($($name:ident: $doc:literal),* $(,)?) => {$(
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
        pub struct $name(pub f64);

        impl $name {
            /// The value, `None` unless finite.
            #[must_use]
            pub fn new(v: f64) -> Option<Self> {
                v.is_finite().then_some(Self(v))
            }

            /// The value.
            #[must_use]
            pub const fn get(self) -> f64 {
                self.0
            }
        }
    )*};
}

number! {
    SpinDownS: "A spin-down dwell in seconds.",
    SpinUpS: "A spin-up dwell in seconds.",
    PlateMm: "A plate thickness in mm.",
    ProbeFeedMmMin: "A probe feed in mm/min.",
    DrawbarDwellS: "A drawbar dwell in seconds.",
}
