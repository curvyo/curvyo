// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/XxxReader.py` (`read`), commit c16d1b46, MIT,
// Copyright (c) 2018 the pyembroidery authors; see `NOTICE.md`.

//! The XXX reader (`specs/0160-embroidery` criteria 134, 138, `adrs.md` EM44): Y up as in the
//! file, the colour table after the end record as RGB.

use crate::embroidery::read::{Cursor, EmbroideryRead, Pen, ReadThread, signed8};
use crate::embroidery::stitch::StitchKind;
use crate::embroidery::thread_colour::ThreadColour;

/// The XXX file `bytes`.
pub(crate) fn read(bytes: &[u8]) -> EmbroideryRead {
    let colours = Cursor::new(bytes, 0x27).i16_le().unwrap_or(0);
    let mut pen = Pen::default();
    let mut f = Cursor::new(bytes, 0x100);
    let ended = (|| {
        loop {
            let b1 = f.u8()?;
            if b1 == 0x7D || b1 == 0x7E {
                let (x, y) = (f.i16_le()?, f.i16_le()?);
                pen.push(i32::from(x), i32::from(y), StitchKind::Jump);
                continue;
            }
            let b2 = f.u8()?;
            if b1 != 0x7F {
                pen.push(signed8(b1), signed8(b2), StitchKind::Normal);
                continue;
            }
            let [b3, b4] = f.array::<2>()?;
            let (x, y) = (signed8(b3), signed8(b4));
            match b2 {
                0x01 => pen.push(x, y, StitchKind::Jump),
                0x03 => {
                    pen.push(0, 0, StitchKind::Trim);
                    if (x, y) != (0, 0) {
                        pen.push(x, y, StitchKind::Jump);
                    }
                }
                0x08 | 0x0A..=0x17 => pen.push(0, 0, StitchKind::ColourChange),
                0x7F | 0x18 => return Some(()),
                _ => {}
            }
        }
    })()
    .is_some();
    let mut threads = Vec::new();
    if ended && f.skip(2).is_some() {
        for _ in 0..colours.max(0) {
            let Some([_, r, g, b]) = f.array::<4>() else {
                break;
            };
            threads.push(ReadThread {
                rgb: Some(ThreadColour::rgb(r, g, b)),
                name: None,
            });
        }
    }
    pen.finish(threads, !ended)
}
