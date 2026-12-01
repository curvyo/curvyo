// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/U01Reader.py` (`read`, `read_u01_stitches`),
// commit c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors; see `NOTICE.md`.

//! The U01 test reader: Y up (pyembroidery reads into its Y-down frame). A needle set before the
//! first needle point selects the first thread and is no colour change.

use super::{Pen, Read};
use curvyo_embroidery_core::StitchKind;

pub fn read_u01(bytes: &[u8]) -> Read {
    let mut pen = Pen::default();
    let mut needles = Vec::new();
    for b in bytes[0x100..].as_chunks::<3>().0 {
        let ctrl = b[0];
        let (mut dx, mut dy) = (i32::from(b[2]), -i32::from(b[1]));
        if ctrl & 0x20 != 0 {
            dx = -dx;
        }
        if ctrl & 0x40 != 0 {
            dy = -dy;
        }
        // `dy` is pyembroidery's (Y down); the pen counts Y up.
        let (x, y) = (dx, -dy);
        let moved = |pen: &mut Pen| {
            if x != 0 || y != 0 {
                pen.push(x, y, StitchKind::Jump);
            }
        };
        match ctrl & 0b1_1111 {
            0x00 => pen.push(x, y, StitchKind::Normal),
            0x01 => pen.push(x, y, StitchKind::Jump),
            0x06 | 0x07 => {
                pen.push(0, 0, StitchKind::Trim);
                moved(&mut pen);
            }
            command @ 0x08..=0x17 => {
                needles.push(command - 0x08);
                if pen.stitches.iter().any(|s| s.kind == StitchKind::Normal) {
                    pen.push(0, 0, StitchKind::ColourChange);
                }
                moved(&mut pen);
            }
            _ => break,
        }
    }
    pen.push(0, 0, StitchKind::End);
    Read {
        stitches: pen.stitches,
        colours: needles,
        ..Read::default()
    }
}
