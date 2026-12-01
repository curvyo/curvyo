// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/JefReader.py` (`read`, `read_jef_stitches`),
// commit c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors; see `NOTICE.md`.

//! The JEF test reader: Y up as in the file; exactly three zero jumps read as a trim (the
//! writer's sequence) instead of pyembroidery's trim interpolation; the header's counts, hoop and
//! extents.

use super::{Pen, Read, signed8, u32_at};
use curvyo_embroidery_core::{Extents, StitchKind};

pub fn read_jef(bytes: &[u8]) -> Read {
    let stitch_offset = u32_at(bytes, 0) as usize;
    let count_colors = u32_at(bytes, 24) as usize;
    let colours = (0..count_colors)
        .map(|i| u8::try_from(u32_at(bytes, 116 + 4 * i)).unwrap())
        .collect();
    let side = |k: usize| i32::try_from(u32_at(bytes, 36 + 4 * k)).unwrap();
    let extents = Extents {
        minus_x: side(0),
        plus_y: side(1),
        plus_x: side(2),
        minus_y: side(3),
    };
    let mut pen = Pen::default();
    let mut at = stitch_offset;
    let mut zero_jumps = 0;
    while at + 2 <= bytes.len() {
        let b = &bytes[at..at + 2];
        at += 2;
        if b[0] != 0x80 {
            pen.push(signed8(b[0]), signed8(b[1]), StitchKind::Normal);
            zero_jumps = 0;
            continue;
        }
        let ctrl = b[1];
        let Some(b) = bytes.get(at..at + 2) else {
            break;
        };
        at += 2;
        let (x, y) = (signed8(b[0]), signed8(b[1]));
        match ctrl {
            0x02 if (x, y) == (0, 0) => {
                zero_jumps += 1;
                if zero_jumps == 3 {
                    pen.push(0, 0, StitchKind::Trim);
                    zero_jumps = 0;
                }
                continue;
            }
            0x02 => pen.push(x, y, StitchKind::Jump),
            0x01 => pen.push(0, 0, StitchKind::ColourChange),
            _ => break,
        }
        zero_jumps = 0;
    }
    assert_eq!(zero_jumps, 0, "a zero jump outside a trim");
    pen.push(0, 0, StitchKind::End);
    Read {
        stitches: pen.stitches,
        colours,
        extents: Some(extents),
        hoop: Some(u32_at(bytes, 32)),
        ..Read::default()
    }
}
