// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/PesReader.py` (`read`, the PEC offset) and
// `pyembroidery/PecReader.py` (`read_pec`, `read_pec_stitches`, `read_pec_graphics`,
// `signed12`, `signed7`), commit c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors;
// see `NOTICE.md`.

//! The PES test reader: the version 1 head's PEC offset, then the PEC block. Y points down in
//! the file and is flipped to the plan's Y up; a trim-flagged jump reads as a trim and a jump.

use super::{Pen, Read, u32_at};
use curvyo_embroidery_core::StitchKind;

const JUMP_CODE: u8 = 0x10;
const TRIM_CODE: u8 = 0x20;
const FLAG_LONG: u8 = 0x80;

fn signed12(b: u16) -> i32 {
    let b = i32::from(b & 0xFFF);
    if b > 0x7FF { b - 0x1000 } else { b }
}

fn signed7(b: u8) -> i32 {
    let b = i32::from(b);
    if b > 63 { b - 128 } else { b }
}

pub fn read_pes(bytes: &[u8]) -> Read {
    assert_eq!(&bytes[..8], b"#PES0001");
    read_pec(bytes, u32_at(bytes, 8) as usize)
}

fn read_pec(bytes: &[u8], pec: usize) -> Read {
    let label = String::from_utf8(bytes[pec + 3..pec + 19].to_vec()).unwrap();
    let (stride, height) = (bytes[pec + 34] as usize, bytes[pec + 35] as usize);
    let color_changes = bytes[pec + 48] as usize;
    let colours = bytes[pec + 49..pec + 50 + color_changes].to_vec();
    let block = pec + 512;
    let length = u32::from_le_bytes([bytes[block + 2], bytes[block + 3], bytes[block + 4], 0]);
    let stitch_block_end = block + length as usize;
    let short = |k: usize| i32::from(u16::from_le_bytes([bytes[k], bytes[k + 1]]));
    let size = (short(block + 8), short(block + 10));
    let mut pen = Pen::default();
    let mut at = block + 16;
    let mut next = || {
        at += 1;
        bytes[at - 1]
    };
    loop {
        let val1 = next();
        let val2 = next();
        if val1 == 0xFF && val2 == 0x00 {
            break;
        }
        if val1 == 0xFE && val2 == 0xB0 {
            next();
            pen.push(0, 0, StitchKind::ColourChange);
            continue;
        }
        let (mut jump, mut trim) = (false, false);
        let (x, val2) = if val1 & FLAG_LONG != 0 {
            trim |= val1 & TRIM_CODE != 0;
            jump |= val1 & JUMP_CODE != 0;
            (signed12(u16::from(val1) << 8 | u16::from(val2)), next())
        } else {
            (signed7(val1), val2)
        };
        let y = if val2 & FLAG_LONG != 0 {
            trim |= val2 & TRIM_CODE != 0;
            jump |= val2 & JUMP_CODE != 0;
            let val3 = next();
            signed12(u16::from(val2) << 8 | u16::from(val3))
        } else {
            signed7(val2)
        };
        if jump {
            pen.push(x, -y, StitchKind::Jump);
        } else if trim {
            pen.push(0, 0, StitchKind::Trim);
            pen.push(x, -y, StitchKind::Jump);
        } else {
            pen.push(x, -y, StitchKind::Normal);
        }
    }
    pen.push(0, 0, StitchKind::End);
    let icon = stride * height;
    let icons = (0..=colours.len())
        .map(|i| bytes[stitch_block_end + i * icon..stitch_block_end + (i + 1) * icon].to_vec())
        .collect();
    Read {
        stitches: pen.stitches,
        colours,
        size: Some(size),
        label: Some(label),
        icons,
        ..Read::default()
    }
}
