//! What the presets read about the kind of a picture from its analysis (`specs/cb8k` `adrs.md`
//! L3; criteria 9, 18), in integers.

use curvyo_image_core::Analysis;

/// The chroma (`max − min` of red, green and blue) above which a pixel counts as coloured.
const COLOURED_CHROMA: usize = 20;

/// Whether the picture is coloured (criterion 9, Proposal): more than 1 % of its pixels have a
/// chroma above 20 levels, `100 · Σ_{c > 20} chroma[c] > total`. A grey picture derives no Laser
/// grey, so its dots stay as before.
#[must_use]
pub fn is_coloured(analysis: &Analysis) -> bool {
    let coloured: u64 = analysis.chroma.bins[COLOURED_CHROMA + 1..]
        .iter()
        .map(|&b| u64::from(b))
        .sum();
    100 * coloured > analysis.chroma.total()
}

/// The kind of a picture Laser (auto) detects (criterion 18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PictureKind {
    /// A photo: no two tones, and its greys spread over many bins.
    Photo,
    /// Flat areas: the 16 fullest of 64 bins 4 greys wide hold at least 80 %.
    Graphics,
    /// Two tones with a dark class of at least 20 %.
    BlackWhite,
    /// Two tones with a dark class under 20 %.
    LineArt,
}

impl PictureKind {
    /// The kind's word in the derived line ("From preset Laser (auto) · Photo").
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Photo => "Photo",
            Self::Graphics => "Graphics",
            Self::BlackWhite => "Black and white",
            Self::LineArt => "Line art",
        }
    }
}

/// The two classes more than this many greys apart make a picture two-tone.
const TWO_TONE_GAP: u64 = 48;
/// A grey this close to a class mean is "near" it.
const NEAR: u64 = 24;

/// The kind of the picture of `analysis` (criterion 18, `adrs.md` L3), from its 256-bin luminance
/// histogram: two-tone when both Otsu classes are non-empty, their means more than 48 greys apart
/// and at least 90 % of the pixels within 24 greys of one mean; then Line art with a dark class
/// under 20 %, else Black and white. Otherwise Graphics when the 16 fullest of 64 bins 4 greys
/// wide hold at least 80 %, else Photo.
#[must_use]
pub fn picture_kind(analysis: &Analysis) -> PictureKind {
    let h = &analysis.histogram;
    let total = h.total();
    if let Some((_, (w0, sum0), (w1, sum1))) = h.otsu_classes() {
        let apart = u128::from(sum1) * u128::from(w0)
            > u128::from(sum0) * u128::from(w1)
                + u128::from(TWO_TONE_GAP) * u128::from(w0) * u128::from(w1);
        let near_mean = |g: u64, w: u64, sum: u64| (g * w).abs_diff(sum) <= NEAR * w;
        let near: u64 = (0_u64..)
            .zip(&h.bins)
            .filter(|&(g, _)| near_mean(g, w0, sum0) || near_mean(g, w1, sum1))
            .map(|(_, &b)| u64::from(b))
            .sum();
        if apart && 10 * near >= 9 * total {
            return if 5 * w0 < total {
                PictureKind::LineArt
            } else {
                PictureKind::BlackWhite
            };
        }
    }
    let mut wide: Vec<u64> = h
        .bins
        .chunks(4)
        .map(|c| c.iter().map(|&b| u64::from(b)).sum())
        .collect();
    wide.sort_unstable_by(|a, b| b.cmp(a));
    let fullest: u64 = wide.iter().take(16).sum();
    if 5 * fullest >= 4 * total {
        PictureKind::Graphics
    } else {
        PictureKind::Photo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_image_core::{GreyPlane, Histogram};

    fn of_greys(f: impl Fn(u32) -> u8, n: u32) -> Analysis {
        let plane = GreyPlane {
            width: n,
            height: 1,
            grey: (0..n).map(f).collect(),
        };
        Analysis::of_plane(&plane)
    }

    /// A small deterministic generator: -12 to 12.
    fn jitter(i: u32) -> i32 {
        let x = i.wrapping_mul(2_654_435_761).rotate_left(13);
        i32::try_from(x % 25).unwrap() - 12
    }

    /// Criterion 18 on histograms: one spike and a 3-grey gap are Graphics, never two-tone; a
    /// noisy stamp of 40 % is Black and white; a pen line of 8 % is Line art; a ramp is Photo.
    #[test]
    fn the_kind_follows_the_two_classes_and_the_fullest_bins() {
        assert_eq!(
            picture_kind(&of_greys(|_| 54, 10_000)),
            PictureKind::Graphics
        );
        let near = of_greys(|i| if i % 5 == 0 { 54 } else { 57 }, 10_000);
        assert_eq!(picture_kind(&near), PictureKind::Graphics);
        let stamp = of_greys(
            |i| {
                let base = if i % 5 < 2 { 20 } else { 240 };
                u8::try_from((base + jitter(i)).clamp(0, 255)).unwrap()
            },
            10_000,
        );
        assert_eq!(picture_kind(&stamp), PictureKind::BlackWhite);
        let pen = of_greys(|i| if i % 12 == 0 { 30 } else { 250 }, 10_000);
        assert_eq!(picture_kind(&pen), PictureKind::LineArt);
        let ramp = of_greys(|i| u8::try_from(i % 256).unwrap(), 10_240);
        assert_eq!(picture_kind(&ramp), PictureKind::Photo);
        // Two classes 48 greys apart are not two-tone: the gap must be more than 48.
        let gap48 = of_greys(|i| if i % 2 == 0 { 100 } else { 148 }, 1_000);
        assert_eq!(picture_kind(&gap48), PictureKind::Graphics);
        let gap49 = of_greys(|i| if i % 2 == 0 { 100 } else { 149 }, 1_000);
        assert_eq!(picture_kind(&gap49), PictureKind::BlackWhite);
        let empty = Analysis {
            histogram: Histogram { bins: [0; 256] },
            ..of_greys(|_| 0, 1)
        };
        assert_eq!(
            picture_kind(&empty),
            PictureKind::Graphics,
            "nothing to read"
        );
    }

    fn with_chroma(bins: &[(usize, u32)]) -> Analysis {
        let mut chroma = [0_u32; 256];
        for &(c, n) in bins {
            chroma[c] = n;
        }
        Analysis {
            chroma: Histogram { bins: chroma },
            ..Analysis::of_plane(&GreyPlane::white(1, 1))
        }
    }

    #[test]
    fn more_than_one_percent_above_20_is_coloured() {
        assert!(!is_coloured(&with_chroma(&[(0, 99), (21, 1)])));
        assert!(is_coloured(&with_chroma(&[(0, 98), (21, 2)])));
        assert!(!is_coloured(&with_chroma(&[(0, 50), (20, 50)])));
        assert!(!is_coloured(&Analysis::of_plane(&GreyPlane::white(4, 4))));
        assert!(!is_coloured(&with_chroma(&[])), "an empty picture");
    }
}
