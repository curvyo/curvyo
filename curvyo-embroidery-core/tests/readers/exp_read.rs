// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/ExpReader.py` (`read_exp_stitches`), commit
// c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors; see `NOTICE.md`.

//! The EXP test reader: Y up as in the file (pyembroidery flips it to its Y-down frame).

use super::{Pen, Read, signed8};
use curvyo_embroidery_core::StitchKind;

pub fn read_exp(bytes: &[u8]) -> Read {
    let mut pen = Pen::default();
    let mut at = 0;
    while at + 2 <= bytes.len() {
        let b = &bytes[at..at + 2];
        at += 2;
        if b[0] != 0x80 {
            pen.push(signed8(b[0]), signed8(b[1]), StitchKind::Normal);
            continue;
        }
        let control = b[1];
        let Some(b) = bytes.get(at..at + 2) else {
            break;
        };
        at += 2;
        let (x, y) = (signed8(b[0]), signed8(b[1]));
        match control {
            0x80 => pen.push(0, 0, StitchKind::Trim),
            0x02 => pen.push(x, y, StitchKind::Normal),
            0x04 => pen.push(x, y, StitchKind::Jump),
            0x01 => {
                pen.push(0, 0, StitchKind::ColourChange);
                if x != 0 || y != 0 {
                    pen.push(x, y, StitchKind::Jump);
                }
            }
            _ => break,
        }
    }
    pen.push(0, 0, StitchKind::End);
    Read {
        stitches: pen.stitches,
        ..Read::default()
    }
}
