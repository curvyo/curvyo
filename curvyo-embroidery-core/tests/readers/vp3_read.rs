// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/Vp3Reader.py` (`read`, `vp3_read_colorblock`,
// `vp3_read_thread`), commit c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors; see
// `NOTICE.md`.

//! The VP3 test reader: Y up (the file and pyembroidery count Y down), each colour block's thread
//! as RGB and name. VP3 has no jumps; a block's start is a move.

use super::{Pen, Read};
use curvyo_embroidery_core::StitchKind;

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn take(&mut self, n: usize) -> &[u8] {
        self.at += n;
        &self.bytes[self.at - n..self.at]
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn u16(&mut self) -> usize {
        let b = self.take(2);
        usize::from(u16::from_be_bytes([b[0], b[1]]))
    }
    fn i32(&mut self) -> i32 {
        let b = self.take(4);
        i32::from_be_bytes([b[0], b[1], b[2], b[3]])
    }
    fn skip_string(&mut self) {
        let n = self.u16();
        self.take(n);
    }
    fn string8(&mut self) -> String {
        let n = self.u16();
        String::from_utf8(self.take(n).to_vec()).unwrap()
    }
}

pub fn read_vp3(bytes: &[u8]) -> Read {
    let mut f = Cursor { bytes, at: 6 };
    f.skip_string();
    f.take(7);
    f.skip_string();
    f.take(32);
    let center_x = f.i32() / 100;
    let center_y = -(f.i32() / 100);
    f.take(27);
    f.skip_string();
    f.take(24);
    f.skip_string();
    let count = f.u16();
    let mut pen = Pen::default();
    let mut read = Read::default();
    // The pen counts pyembroidery's Y down here and is flipped at the end.
    let mut at = (0, 0);
    for i in 0..count {
        f.take(3);
        let length = usize::try_from(f.i32()).unwrap();
        let end = length + f.at;
        let start_x = f.i32() / 100;
        let start_y = -(f.i32() / 100);
        let (abs_x, abs_y) = (start_x + center_x, start_y + center_y);
        if abs_x != 0 && abs_y != 0 {
            pen.push(abs_x - at.0, abs_y - at.1, StitchKind::Jump);
            at = (abs_x, abs_y);
        }
        let colours = f.u8();
        f.u8();
        let mut rgb = (0, 0, 0);
        for _ in 0..colours {
            let c = f.take(3);
            rgb = (c[0], c[1], c[2]);
            f.u8();
            f.u16();
        }
        f.u8();
        f.u8();
        f.string8();
        read.names.push(f.string8());
        f.string8();
        read.rgb.push(rgb);
        f.take(15);
        f.take(3);
        let stitches: Vec<i8> = f
            .take(end - f.at)
            .iter()
            .map(|&b| i8::from_le_bytes([b]))
            .collect();
        let mut k = 0;
        while k + 1 < stitches.len() {
            let (x, y) = (i32::from(stitches[k]), i32::from(stitches[k + 1]));
            k += 2;
            if x.to_le_bytes()[0] != 0x80 {
                pen.push(x, y, StitchKind::Normal);
                at = (at.0 + x, at.1 + y);
                continue;
            }
            match y {
                0x01 => {
                    let s16 = |a: i8, b: i8| {
                        i32::from(i16::from_be_bytes([a.to_le_bytes()[0], b.to_le_bytes()[0]]))
                    };
                    let x = s16(stitches[k], stitches[k + 1]);
                    let y = s16(stitches[k + 2], stitches[k + 3]);
                    k += 6;
                    pen.push(x, y, StitchKind::Normal);
                    at = (at.0 + x, at.1 + y);
                }
                0x03 => pen.push(0, 0, StitchKind::Trim),
                _ => {}
            }
        }
        if i + 1 < count {
            pen.push(0, 0, StitchKind::ColourChange);
        }
    }
    pen.push(0, 0, StitchKind::End);
    read.stitches = pen
        .stitches
        .into_iter()
        .map(|mut s| {
            s.at.y = curvyo_embroidery_core::TenthMm::new(-s.at.y.get());
            s
        })
        .collect();
    read
}
