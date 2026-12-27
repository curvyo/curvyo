//! A thread colour as 0xRRGGBB.

/// A thread colour as 0xRRGGBB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ThreadColour(u32);

impl ThreadColour {
    /// The colour of `r`, `g`, `b`.
    #[must_use]
    pub fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
    }

    /// The colour a "#RRGGBB" text names.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.strip_prefix('#')?;
        (hex.len() == 6)
            .then(|| u32::from_str_radix(hex, 16).ok())
            .flatten()
            .map(Self)
    }

    /// "#RRGGBB".
    #[must_use]
    pub fn hex(self) -> String {
        format!("#{:06X}", self.0)
    }

    /// The red, green and blue bytes.
    #[must_use]
    pub fn channels(self) -> (u8, u8, u8) {
        let byte = |shift: u32| u8::try_from((self.0 >> shift) & 0xFF).unwrap_or(u8::MAX);
        (byte(16), byte(8), byte(0))
    }
}
