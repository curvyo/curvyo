// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// The hoop table is transliterated from pyembroidery `pyembroidery/JefWriter.py` (`HOOP_*`,
// `get_jef_hoop_size`) (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46, MIT,
// Copyright (c) 2018 the pyembroidery authors); see `NOTICE.md`.

//! Janome's hoops of a JEF header (`specs/0160-embroidery` criterion 120, `adrs.md` EM35): the
//! code of the smallest hoop that holds a design centred in it.

use crate::embroidery::formats::dst::write::Extents;

/// A Janome hoop: its JEF code and its width and height in tenths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hoop {
    /// The header's hoop code.
    pub code: u32,
    /// The width in tenths.
    pub width: i32,
    /// The height in tenths.
    pub height: i32,
}

/// pyembroidery's hoops, smallest area first: 50 x 50, 110 x 110, 126 x 110, 140 x 200 and
/// 200 x 200 mm.
pub(crate) const HOOPS: [Hoop; 5] = [
    Hoop {
        code: 1,
        width: 500,
        height: 500,
    },
    Hoop {
        code: 0,
        width: 1100,
        height: 1100,
    },
    Hoop {
        code: 3,
        width: 1260,
        height: 1100,
    },
    Hoop {
        code: 2,
        width: 1400,
        height: 2000,
    },
    Hoop {
        code: 4,
        width: 2000,
        height: 2000,
    },
];

/// The smallest hoop whose centre holds `e` (the design counts from the hoop centre, so twice
/// the farther side must fit); the largest when none does (Proposal: pyembroidery falls back to
/// 110 x 110, which would not hold it either).
pub(crate) fn hoop_of(e: Extents) -> Hoop {
    let (w, h) = (2 * e.plus_x.max(e.minus_x), 2 * e.plus_y.max(e.minus_y));
    HOOPS
        .into_iter()
        .find(|hoop| w <= hoop.width && h <= hoop.height)
        .unwrap_or(HOOPS[4])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(half: i32) -> Extents {
        Extents {
            plus_x: half,
            minus_x: half,
            plus_y: half,
            minus_y: half,
        }
    }

    #[test]
    fn the_smallest_hoop_that_holds_the_design_is_picked() {
        assert_eq!(hoop_of(square(250)).code, 1, "50 x 50 holds 50 mm");
        assert_eq!(hoop_of(square(251)).code, 0, "then 110 x 110");
        let wide = Extents {
            plus_x: 600,
            ..square(100)
        };
        assert_eq!(hoop_of(wide).code, 3, "120 mm wide: 126 x 110");
        assert_eq!(hoop_of(square(800)).code, 4);
        assert_eq!(hoop_of(square(1200)).code, 4, "none holds it: the largest");
    }
}
