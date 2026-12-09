//! CMYK values of a colour (`specs/0022-color-management` criteria 86 to 89, ADR p9z7): the plain
//! formula without a profile, and the maker's own CMYK output profile (ICC) when one is loaded.
//! Bytes in, values out, no I/O. Relative colorimetric, without black point compensation (ADR p9z7
//! decision 3); a colour outside the profile's gamut is mapped by the profile's own `B2A` table.

use std::sync::Arc;

use curvyo_document_core::Color;
use moxcms::{
    ColorProfile, DataColorSpace, Layout, ProfileText, RenderingIntent, TransformExecutor,
    TransformOptions,
};

/// A value in `[0, 1]` as an 8-bit channel, rounded.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to 0..=255 first
pub(crate) fn unit_byte(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The most bytes of a profile that is read (criterion 87).
pub const MAX_CMYK_PROFILE_BYTES: usize = 8 * 1024 * 1024;

/// Why a file is not taken as the CMYK profile; the display text is the line the panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CmykProfileError {
    /// More than [`MAX_CMYK_PROFILE_BYTES`].
    #[error("File is too large.")]
    TooLarge,
    /// Damaged, or not a CMYK output profile with both directions.
    #[error("Not a CMYK profile.")]
    NotCmyk,
}

type Executor = Arc<dyn TransformExecutor<f64> + Send + Sync>;

/// A loaded CMYK output profile with its two transforms.
#[derive(Clone)]
pub struct CmykProfile {
    name: String,
    to_cmyk: Executor,
    to_rgb: Executor,
}

impl std::fmt::Debug for CmykProfile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CmykProfile")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

fn description(profile: &ColorProfile) -> Option<String> {
    let text = match profile.description.as_ref()? {
        ProfileText::PlainString(text) => text.clone(),
        ProfileText::Localizable(list) => list.first()?.value.clone(),
        ProfileText::Description(d) => {
            if d.unicode_string.is_empty() {
                d.ascii_string.clone()
            } else {
                d.unicode_string.clone()
            }
        }
    };
    let text = text.trim_matches(|c: char| c.is_control() || c.is_whitespace());
    (!text.is_empty()).then(|| text.to_owned())
}

impl CmykProfile {
    /// Reads `bytes`, taken from the file `file_name` (the name shown when the profile has no
    /// description).
    ///
    /// # Errors
    /// [`CmykProfileError::TooLarge`] before anything is parsed, else
    /// [`CmykProfileError::NotCmyk`] for damage, another data colour space or a missing direction.
    pub fn read(bytes: &[u8], file_name: &str) -> Result<Self, CmykProfileError> {
        if bytes.len() > MAX_CMYK_PROFILE_BYTES {
            return Err(CmykProfileError::TooLarge);
        }
        let profile = ColorProfile::new_from_slice(bytes).map_err(|_| CmykProfileError::NotCmyk)?;
        if profile.color_space != DataColorSpace::Cmyk
            || profile.lut_a_to_b_colorimetric.is_none()
            || profile.lut_b_to_a_colorimetric.is_none()
        {
            return Err(CmykProfileError::NotCmyk);
        }
        let srgb = ColorProfile::new_srgb();
        let options = TransformOptions {
            rendering_intent: RenderingIntent::RelativeColorimetric,
            ..TransformOptions::default()
        };
        let to_cmyk = srgb
            .create_transform_f64(Layout::Rgb, &profile, Layout::Rgba, options)
            .map_err(|_| CmykProfileError::NotCmyk)?;
        let to_rgb = profile
            .create_transform_f64(Layout::Rgba, &srgb, Layout::Rgb, options)
            .map_err(|_| CmykProfileError::NotCmyk)?;
        let name = description(&profile).unwrap_or_else(|| file_name.to_owned());
        Ok(Self {
            name,
            to_cmyk,
            to_rgb,
        })
    }

    /// The profile's name: its description, else the file name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// C, M, Y, K in `[0, 1]` of `color` through the profile.
    #[must_use]
    pub fn cmyk_of(&self, color: Color) -> [f64; 4] {
        let rgb = [color.r, color.g, color.b].map(|v| f64::from(v) / 255.0);
        let mut out = [0.0; 4];
        if self.to_cmyk.transform(&rgb, &mut out).is_err() {
            return plain_cmyk(color);
        }
        out.map(|v| v.clamp(0.0, 1.0))
    }

    /// The colour of C, M, Y, K (each `[0, 1]`) through the profile, rounded to 8 bits per channel.
    #[must_use]
    pub fn rgb_of(&self, cmyk: [f64; 4]) -> Color {
        let cmyk = cmyk.map(|v| v.clamp(0.0, 1.0));
        let mut out = [0.0; 3];
        if self.to_rgb.transform(&cmyk, &mut out).is_err() {
            return plain_rgb(cmyk);
        }
        let byte = unit_byte;
        Color {
            r: byte(out[0]),
            g: byte(out[1]),
            b: byte(out[2]),
        }
    }

    /// The sRGB values of C, M, Y, K through the profile, neither rounded nor clamped, so a test can
    /// tell a colour inside the gamut from one the table clips; `None` when the transform fails.
    #[doc(hidden)]
    #[must_use]
    pub fn rgb_unclamped(&self, cmyk: [f64; 4]) -> Option<[f64; 3]> {
        let mut out = [0.0; 3];
        self.to_rgb.transform(&cmyk, &mut out).ok()?;
        Some(out)
    }
}

/// The plain formula, no profile (criterion 86): `K = 1 - max(R, G, B)`, C, M, Y from what is left.
#[must_use]
pub fn plain_cmyk(color: Color) -> [f64; 4] {
    let [r, g, b] = [color.r, color.g, color.b].map(|v| f64::from(v) / 255.0);
    let k = 1.0 - r.max(g).max(b);
    if k >= 1.0 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let ink = |v: f64| (1.0 - v - k) / (1.0 - k);
    [ink(r), ink(g), ink(b), k]
}

/// The colour of C, M, Y, K (each `[0, 1]`) by the plain formula, rounded to 8 bits.
#[must_use]
pub fn plain_rgb(cmyk: [f64; 4]) -> Color {
    let [c, m, y, k] = cmyk.map(|v| v.clamp(0.0, 1.0));
    let byte = |ink: f64| unit_byte((1.0 - ink) * (1.0 - k));
    Color {
        r: byte(c),
        g: byte(m),
        b: byte(y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plain_formula_round_trips_every_sampled_colour() {
        for r in (0..=255u8).step_by(17) {
            for g in (0..=255u8).step_by(17) {
                for b in (0..=255u8).step_by(17) {
                    let c = Color { r, g, b };
                    assert_eq!(plain_rgb(plain_cmyk(c)), c);
                }
            }
        }
    }

    #[test]
    fn black_is_all_key_and_white_has_no_ink() {
        assert_eq!(plain_cmyk(Color { r: 0, g: 0, b: 0 }), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(
            plain_cmyk(Color {
                r: 255,
                g: 255,
                b: 255
            }),
            [0.0; 4]
        );
    }

    #[test]
    fn a_file_over_8_mib_is_refused_before_it_is_read_and_junk_is_not_cmyk() {
        let big = vec![0u8; MAX_CMYK_PROFILE_BYTES + 1];
        assert_eq!(
            CmykProfile::read(&big, "x.icc").unwrap_err(),
            CmykProfileError::TooLarge
        );
        assert_eq!(
            CmykProfile::read(b"junk", "x.icc").unwrap_err(),
            CmykProfileError::NotCmyk
        );
        assert_eq!(CmykProfileError::TooLarge.to_string(), "File is too large.");
        assert_eq!(CmykProfileError::NotCmyk.to_string(), "Not a CMYK profile.");
    }
}
