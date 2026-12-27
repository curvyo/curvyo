// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/PecReader.py` (`read_pec`, `map_pec_colors`,
// `process_pec_colors`, `process_pec_table`, `read_pec_stitches`, `signed12`, `signed7`), commit
// c16d1b46, MIT, Copyright (c) 2018 the pyembroidery authors; see `NOTICE.md`.

//! The PEC block of a PES file (`specs/0160-embroidery` criteria 134, 138, `adrs.md` EM44): its
//! colour bytes mapped to the PES header's threads or the PEC palette, and its stitches. Y points
//! down in the file and is flipped to Y up; a trim-flagged move reads as a trim and a jump.

use crate::embroidery::read::{Cursor, EmbroideryRead, Pen, ReadThread, chart_colour};
use crate::embroidery::stitch::StitchKind;
use crate::embroidery::thread_charts::PEC_CHART;
use crate::embroidery::thread_colour::ThreadColour;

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

/// pyembroidery's `map_pec_colors`: the PEC palette without a chart, the chart one to one when
/// it has a thread for every block, else the chart handed out per distinct PEC colour.
fn threads(colour_bytes: &[u8], chart: &[ThreadColour]) -> Vec<ReadThread> {
    let thread = |rgb| ReadThread { rgb, name: None };
    let palette = |byte: u8| chart_colour(&PEC_CHART, usize::from(byte));
    if chart.is_empty() {
        return colour_bytes.iter().map(|&b| thread(palette(b))).collect();
    }
    if chart.len() >= colour_bytes.len() {
        return chart.iter().map(|&c| thread(Some(c))).collect();
    }
    let mut left = chart.iter();
    let mut handed: Vec<(usize, Option<ThreadColour>)> = Vec::new();
    colour_bytes
        .iter()
        .map(|&b| {
            let index = usize::from(b) % (PEC_CHART.len() + 1);
            if let Some(&(_, rgb)) = handed.iter().find(|(i, _)| *i == index) {
                return thread(rgb);
            }
            let rgb = left.next().copied().or_else(|| palette(b));
            handed.push((index, rgb));
            thread(rgb)
        })
        .collect()
}

/// One stitch record (`read_pec_stitches`); `None` at the end record or the file's end, with
/// whether the end record was read.
fn record(f: &mut Cursor<'_>, pen: &mut Pen) -> Result<(), bool> {
    let val1 = f.u8().ok_or(false)?;
    let val2 = f.u8().ok_or(false)?;
    if val1 == 0xFF && val2 == 0x00 {
        return Err(true);
    }
    if val1 == 0xFE && val2 == 0xB0 {
        f.skip(1).ok_or(false)?;
        pen.push(0, 0, StitchKind::ColourChange);
        return Ok(());
    }
    let (mut jump, mut trim) = (false, false);
    let (x, val2) = if val1 & FLAG_LONG == 0 {
        (signed7(val1), val2)
    } else {
        trim |= val1 & TRIM_CODE != 0;
        jump |= val1 & JUMP_CODE != 0;
        (
            signed12(u16::from(val1) << 8 | u16::from(val2)),
            f.u8().ok_or(false)?,
        )
    };
    let y = if val2 & FLAG_LONG == 0 {
        signed7(val2)
    } else {
        trim |= val2 & TRIM_CODE != 0;
        jump |= val2 & JUMP_CODE != 0;
        signed12(u16::from(val2) << 8 | u16::from(f.u8().ok_or(false)?))
    };
    if jump {
        pen.push(x, -y, StitchKind::Jump);
    } else if trim {
        pen.push(0, 0, StitchKind::Trim);
        pen.push(x, -y, StitchKind::Jump);
    } else {
        pen.push(x, -y, StitchKind::Normal);
    }
    Ok(())
}

/// The PEC block at `pec` of `bytes`, its colours mapped through `chart` (a PES header's threads).
pub(super) fn read_pec(bytes: &[u8], pec: usize, chart: &[ThreadColour]) -> EmbroideryRead {
    let mut f = Cursor::new(bytes, pec);
    let head = (|| {
        f.skip(3 + 16 + 15 + 2 + 12)?;
        let changes = f.u8()?;
        let colour_bytes = f.take(usize::from(changes) + 1)?;
        f.skip(0x1D0 - usize::from(changes))?;
        f.u24_le()?;
        f.skip(0x0B)?;
        Some(threads(colour_bytes, chart))
    })();
    let Some(threads) = head else {
        return Pen::default().finish(Vec::new(), true);
    };
    let mut pen = Pen::default();
    let ended = loop {
        if let Err(ended) = record(&mut f, &mut pen) {
            break ended;
        }
    };
    let mut read = pen.finish(threads, !ended);
    duplicate_colour_as_stop(&mut read);
    read
}

/// pyembroidery's `interpolate_duplicate_color_as_stop`: a colour change to the same thread as
/// the block before is a stop, which Curvyo sews on (Proposal): the change and the repeated
/// thread are left out.
fn duplicate_colour_as_stop(read: &mut EmbroideryRead) {
    let mut thread: usize = 0;
    let mut starting = true;
    let mut last_change = None;
    let mut stops = Vec::new();
    for (at, stitch) in read.stitches.iter().enumerate() {
        match stitch.kind {
            StitchKind::Normal if starting => {
                starting = false;
                let (Some(before), Some(this)) = (
                    thread.checked_sub(1).and_then(|k| read.threads.get(k)),
                    read.threads.get(thread),
                ) else {
                    if thread == 0 && !read.threads.is_empty() {
                        thread += 1;
                        continue;
                    }
                    break;
                };
                match last_change {
                    Some(change) if before.rgb.is_some() && before.rgb == this.rgb => {
                        read.threads.remove(thread);
                        stops.push(change);
                    }
                    _ => thread += 1,
                }
            }
            StitchKind::ColourChange => {
                starting = true;
                last_change = Some(at);
            }
            _ => {}
        }
    }
    for at in stops.into_iter().rev() {
        read.stitches.remove(at);
    }
}
