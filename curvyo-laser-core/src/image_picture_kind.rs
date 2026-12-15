//! What the presets read about the kind of a picture from its analysis (`specs/cb8k` `adrs.md`
//! L3; criterion 9), in integers.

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

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_image_core::{GreyPlane, Histogram};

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
