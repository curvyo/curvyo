//! One swatch of the colour block: a colour with its alpha as four exact bytes
//! (`specs/0022-color-management`, ADR 54aq decision 2).
//!
//! The history and the palettes store bytes, not an `Opacity` float, so "equal in all four
//! bytes" (criteria 8 and 17) is a byte comparison and a round trip never drifts.

use curvyo_document_core::{Color, Opacity};

/// A colour and its alpha byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Swatch {
    /// Red, green and blue.
    pub color: Color,
    /// The alpha byte, `FF` opaque.
    pub alpha: u8,
}

impl Swatch {
    /// The swatch of a stored stroke or fill colour: the alpha is `round(255 x opacity)`, as the
    /// hex field shows it.
    #[must_use]
    pub fn of(color: Color, opacity: Opacity) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let alpha = (opacity.get() * 255.0).round() as u8;
        Self { color, alpha }
    }

    /// The opacity applying this swatch stores: `alpha / 255`.
    #[must_use]
    pub fn opacity(self) -> Opacity {
        // `alpha / 255` is within 0..=1, a valid opacity.
        Opacity::new(f64::from(self.alpha) / 255.0).unwrap_or(Opacity::OPAQUE)
    }

    /// `#RRGGBBAA`, upper case.
    #[must_use]
    pub fn hex(self) -> String {
        format!(
            "#{:02X}{:02X}{:02X}{:02X}",
            self.color.r, self.color.g, self.color.b, self.alpha
        )
    }

    /// Reads `#` and exactly 8 hex digits, either case; anything else is `None`.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        if digits.len() != 8 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
        Some(Self {
            color: Color {
                r: byte(0)?,
                g: byte(2)?,
                b: byte(4)?,
            },
            alpha: byte(6)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips_in_either_case() {
        let swatch = Swatch::from_hex("#2f6feeff").unwrap();
        assert_eq!(swatch.hex(), "#2F6FEEFF");
        assert_eq!(Swatch::from_hex(&swatch.hex()), Some(swatch));
    }

    #[test]
    fn only_eight_digits_with_a_hash_are_read() {
        for bad in [
            "",
            "#",
            "2F6FEEFF",
            "#2F6FEE",
            "#2F6FEEFFF",
            "#2F6FEEGG",
            "# 2F6FEEF",
        ] {
            assert_eq!(Swatch::from_hex(bad), None, "{bad}");
        }
    }

    #[test]
    fn every_alpha_byte_survives_the_opacity_float() {
        for alpha in 0..=255u8 {
            let swatch = Swatch {
                color: Color { r: 1, g: 2, b: 3 },
                alpha,
            };
            assert_eq!(Swatch::of(swatch.color, swatch.opacity()), swatch);
        }
    }
}
