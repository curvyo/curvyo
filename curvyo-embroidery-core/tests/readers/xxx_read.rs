// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/XxxReader.py` (`read`), commit c16d1b46, MIT,
// Copyright (c) 2018 the pyembroidery authors; see `NOTICE.md`.

//! The XXX test reader: Y up as in the file, the colour table as RGB.

use super::{Pen, Read, signed8};
use curvyo_embroidery_core::StitchKind;

fn int16(bytes: &[u8], at: usize) -> i32 {
    i32::from(i16::from_le_bytes([bytes[at], bytes[at + 1]]))
}

pub fn read_xxx(bytes: &[u8]) -> Read {
    let colours = usize::try_from(int16(bytes, 0x27)).unwrap();
    let mut pen = Pen::default();
    let mut at = 0x100;
    loop {
        let b1 = bytes[at];
        at += 1;
        if b1 == 0x7D || b1 == 0x7E {
            pen.push(int16(bytes, at), int16(bytes, at + 2), StitchKind::Jump);
            at += 4;
            continue;
        }
        let b2 = bytes[at];
        at += 1;
        if b1 != 0x7F {
            pen.push(signed8(b1), signed8(b2), StitchKind::Normal);
            continue;
        }
        let (b3, b4) = (bytes[at], bytes[at + 1]);
        at += 2;
        match b2 {
            0x01 => pen.push(signed8(b3), signed8(b4), StitchKind::Jump),
            0x03 => {
                pen.push(0, 0, StitchKind::Trim);
                if b3 != 0 || b4 != 0 {
                    pen.push(signed8(b3), signed8(b4), StitchKind::Jump);
                }
            }
            0x08 | 0x0A..=0x17 => pen.push(0, 0, StitchKind::ColourChange),
            _ => break,
        }
    }
    pen.push(0, 0, StitchKind::End);
    at += 2;
    let rgb = (0..colours)
        .map(|k| {
            let c = &bytes[at + 4 * k..at + 4 * k + 4];
            (c[1], c[2], c[3])
        })
        .collect();
    Read {
        stitches: pen.stitches,
        rgb,
        ..Read::default()
    }
}
