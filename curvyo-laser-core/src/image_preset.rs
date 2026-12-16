//! The presets of a picture as data and their Strength mapping (ADR 0073 §5; `specs/0135`
//! criteria 25, 27, 31 to 38, 40, 41; `specs/cb8k` criteria 19, 24).

use curvyo_image_core::Analysis;

use crate::image_adjust_fields::{ManualStep, StepKind};
use crate::image_picture_kind::{PictureKind, is_coloured, picture_kind};
pub use crate::image_preset_levels::stretch_points;
use crate::image_preset_levels::{Target, levels_step};
use crate::operation_image_options::{Dither, ImageEdit};

/// The preset of a picture (criterion 25), in the strip's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Preset {
    /// Laser (auto): the preset of the detected kind of picture (`specs/cb8k` criterion 19).
    LaserAuto,
    /// Photo (detailed).
    Photo,
    /// Graphics (flat areas).
    Graphics,
    /// Black and white (hard edges).
    BlackWhite,
    /// Line art (outlines and handwriting).
    LineArt,
    /// Dot raster (round dots).
    DotRaster,
    /// Newspaper (retro screen).
    Newspaper,
    /// Expert: no preset, the manual stack.
    #[default]
    Expert,
}

impl Preset {
    /// The eight presets in the strip's order (`specs/cb8k` criterion 24): Laser (auto) first,
    /// Expert, then the two behind Expert.
    pub const ALL: [Self; 8] = [
        Self::LaserAuto,
        Self::Photo,
        Self::Graphics,
        Self::BlackWhite,
        Self::LineArt,
        Self::Expert,
        Self::DotRaster,
        Self::Newspaper,
    ];

    /// The stored value (ADR 0072 §1).
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::LaserAuto => "laser_auto",
            Self::Photo => "photo",
            Self::Graphics => "graphics",
            Self::BlackWhite => "black_white",
            Self::LineArt => "line_art",
            Self::DotRaster => "dot_raster",
            Self::Newspaper => "newspaper",
            Self::Expert => "expert",
        }
    }

    /// The preset of a stored value, `None` for a value this build does not know.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }

    /// The full name (accessible name and tooltip).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::LaserAuto => "Laser (auto)",
            Self::Photo => "Photo (detailed)",
            Self::Graphics => "Graphics (flat areas)",
            Self::BlackWhite => "Black and white (hard edges)",
            Self::LineArt => "Line art (outlines and handwriting)",
            Self::DotRaster => "Dot raster (round dots)",
            Self::Newspaper => "Newspaper (retro screen)",
            Self::Expert => "Expert",
        }
    }

    /// The cell's short text (`ux-notes.md` §3.2).
    #[must_use]
    pub const fn cell(self) -> &'static str {
        match self {
            Self::LaserAuto => "Laser (auto)",
            Self::Photo => "Photo",
            Self::Graphics => "Graphics",
            Self::BlackWhite => "Black and white",
            Self::LineArt => "Line art",
            Self::DotRaster => "Dot raster",
            Self::Newspaper => "Newspaper",
            Self::Expert => "Expert",
        }
    }

    /// The tooltip "`<full name> · Dither: <mode>`" (criterion 25).
    #[must_use]
    pub const fn tooltip(self) -> &'static str {
        match self {
            Self::LaserAuto => "Laser (auto) · Dither: by picture",
            Self::Photo => "Photo (detailed) · Dither: Jarvis",
            Self::Graphics => "Graphics (flat areas) · Dither: Ordered",
            Self::BlackWhite => "Black and white (hard edges) · Dither: Threshold 50 %",
            Self::LineArt => "Line art (outlines and handwriting) · Dither: Threshold 50 %",
            Self::DotRaster => "Dot raster (round dots) · Dither: Halftone",
            Self::Newspaper => "Newspaper (retro screen) · Dither: Lines",
            Self::Expert => "Expert · Dither unchanged",
        }
    }

    /// Whether the preset is behind Expert: its cell shows only while the Preset is Expert, Dot
    /// raster or Newspaper (`specs/cb8k` criterion 24).
    #[must_use]
    pub const fn behind_expert(self) -> bool {
        matches!(self, Self::DotRaster | Self::Newspaper)
    }

    /// The preset of a kind of picture (`specs/cb8k` criterion 19).
    #[must_use]
    pub const fn of_kind(kind: PictureKind) -> Self {
        match kind {
            PictureKind::Photo => Self::Photo,
            PictureKind::Graphics => Self::Graphics,
            PictureKind::BlackWhite => Self::BlackWhite,
            PictureKind::LineArt => Self::LineArt,
        }
    }

    /// The preset that runs for a picture with `analysis`: Laser (auto) becomes the preset of the
    /// detected kind (`specs/cb8k` criteria 18, 19, `adrs.md` L4); every other preset is itself.
    #[must_use]
    pub fn resolve(self, analysis: &Analysis) -> Self {
        match self {
            Self::LaserAuto => Self::of_kind(picture_kind(analysis)),
            other => other,
        }
    }

    /// The edits a pick folds into the picture's dither (criterion 27, ADR 0072 amendment A3): the
    /// Dither mode and that mode's fields, the screens' size as a multiple of `interval_um`
    /// (8 x for Dot raster, 12 x for Newspaper) clamped to 0.20 to 5.00 mm; none for Expert, and
    /// none for Laser (auto) unresolved: its pick writes those of [`Self::resolve`].
    #[must_use]
    pub fn dither_edits(self, interval_um: u32) -> Vec<ImageEdit> {
        let screen = |dither: Dither, k: u32| {
            let hundredths = (k * interval_um + 5) / 10;
            let hundredths = u16::try_from(hundredths.clamp(20, 500)).unwrap_or(500);
            vec![
                ImageEdit::Dither(dither),
                ImageEdit::ScreenSize(hundredths),
                ImageEdit::ScreenAngle(45),
            ]
        };
        match self {
            Self::Photo => vec![ImageEdit::Dither(Dither::Jarvis)],
            Self::Graphics => vec![ImageEdit::Dither(Dither::Ordered)],
            Self::BlackWhite | Self::LineArt => {
                vec![
                    ImageEdit::Dither(Dither::Threshold),
                    ImageEdit::Threshold(50),
                ]
            }
            Self::DotRaster => screen(Dither::Halftone, 8),
            Self::Newspaper => screen(Dither::LineScreen, 12),
            Self::Expert | Self::LaserAuto => Vec::new(),
        }
    }

    /// The derived steps of the preset at `strength` (0 to 100) for a picture with `analysis`
    /// evaluated at `interval_um`, in pipeline order and in stored units (so Make editable writes
    /// exactly what ran, criterion 29); empty for Expert (criterion 38). On a coloured picture
    /// Laser grey follows Denoise (`specs/cb8k` criterion 9). Laser (auto) derives exactly what
    /// the preset of the detected kind derives (criterion 19).
    #[must_use]
    pub fn derive(self, strength: u8, analysis: &Analysis, interval_um: u32) -> Vec<ManualStep> {
        let preset = self.resolve(analysis);
        let mut steps = preset.tone_steps(strength, analysis, interval_um);
        if let Some(laser) = preset.laser_grey(strength, analysis, interval_um) {
            let at = usize::from(steps.first().map(ManualStep::kind) == Some(StepKind::Denoise));
            steps.insert(at, laser);
        }
        steps
    }

    /// The Laser grey a preset derives on a coloured picture (`specs/cb8k` criterion 9,
    /// Proposal): Radius k x the Interval, Colour contrast from Gentle to Strong.
    fn laser_grey(self, strength: u8, analysis: &Analysis, interval_um: u32) -> Option<ManualStep> {
        let (factor, c0, c100) = match self {
            Self::Photo => (4, 30, 90),
            Self::Graphics | Self::BlackWhite => (2, 50, 100),
            Self::LineArt => (2, 40, 100),
            Self::DotRaster => (8, 30, 80),
            Self::Newspaper => (12, 20, 60),
            Self::Expert | Self::LaserAuto => return None,
        };
        if !is_coloured(analysis) {
            return None;
        }
        let s = i64::from(strength.min(100));
        let spec = StepKind::LaserGrey.fields()[0];
        Some(ManualStep::LaserGrey {
            radius_um: to_u32(spec.clamped(i64::from(factor * interval_um))),
            contrast_pct: to_u8(c0 + round_half_up((c100 - c0) * s, 100)),
        })
    }

    /// The tone steps of the preset without Laser grey (`specs/0135` criteria 31 to 38).
    fn tone_steps(self, strength: u8, analysis: &Analysis, interval_um: u32) -> Vec<ManualStep> {
        let s = i64::from(strength.min(100));
        let v = |v0: i64, v100: i64| v0 + round_half_up((v100 - v0) * s, 100);
        let k = |kind: StepKind, factor: u32, key: &str| {
            let spec = kind.fields().iter().find(|f| f.key == key).copied();
            spec.map_or(0, |spec| spec.clamped(i64::from(factor * interval_um)))
        };
        let denoise = |s0: i64, s100: i64, d0: i64, d100: i64| ManualStep::Denoise {
            strength_pct: to_u8(v(s0, s100)),
            detail_pct: to_u8(v(d0, d100)),
        };
        let levels = |clip0: i64, clip100: i64, target: Target| {
            levels_step(&analysis.histogram, v(clip0, clip100), target, &v)
        };
        let local = |factor: u32, a0: i64, a100: i64| ManualStep::LocalContrast {
            radius_um: to_u32(k(StepKind::LocalContrast, factor, "radius_um")),
            amount_pct: to_u16(v(a0, a100)),
        };
        let sharpen = |a0: i64, a100: i64, t0: i64, t100: i64| ManualStep::Sharpen {
            radius_um: to_u32(k(StepKind::Sharpen, 1, "radius_um")),
            amount_pct: to_u16(v(a0, a100)),
            threshold_pct: to_u8(v(t0, t100)),
        };
        match self {
            Self::Photo => {
                let mut steps = Vec::new();
                if analysis.noise_tenths > 30 {
                    steps.push(denoise(10, 40, 70, 50));
                }
                steps.extend(photo_steps(s, analysis, interval_um));
                steps
            }
            Self::Graphics => vec![
                denoise(20, 60, 90, 70),
                levels(0, 10, Target::None),
                sharpen(0, 100, 5, 10),
            ],
            Self::BlackWhite => vec![
                denoise(0, 30, 80, 60),
                levels(5, 30, Target::Otsu),
                sharpen(50, 200, 0, 0),
            ],
            Self::LineArt => vec![
                denoise(20, 40, 80, 60),
                levels(5, 20, Target::None),
                local(300, 0, 30),
                ManualStep::Contours {
                    width_um: to_u32(k(StepKind::Contours, 5, "width_um")),
                    sensitivity_pct: to_u8(v(60, 100)),
                },
                sharpen(0, 100, 0, 0),
            ],
            Self::DotRaster => vec![
                denoise(20, 40, 60, 60),
                levels(5, 20, Target::Median(50, 45)),
                local(100, 0, 50),
                sharpen(0, 80, 0, 0),
            ],
            Self::Newspaper => vec![
                denoise(30, 60, 50, 50),
                levels(20, 60, Target::Median(45, 38)),
            ],
            Self::Expert | Self::LaserAuto => Vec::new(),
        }
    }
}

/// Photo's Levels, Local contrast and Sharpen at Strength `s` (`specs/0135` criterion 32;
/// `specs/cb8k` slice 5, Frage y9kv): the `0135` numbers from Strength 0 to 50, then on to the
/// strong-detail end at 100 (customer portraits, `tests/fixtures/portraits/`): Levels clips 1.1 to
/// 0.3 % and aims the median at 46 to 78 % (shadows lifted), Local contrast Radius 100 to 30 x the
/// Interval and Amount 50 to 60 % (mid-scale clarity), Sharpen Amount 120 to 250 %, Threshold 0 to
/// 2 % (flat areas keep their grain).
fn photo_steps(s: i64, analysis: &Analysis, interval_um: u32) -> [ManualStep; 3] {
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
    let target = w(50, 46, 78);
    [
        levels_step(
            &analysis.histogram,
            w(2, 11, 3),
            Target::Median(target, target),
            &|t, _| t,
        ),
        ManualStep::LocalContrast {
            radius_um: um(StepKind::LocalContrast, w(100, 100, 30)),
            amount_pct: to_u16(w(10, 50, 60)),
        },
        ManualStep::Sharpen {
            radius_um: um(StepKind::Sharpen, 1),
            amount_pct: to_u16(w(40, 120, 250)),
            threshold_pct: to_u8(w(0, 0, 2)),
        },
    ]
}

/// `n / d` rounded half up (towards +infinity at a half), `d > 0`.
pub(crate) const fn round_half_up(n: i64, d: i64) -> i64 {
    (2 * n + d).div_euclid(2 * d)
}

pub(crate) fn to_u8(v: i64) -> u8 {
    u8::try_from(v.clamp(0, 255)).unwrap_or(u8::MAX)
}

fn to_u16(v: i64) -> u16 {
    u16::try_from(v.clamp(0, i64::from(u16::MAX))).unwrap_or(u16::MAX)
}

fn to_u32(v: i64) -> u32 {
    u32::try_from(v.clamp(0, i64::from(u32::MAX))).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_preset_levels::gamma_for;
    use curvyo_image_core::GreyPlane;
    use curvyo_image_core::Histogram;

    fn analysis(noise_tenths: u32) -> Analysis {
        let ramp = GreyPlane {
            width: 256,
            height: 4,
            grey: (0..1024_u32)
                .map(|i| u8::try_from(i % 256).unwrap())
                .collect(),
        };
        Analysis {
            noise_tenths,
            ..Analysis::of_plane(&ramp)
        }
    }

    #[test]
    fn keys_round_trip_and_expert_derives_nothing() {
        for p in Preset::ALL {
            assert_eq!(Preset::from_key(p.key()), Some(p));
            assert!(p.tooltip().starts_with(p.name()));
        }
        assert_eq!(Preset::Expert.derive(50, &analysis(0), 100), Vec::new());
        assert_eq!(Preset::Expert.dither_edits(100), Vec::new());
    }

    #[test]
    fn strength_moves_each_field_from_gentle_to_strong() {
        let a = analysis(0);
        let sharpen = |s| {
            Preset::Photo
                .derive(s, &a, 100)
                .into_iter()
                .find(|st| st.kind() == StepKind::Sharpen)
                .unwrap()
        };
        let amount = |st: ManualStep| match st {
            ManualStep::Sharpen { amount_pct, .. } => amount_pct,
            _ => unreachable!(),
        };
        assert_eq!(amount(sharpen(0)), 40);
        assert_eq!(amount(sharpen(50)), 120);
        assert_eq!(amount(sharpen(33)), 93, "40 + round(52.8)");
        // `specs/cb8k` slice 5: from Strength 50 on to the strong-detail end.
        assert_eq!(amount(sharpen(75)), 185, "120 + round(65)");
        assert_eq!(amount(sharpen(100)), 250);
    }

    #[test]
    fn photo_denoises_only_a_noisy_picture() {
        let has = |noise| {
            Preset::Photo
                .derive(50, &analysis(noise), 100)
                .iter()
                .any(|s| s.kind() == StepKind::Denoise)
        };
        assert!(!has(30));
        assert!(has(31));
    }

    #[test]
    fn the_mm_fields_follow_the_interval_and_nothing_else() {
        let a = analysis(50);
        for p in Preset::ALL {
            let (fine, coarse) = (p.derive(60, &a, 100), p.derive(60, &a, 200));
            assert_eq!(fine.len(), coarse.len());
            for (f, c) in fine.iter().zip(&coarse) {
                for ((key, x), (_, y)) in f.fields().iter().zip(c.fields()) {
                    if key.ends_with("_um") {
                        assert!(y >= *x, "{p:?} {key}");
                    } else {
                        assert_eq!(*x, y, "{p:?} {key}");
                    }
                }
            }
        }
        let radius = |i| match Preset::Photo.derive(50, &a, i)[2] {
            ManualStep::LocalContrast { radius_um, .. } => radius_um,
            _ => unreachable!(),
        };
        assert_eq!((radius(100), radius(200)), (10_000, 20_000));
        assert_eq!(radius(300), 20_000, "clamped to 20 mm");
    }

    #[test]
    fn stretch_takes_the_half_percent_ends_and_keeps_two_apart() {
        // A ramp of 1,024 pixels: 0.5 % is grey 1 (0 %), 99.5 % is grey 254 (100 %).
        assert_eq!(stretch_points(&analysis(0).histogram), (0, 100));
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

    #[test]
    fn levels_clip_the_percentiles_and_aim_the_median() {
        // A ramp: percentile 2 % is grey 5, 98 % is grey 250; the median 127 stretches to 127.
        let a = analysis(0);
        let levels = |preset: Preset| {
            preset
                .derive(100, &a, 100)
                .into_iter()
                .find_map(|step| match step {
                    ManualStep::Levels {
                        black_pct,
                        white_pct,
                        gamma_centi,
                    } => Some((black_pct, white_pct, gamma_centi)),
                    _ => None,
                })
                .unwrap()
        };
        let (black_pct, white_pct, gamma_centi) = levels(Preset::DotRaster);
        assert_eq!((black_pct, white_pct), (2, 98));
        // ln(127/255) / ln(0.45) = 0.87.
        assert!((86..=88).contains(&gamma_centi), "{gamma_centi}");
        // Photo at 100 (`specs/cb8k` slice 5): clip 0.3 %, median at 78 %, ln(0.498) / ln(0.78).
        let (black_pct, white_pct, gamma_centi) = levels(Preset::Photo);
        assert_eq!((black_pct, white_pct), (0, 100));
        assert!((280..=282).contains(&gamma_centi), "{gamma_centi}");
        assert_eq!(gamma_for(0, 50), 100);
        assert_eq!(gamma_for(128, 50), 99);
    }

    #[test]
    fn a_pick_writes_the_dither_and_its_fields() {
        assert_eq!(
            Preset::DotRaster.dither_edits(100),
            vec![
                ImageEdit::Dither(Dither::Halftone),
                ImageEdit::ScreenSize(80),
                ImageEdit::ScreenAngle(45)
            ]
        );
        assert_eq!(
            Preset::Newspaper.dither_edits(50)[1],
            ImageEdit::ScreenSize(60)
        );
        assert_eq!(
            Preset::BlackWhite.dither_edits(100),
            vec![
                ImageEdit::Dither(Dither::Threshold),
                ImageEdit::Threshold(50)
            ]
        );
    }

    /// `specs/cb8k` criteria 19, 24: Laser (auto) comes first, derives what the preset of the
    /// detected kind derives and has no dither of its own; Dot raster and Newspaper are behind
    /// Expert.
    #[test]
    fn laser_auto_resolves_to_the_preset_of_the_kind() {
        assert_eq!(Preset::ALL[0], Preset::LaserAuto);
        assert_eq!(Preset::LaserAuto.key(), "laser_auto");
        assert_eq!(
            Preset::LaserAuto.tooltip(),
            "Laser (auto) · Dither: by picture"
        );
        assert_eq!(Preset::DotRaster.cell(), "Dot raster");
        let ramp = analysis(50);
        assert_eq!(Preset::LaserAuto.resolve(&ramp), Preset::Photo);
        assert_eq!(Preset::Graphics.resolve(&ramp), Preset::Graphics);
        assert_eq!(
            Preset::LaserAuto.derive(70, &ramp, 100),
            Preset::Photo.derive(70, &ramp, 100)
        );
        assert_eq!(Preset::LaserAuto.dither_edits(100), Vec::new());
        let behind: Vec<Preset> = Preset::ALL
            .into_iter()
            .filter(|p| p.behind_expert())
            .collect();
        assert_eq!(behind, [Preset::DotRaster, Preset::Newspaper]);
        assert_eq!(
            Preset::ALL[5],
            Preset::Expert,
            "Expert ends the visible rows"
        );
    }

    /// `specs/cb8k` criterion 9: on a coloured picture every preset but Expert derives Laser grey
    /// after Denoise, Radius k x the Interval and Colour contrast by Strength; a grey picture
    /// derives none.
    #[test]
    fn a_coloured_picture_derives_laser_grey_after_denoise() {
        let mut chroma = [0_u32; 256];
        chroma[0] = 90;
        chroma[60] = 10;
        let coloured = Analysis {
            chroma: Histogram { bins: chroma },
            ..analysis(50)
        };
        let expected = [
            (Preset::Photo, 400, 30, 90),
            (Preset::Graphics, 200, 50, 100),
            (Preset::BlackWhite, 200, 50, 100),
            (Preset::LineArt, 200, 40, 100),
            (Preset::DotRaster, 800, 30, 80),
            (Preset::Newspaper, 1_200, 20, 60),
        ];
        for (preset, radius, c0, c100) in expected {
            for (strength, contrast) in [(0, c0), (100, c100)] {
                let steps = preset.derive(strength, &coloured, 100);
                let at = steps
                    .iter()
                    .position(|s| s.kind() == StepKind::LaserGrey)
                    .unwrap();
                assert_eq!(
                    steps[at],
                    ManualStep::LaserGrey {
                        radius_um: radius,
                        contrast_pct: contrast,
                    },
                    "{preset:?}"
                );
                assert!(steps[..at].iter().all(|s| s.kind() == StepKind::Denoise));
                assert_eq!(steps[at + 1].kind(), StepKind::Levels, "{preset:?}");
                let grey = preset.derive(strength, &analysis(50), 100);
                assert_eq!(grey.len() + 1, steps.len());
                assert!(grey.iter().all(|s| s.kind() != StepKind::LaserGrey));
            }
        }
        assert_eq!(Preset::Expert.derive(50, &coloured, 100), Vec::new());
        let ManualStep::LaserGrey { contrast_pct, .. } =
            Preset::Photo.derive(50, &coloured, 100)[1]
        else {
            panic!("Laser grey after Denoise");
        };
        assert_eq!(contrast_pct, 60);
    }
}
