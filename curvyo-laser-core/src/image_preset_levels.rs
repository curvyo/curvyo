//! The Levels step a preset derives and the Levels Stretch points (ADR 0073 §5; `specs/0135`
//! criteria 5, 31 to 37): percentile clipping and the Gamma aimed at a target grey.

use curvyo_image_core::{Histogram, levels_table};

use crate::image_adjust_fields::ManualStep;
use crate::image_preset::{round_half_up, to_u8};

/// What a preset's Levels Gamma aims at.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Target {
    /// Gamma 1.00.
    None,
    /// The median lands at this percentage, from Gentle to Strong.
    Median(i64, i64),
    /// The Otsu level lands at 50 %.
    Otsu,
}

/// The Black and White point of the Levels **Stretch** button (`specs/0135` criterion 5): the
/// 0.5 % and 99.5 % percentiles of `histogram`, as a preset clips them.
#[must_use]
pub fn stretch_points(histogram: &Histogram) -> (u8, u8) {
    clip_points(histogram, STRETCH_CLIP_TENTHS)
}

/// The share Stretch clips at each end, in tenths of a percent.
const STRETCH_CLIP_TENTHS: i64 = 5;

/// Black at percentile `clip_tenths` and White at `100 % − clip`, each rounded to whole percent,
/// in range and at least 2 apart.
fn clip_points(histogram: &Histogram, clip_tenths: i64) -> (u8, u8) {
    let clip = u16::try_from(clip_tenths.clamp(0, 500)).unwrap_or(0);
    let to_pct = |g: u8| round_half_up(100 * i64::from(g), 255);
    let black = to_pct(histogram.percentile(clip)).clamp(0, 98);
    let white = to_pct(histogram.percentile(1000 - clip)).clamp(black + 2, 100);
    let black = black.min(white - 2);
    (to_u8(black), to_u8(white))
}

/// The Levels step of a preset: Black at percentile `clip` (tenths of a percent) and White at
/// `100 % − clip`, each rounded to whole percent; Gamma `ln(m′) / ln(t)` for the grey `m′` the
/// target grey becomes after the stretch, rounded to hundredths and clamped to 0.10 to 4.00,
/// 1.00 when `m′` lies within one grey of black or white (ADR 0073 §5).
pub(crate) fn levels_step(
    histogram: &Histogram,
    clip_tenths: i64,
    target: Target,
    v: &dyn Fn(i64, i64) -> i64,
) -> ManualStep {
    let (black, white) = clip_points(histogram, clip_tenths);
    let aim = match target {
        Target::None => None,
        Target::Median(t0, t100) => Some((histogram.median(), v(t0, t100))),
        Target::Otsu => Some((histogram.otsu(), 50)),
    };
    let gamma_centi = aim.map_or(100, |(grey, target_pct)| {
        let stretched = levels_table(black, white, 100)[usize::from(grey)];
        gamma_for(stretched, target_pct)
    });
    ManualStep::Levels {
        black_pct: black,
        white_pct: white,
        gamma_centi,
    }
}

/// `round(100 · ln(m / 255) / ln(t / 100))` clamped to 10 to 400 (`libm::log`); 100 when `m`
/// lies within one grey of 0 or 255 or the target is not inside 0 to 100 %.
pub(crate) fn gamma_for(m: u8, target_pct: i64) -> u16 {
    if m <= 1 || m >= 254 || !(1..100).contains(&target_pct) {
        return 100;
    }
    #[allow(clippy::cast_precision_loss)]
    // invariant: a small whole number, exact in f64.
    let t = target_pct as f64 / 100.0;
    let gamma = libm::log(f64::from(m) / 255.0) / libm::log(t);
    let centi = (gamma * 100.0 + 0.5).floor();
    // invariant: clamped into 10..=400 before the cast.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let centi = centi.clamp(10.0, 400.0) as u16;
    centi
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_image_core::{Analysis, GreyPlane};

    #[test]
    fn stretch_takes_the_half_percent_ends_and_keeps_two_apart() {
        // A ramp of 1,024 pixels: 0.5 % is grey 1 (0 %), 99.5 % is grey 254 (100 %).
        let ramp = GreyPlane {
            width: 256,
            height: 4,
            grey: (0..1024_u32)
                .map(|i| u8::try_from(i % 256).unwrap())
                .collect(),
        };
        assert_eq!(
            stretch_points(&Analysis::of_plane(&ramp).histogram),
            (0, 100)
        );
        let flat = GreyPlane {
            width: 4,
            height: 4,
            grey: vec![128; 16],
        };
        assert_eq!(
            stretch_points(&Analysis::of_plane(&flat).histogram),
            (50, 52),
            "a flat picture: Black 50 %, White 2 above"
        );
    }
}
