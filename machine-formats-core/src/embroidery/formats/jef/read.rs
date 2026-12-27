// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/JefReader.py` (`read`, `read_jef_stitches`),
// commit c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors; see `NOTICE.md`.

//! The JEF reader (`specs/0160-embroidery` criteria 134, 138, `adrs.md` EM44): Y up as in the
//! file; the colour blocks' Janome chart indices as RGB; exactly three zero jumps read as a trim
//! (Curvyo's and pyembroidery's `trims` sequence), then pyembroidery's trim interpolation at 3 mm.

use crate::embroidery::read::{
    Cursor, EmbroideryRead, Pen, ReadThread, chart_colour, interpolate_trims, signed8,
};
use crate::embroidery::stitch::StitchKind;
use crate::embroidery::thread_charts::JEF_CHART;

/// pyembroidery's default `trim_distance` of a JEF read, in tenths.
const TRIM_DISTANCE: i32 = 30;

fn threads(bytes: &[u8]) -> Option<(usize, Vec<ReadThread>)> {
    let mut f = Cursor::new(bytes, 0);
    let stitch_offset = usize::try_from(f.u32_le()?).ok()?;
    f.skip(20)?;
    let count = f.u32_le()?;
    f.skip(88)?;
    let mut threads = Vec::new();
    for _ in 0..count {
        let index = f.u32_le()?;
        let index = i32::from_le_bytes(index.to_le_bytes()).unsigned_abs() as usize;
        threads.push(ReadThread {
            rgb: chart_colour(&JEF_CHART, index),
            name: None,
        });
    }
    Some((stitch_offset, threads))
}

/// The JEF file `bytes`.
pub(crate) fn read(bytes: &[u8]) -> EmbroideryRead {
    let Some((offset, threads)) = threads(bytes) else {
        return Pen::default().finish(Vec::new(), true);
    };
    let mut pen = Pen::default();
    let mut f = Cursor::new(bytes, offset);
    let mut zero_jumps = 0;
    let mut truncated = true;
    let flush = |pen: &mut Pen, zero_jumps: &mut usize| {
        for _ in 0..*zero_jumps {
            pen.push(0, 0, StitchKind::Jump);
        }
        *zero_jumps = 0;
    };
    while let Some([b0, b1]) = f.array::<2>() {
        if b0 != 0x80 {
            flush(&mut pen, &mut zero_jumps);
            pen.push(signed8(b0), signed8(b1), StitchKind::Normal);
            continue;
        }
        if b1 == 0x10 {
            truncated = false;
            break;
        }
        let Some([x, y]) = f.array::<2>() else {
            break;
        };
        let (x, y) = (signed8(x), signed8(y));
        match b1 {
            0x02 if (x, y) == (0, 0) => {
                zero_jumps += 1;
                if zero_jumps == 3 {
                    pen.push(0, 0, StitchKind::Trim);
                    zero_jumps = 0;
                }
            }
            0x02 => {
                flush(&mut pen, &mut zero_jumps);
                pen.push(x, y, StitchKind::Jump);
            }
            0x01 => {
                flush(&mut pen, &mut zero_jumps);
                pen.push(0, 0, StitchKind::ColourChange);
            }
            _ => {
                truncated = false;
                break;
            }
        }
    }
    flush(&mut pen, &mut zero_jumps);
    let stitches = interpolate_trims(pen.stitches, None, Some(TRIM_DISTANCE), true);
    Pen {
        stitches,
        ..Pen::default()
    }
    .finish(threads, truncated)
}
