//! Photo's Levels, Local contrast and Sharpen by Strength in two linear pieces (`specs/0135`
//! criteria 31, 32; `specs/cb8k` criterion 40, Frage y9kv).

use curvyo_image_core::Analysis;

use crate::image_adjust_fields::{ManualStep, StepKind};
use crate::image_preset::{round_half_up, to_u8, to_u16, to_u32};
use crate::image_preset_levels::{Target, levels_step};

/// The Gamma Levels may reach above Strength 50 when Strength 50 lies below it, in hundredths:
/// the strong end lifts a mid or dark picture at most this far, so dark hair stays dark.
const GAMMA_CAP: u16 = 85;

/// Photo's Levels, Local contrast and Sharpen at Strength `s`: the `0135` numbers from 0 to 50,
/// then on to the strong-detail end at 100 (tuned on the customer portraits,
/// `tests/fixtures/portraits/`). Levels clips 1.1 to 0.3 % and aims the median at 46 to 78 %, its
/// Gamma held at or below the larger of Strength 50's and [`GAMMA_CAP`]; Local contrast Radius
/// 100 to 50 x the Interval at Amount 50 % (mid-scale clarity); Sharpen Amount 120 to 250 %,
/// Threshold 0 to 2 % (flat areas keep their grain).
pub(crate) fn photo_steps(s: i64, analysis: &Analysis, interval_um: u32) -> [ManualStep; 3] {
    let w = |v0: i64, v50: i64, v100: i64| {
        if s <= 50 {
            v0 + round_half_up((v50 - v0) * s, 50)
        } else {
            v50 + round_half_up((v100 - v50) * (s - 50), 50)
        }
    };
    let um = |kind: StepKind, factor: i64| {
        let spec = kind.fields()[0];
        to_u32(spec.clamped(factor * i64::from(interval_um)))
    };
    let levels = |clip: i64, target: i64| {
        levels_step(
            &analysis.histogram,
            clip,
            Target::Median(target, target),
            &|t, _| t,
        )
    };
    let mut tone = levels(w(2, 11, 3), w(50, 46, 78));
    if s > 50
        && let ManualStep::Levels {
            gamma_centi: at_50, ..
        } = levels(11, 46)
        && let ManualStep::Levels { gamma_centi, .. } = &mut tone
    {
        *gamma_centi = (*gamma_centi).min(at_50.max(GAMMA_CAP));
    }
    [
        tone,
        ManualStep::LocalContrast {
            radius_um: um(StepKind::LocalContrast, w(100, 100, 50)),
            amount_pct: to_u16(w(10, 50, 50)),
        },
        ManualStep::Sharpen {
            radius_um: um(StepKind::Sharpen, 1),
            amount_pct: to_u16(w(40, 120, 250)),
            threshold_pct: to_u8(w(0, 0, 2)),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_image_core::GreyPlane;

    /// A ramp of 1,024 pixels with `extra` more pixels of grey `at`.
    fn analysis(extra: usize, at: u8) -> Analysis {
        let mut grey: Vec<u8> = (0..1024_u32)
            .map(|i| u8::try_from(i % 256).unwrap())
            .collect();
        grey.extend(std::iter::repeat_n(at, extra));
        let width = u32::try_from(grey.len()).unwrap();
        Analysis::of_plane(&GreyPlane {
            width,
            height: 1,
            grey,
        })
    }

    fn gamma(steps: &[ManualStep; 3]) -> u16 {
        match steps[0] {
            ManualStep::Levels { gamma_centi, .. } => gamma_centi,
            _ => unreachable!(),
        }
    }

    #[test]
    fn strength_runs_in_two_pieces() {
        let a = analysis(0, 0);
        let sharpen = |s| match photo_steps(s, &a, 100)[2] {
            ManualStep::Sharpen { amount_pct, .. } => amount_pct,
            _ => unreachable!(),
        };
        assert_eq!(sharpen(0), 40);
        assert_eq!(sharpen(33), 93, "40 + round(52.8), as 0135");
        assert_eq!(sharpen(50), 120);
        assert_eq!(sharpen(75), 185, "120 + round(65)");
        assert_eq!(sharpen(100), 250);
        let radius = |s| match photo_steps(s, &a, 100)[1] {
            ManualStep::LocalContrast { radius_um, .. } => radius_um,
            _ => unreachable!(),
        };
        assert_eq!(
            (radius(50), radius(75), radius(100)),
            (10_000, 7_500, 5_000)
        );
    }

    #[test]
    fn the_strong_end_lifts_a_mid_picture_only_to_the_cap() {
        // A ramp: median 127; at 50 ln(0.498) / ln(0.46) = 0.90 (above the cap, so it holds);
        // at 100 the target 78 % would ask 2.81.
        let a = analysis(0, 0);
        let at_50 = gamma(&photo_steps(50, &a, 100));
        assert!((89..=91).contains(&at_50), "{at_50}");
        assert_eq!(gamma(&photo_steps(100, &a, 100)), at_50);
        assert!(gamma(&photo_steps(75, &a, 100)) <= at_50);
        // A mid picture (median 165): Strength 50 darkens a little, the strong end lifts it, but
        // only to the cap.
        let mid = analysis(4_000, 165);
        let (g50, g100) = (
            gamma(&photo_steps(50, &mid, 100)),
            gamma(&photo_steps(100, &mid, 100)),
        );
        assert!(g50 < GAMMA_CAP && g100 == GAMMA_CAP, "{g50} {g100}");
    }
}
