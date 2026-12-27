// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/Vp3Reader.py` (`read`, `vp3_read_colorblock`,
// `vp3_read_thread`), commit c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors; see
// `NOTICE.md`.

//! The VP3 reader (`specs/0160-embroidery` criteria 134, 135, 138, `adrs.md` EM44): Y up (the
//! file and pyembroidery count Y down), each colour block's thread as RGB and name. VP3 has no
//! jumps; a block's start is a move.

use crate::embroidery::read::{Cursor, EmbroideryRead, Pen, ReadThread};
use crate::embroidery::stitch::StitchKind;
use crate::embroidery::thread_colour::ThreadColour;

/// Skips a string of a `u16` length and that many bytes.
fn skip_string(f: &mut Cursor<'_>) -> Option<()> {
    let n = f.u16_be()?;
    f.skip(usize::from(n))
}

/// A body string: a `u16` length and that many bytes of UTF-8 (lossy).
fn string8(f: &mut Cursor<'_>) -> Option<String> {
    let n = f.u16_be()?;
    Some(String::from_utf8_lossy(f.take(usize::from(n))?).into_owned())
}

/// Hundredths of a tenth (the file's unit) to whole tenths, rounded.
fn tenths(raw: i64) -> i32 {
    // invariant: a VP3 coordinate is an i32 in the file; the sum of two stays far inside i32
    // once divided by 100.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let t = (raw as f64 / 100.0).round() as i32;
    t
}

/// The thread of a colour block (`vp3_read_thread`): the last of its colours and its name.
fn thread(f: &mut Cursor<'_>) -> Option<ReadThread> {
    let colours = f.u8()?;
    f.u8()?;
    let mut rgb = None;
    for _ in 0..colours {
        let [_, r, g, b] = f.u24_be()?.to_be_bytes();
        rgb = Some(ThreadColour::rgb(r, g, b));
        f.u8()?;
        f.u16_be()?;
    }
    f.skip(2)?;
    string8(f)?;
    let name = string8(f)?;
    string8(f)?;
    Some(ReadThread {
        rgb,
        name: (!name.is_empty()).then_some(name),
    })
}

/// One colour block (`vp3_read_colorblock`) into `pen` and `threads`, its stitches relative to
/// its start.
fn block(
    f: &mut Cursor<'_>,
    centre: (i64, i64),
    pen: &mut Pen,
    threads: &mut Vec<ReadThread>,
) -> Option<()> {
    f.skip(3)?;
    let length = usize::try_from(f.i32_be()?).ok()?;
    let end = f.at.checked_add(length)?;
    let start = (i64::from(f.i32_be()?), i64::from(f.i32_be()?));
    let at = (tenths(start.0 + centre.0), tenths(start.1 + centre.1));
    // pyembroidery's rule: a start on either axis through the origin is no move.
    if at.0 != 0 && at.1 != 0 {
        pen.push_at(at.0, at.1, StitchKind::Jump);
    }
    threads.push(thread(f)?);
    f.skip(15)?;
    f.skip(3)?;
    let stitches = f.take(end.checked_sub(f.at)?)?;
    let signed = |k: usize| i32::from(i8::from_le_bytes([stitches[k]]));
    let s16 = |k: usize| i32::from(i16::from_be_bytes([stitches[k], stitches[k + 1]]));
    let mut k = 0;
    while k + 1 < stitches.len() {
        let (x, y) = (stitches[k], signed(k + 1));
        k += 2;
        if x != 0x80 {
            pen.push(i32::from(i8::from_le_bytes([x])), -y, StitchKind::Normal);
            continue;
        }
        match y {
            0x01 => {
                if k + 4 > stitches.len() {
                    return None;
                }
                let (x, y) = (s16(k), s16(k + 2));
                k += 6;
                pen.push(x, -y, StitchKind::Normal);
            }
            0x03 => pen.push(0, 0, StitchKind::Trim),
            _ => {}
        }
    }
    Some(())
}

/// The VP3 file `bytes`.
pub(crate) fn read(bytes: &[u8]) -> EmbroideryRead {
    let mut f = Cursor::new(bytes, 6);
    let mut pen = Pen::default();
    let mut threads = Vec::new();
    let complete = (|| {
        skip_string(&mut f)?;
        f.skip(7)?;
        skip_string(&mut f)?;
        f.skip(32)?;
        let centre = (i64::from(f.i32_be()?), i64::from(f.i32_be()?));
        f.skip(27)?;
        skip_string(&mut f)?;
        f.skip(24)?;
        skip_string(&mut f)?;
        let count = f.u16_be()?;
        for i in 0..count {
            block(&mut f, centre, &mut pen, &mut threads)?;
            if i + 1 < count {
                pen.push(0, 0, StitchKind::ColourChange);
            }
        }
        Some(())
    })()
    .is_some();
    pen.finish(threads, !complete)
}
