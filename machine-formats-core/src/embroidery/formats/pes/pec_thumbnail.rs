// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// `BLANK`, `draw_scaled` and `mark` are transliterated from pyembroidery
// `pyembroidery/PecGraphics.py` (`blank`, `draw_scaled`, `graphic_mark_bit`) and the icon loop of
// `pyembroidery/PecWriter.py` (`write_pec_graphics`) (https://github.com/EmbroidePy/pyembroidery,
// commit c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors); see `NOTICE.md`.

//! The PEC thumbnails (`specs/0160-embroidery` criterion 122, `adrs.md` EM35): 48 x 38 one-bit
//! icons in a frame, one of the whole design and one per colour, each needle point one pixel.

use crate::embroidery::stitch::{Stitch, StitchKind};

/// Bytes per icon row.
const STRIDE: usize = 6;
/// Icon rows.
const ROWS: usize = 38;

/// The empty icon: a rounded frame, bit 0 of each byte leftmost.
#[rustfmt::skip]
const BLANK: [u8; STRIDE * ROWS] = {
    let mut icon = [0_u8; STRIDE * ROWS];
    let top = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    let edge = [0xF0, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F];
    let round_1 = [0x08, 0x00, 0x00, 0x00, 0x00, 0x10];
    let round_2 = [0x04, 0x00, 0x00, 0x00, 0x00, 0x20];
    let side = [0x02, 0x00, 0x00, 0x00, 0x00, 0x40];
    let mut row = 0;
    while row < ROWS {
        let line = match row {
            0 | 37 => top,
            1 | 36 => edge,
            2 | 35 => round_1,
            3 | 34 => round_2,
            _ => side,
        };
        let mut k = 0;
        while k < STRIDE {
            icon[row * STRIDE + k] = line[k];
            k += 1;
        }
        row += 1;
    }
    icon
};

/// The needle points' bounds in pyembroidery's Y-down frame: left, top, right, bottom.
pub(crate) type Bounds = (f64, f64, f64, f64);

/// Sets the pixel `x`, `y`; a pixel off the icon is left out.
fn mark(icon: &mut [u8; STRIDE * ROWS], x: f64, y: f64) {
    if !(0.0..48.0).contains(&x) || !(0.0..38.0).contains(&y) {
        return;
    }
    // invariant: both are whole numbers inside the icon after the check
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (x, y) = (x as usize, y as usize);
    icon[y * STRIDE + x / 8] |= 1 << (x % 8);
}

/// Draws the needle points of `stitches` into `icon`, the design's `bounds` fitted with
/// `buffer` pixels to spare, Y flipped to pyembroidery's frame.
fn draw_scaled(bounds: Bounds, stitches: &[Stitch], icon: &mut [u8; STRIDE * ROWS], buffer: f64) {
    let (left, top, right, bottom) = bounds;
    let width = if right - left == 0.0 {
        1.0
    } else {
        right - left
    };
    let height = if bottom - top == 0.0 {
        1.0
    } else {
        bottom - top
    };
    let scale = ((48.0 - buffer) / width).min((38.0 - buffer) / height);
    let tx = -f64::midpoint(right, left) * scale + 24.0;
    let ty = -f64::midpoint(bottom, top) * scale + 19.0;
    for s in stitches.iter().filter(|s| s.kind == StitchKind::Normal) {
        let (x, y) = (f64::from(s.at.x.get()), -f64::from(s.at.y.get()));
        mark(icon, (x * scale + tx).floor(), (y * scale + ty).floor());
    }
}

/// The icons of `stitches`: the whole design in one (4 pixels to spare), then one per colour
/// block (5 to spare), each 228 bytes.
pub(crate) fn thumbnails(stitches: &[Stitch], bounds: Bounds) -> Vec<u8> {
    let mut whole = BLANK;
    draw_scaled(bounds, stitches, &mut whole, 4.0);
    let mut out = whole.to_vec();
    for block in stitches.split_inclusive(|s| s.kind == StitchKind::ColourChange) {
        let mut icon = BLANK;
        draw_scaled(bounds, block, &mut icon, 5.0);
        out.extend(icon);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embroidery::stitch::StitchPoint;

    #[test]
    fn the_blank_frame_is_pyembroidery_s_and_a_top_point_lands_in_the_upper_rows() {
        assert_eq!(&BLANK[6..12], [0xF0, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
        assert_eq!(&BLANK[12..18], [0x08, 0, 0, 0, 0, 0x10]);
        assert_eq!(&BLANK[216..222], [0xF0, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
        let s = |x, y| Stitch {
            at: StitchPoint::new(x, y),
            kind: StitchKind::Normal,
        };
        // Y up: the point at y 100 is the design's top, row 2 of the icon; the bottom one lands
        // on the frame's lower edge, row 36.
        let design = [s(0, 0), s(0, 100)];
        let icons = thumbnails(&design, (0.0, -100.0, 0.0, 0.0));
        assert_eq!(icons.len(), 2 * 228);
        let lit = |row: usize| icons[row * 6..row * 6 + 6] != BLANK[row * 6..row * 6 + 6];
        assert!(lit(2), "the top point");
        assert!(!lit(19) && !lit(35));
    }
}
