// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/U01Reader.py` (`read`, `read_u01_stitches`),
// commit c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors; see `NOTICE.md`.

//! The U01 reader (`specs/0160-embroidery` criterion 134, `adrs.md` EM44): Y up (pyembroidery
//! reads into its Y-down frame). A needle set or stop after the first needle point is a colour
//! change (Proposal); one before it selects the first thread. Fast and slow change nothing here.

use crate::embroidery::read::{EmbroideryRead, Pen};
use crate::embroidery::stitch::StitchKind;

/// The U01 file `bytes`.
pub(crate) fn read(bytes: &[u8]) -> EmbroideryRead {
    let mut pen = Pen::default();
    let mut sewn = false;
    let mut ended = false;
    let body = bytes.get(0x100..).unwrap_or_default();
    for b in body.as_chunks::<3>().0 {
        let ctrl = b[0];
        let (mut dx, mut dy) = (i32::from(b[2]), i32::from(b[1]));
        if ctrl & 0x20 != 0 {
            dx = -dx;
        }
        if ctrl & 0x40 != 0 {
            dy = -dy;
        }
        let moved = |pen: &mut Pen| {
            if (dx, dy) != (0, 0) {
                pen.push(dx, dy, StitchKind::Jump);
            }
        };
        match ctrl & 0b1_1111 {
            0x00 => {
                pen.push(dx, dy, StitchKind::Normal);
                sewn = true;
            }
            0x01 => pen.push(dx, dy, StitchKind::Jump),
            0x02 | 0x04 => {
                if (dx, dy) != (0, 0) {
                    pen.push(dx, dy, StitchKind::Normal);
                    sewn = true;
                }
            }
            0x03 | 0x05 => moved(&mut pen),
            0x06 | 0x07 => {
                pen.push(0, 0, StitchKind::Trim);
                moved(&mut pen);
            }
            0x08..=0x17 => {
                if sewn {
                    pen.push(0, 0, StitchKind::ColourChange);
                }
                moved(&mut pen);
            }
            _ => {
                ended = true;
                break;
            }
        }
    }
    pen.finish(Vec::new(), !ended)
}
