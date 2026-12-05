//! WCAG contrast of two colours and the grey level a colour has in the decoder test's bitmap, both
//! from the relative luminance (WCAG 2.x), computed with `libm` so a bitmap is the same bytes
//! native and in wasm.

use curvyo_document_core::Color;

/// The linear light of an 8-bit sRGB channel.
fn linear(value: u8) -> f64 {
    let c = f64::from(value) / 255.0;
    if c <= 0.039_28 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

/// The relative luminance of an sRGB colour, 0 to 1.
#[must_use]
pub fn luminance(colour: Color) -> f64 {
    0.2126 * linear(colour.r) + 0.7152 * linear(colour.g) + 0.0722 * linear(colour.b)
}

/// The WCAG contrast ratio of two colours, 1 to 21.
#[must_use]
pub fn contrast_ratio(a: Color, b: Color) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The grey level of `colour` in the bitmap: its luminance written as the 8-bit sRGB-encoded value,
/// rounded half up.
#[must_use]
pub fn grey_of(colour: Color) -> u8 {
    let y = luminance(colour).clamp(0.0, 1.0);
    let encoded = if y <= 0.003_130_8 {
        12.92 * y
    } else {
        1.055 * libm::pow(y, 1.0 / 2.4) - 0.055
    };
    // invariant: `encoded` is in `0..=1`, so the rounded product is in `0..=255`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let grey = (encoded.clamp(0.0, 1.0) * 255.0 + 0.5).floor() as u8;
    grey
}
