// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/ExpReader.py` (`read_exp_stitches`), commit
// c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors; see `NOTICE.md`.

//! The EXP reader (`specs/0160-embroidery` criterion 134, `adrs.md` EM44): Y up as in the file
//! (pyembroidery flips it to its Y-down frame). EXP has no end record: the file ends it.

use crate::embroidery::read::{Cursor, EmbroideryRead, Pen, signed8};
use crate::embroidery::stitch::StitchKind;

/// The EXP file `bytes`.
pub(crate) fn read(bytes: &[u8]) -> EmbroideryRead {
    let mut pen = Pen::default();
    let mut f = Cursor::new(bytes, 0);
    let mut truncated = !bytes.len().is_multiple_of(2);
    while let Some([b0, b1]) = f.array::<2>() {
        if b0 != 0x80 {
            pen.push(signed8(b0), signed8(b1), StitchKind::Normal);
            continue;
        }
        let Some([x, y]) = f.array::<2>() else {
            truncated = true;
            break;
        };
        let (x, y) = (signed8(x), signed8(y));
        match b1 {
            0x80 => pen.push(0, 0, StitchKind::Trim),
            0x02 => pen.push(x, y, StitchKind::Normal),
            0x04 => pen.push(x, y, StitchKind::Jump),
            0x01 => {
                pen.push(0, 0, StitchKind::ColourChange);
                if (x, y) != (0, 0) {
                    pen.push(x, y, StitchKind::Jump);
                }
            }
            _ => break,
        }
    }
    pen.finish(Vec::new(), truncated)
}
