// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// `write_xxx` is transliterated from pyembroidery `pyembroidery/XxxWriter.py` (`write`,
// `write_xxx_header_b`, `write_xxx_stitches`, `write_xxx_colors`)
// (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46, MIT, Copyright (c) 2018 the
// pyembroidery authors); see `NOTICE.md`.

//! The Singer XXX writer (`specs/0160-embroidery` criteria 128, 130, `adrs.md` EM35): a 256-byte
//! header with counts and extents, the stitch records, then the colour table as RGB.

use crate::embroidery::formats::pes::pec_write::bounds;
use crate::embroidery::stitch::{Stitch, TenthMm};
use crate::embroidery::stitch_steps::{Record, Step, records, steps};
use crate::embroidery::thread_colour::ThreadColour;

/// The longest step of one XXX record in tenths.
pub const XXX_MAX_STEP: i32 = 124;
/// The colour slots of the table before its end mark.
const COLOUR_SLOTS: usize = 21;

fn int16(out: &mut Vec<u8>, v: i32) {
    // invariant: tenths of a design stay far inside i16
    out.extend(i16::try_from(v).unwrap_or(0).to_le_bytes());
}

fn int32(out: &mut Vec<u8>, v: usize) {
    // invariant: counts and offsets of a design stay far inside u32
    out.extend(u32::try_from(v).unwrap_or(u32::MAX).to_le_bytes());
}

/// The low byte of `v`, as pyembroidery's `write_int_8`.
fn int8(v: i32) -> u8 {
    v.to_le_bytes()[0]
}

/// The XXX file of `stitches` sewn in `threads` (one per colour block): the header with the record
/// count, the colour count, width and height, the last position and the left and bottom
/// extents; the offset of the colour table; per record a stitch `dx dy` (`7D` and two 16-bit
/// values when a step reaches 124), a jump `7F 01`, a trim `7F 03`, a colour change `7F 08`;
/// then `7F 7F 02 14` and the colours as `00 R G B`, padded to 21, and `00 FF FF FF 00 01`.
/// Y counts up in the file.
#[must_use]
pub fn write_xxx(stitches: &[Stitch], threads: &[ThreadColour]) -> Vec<u8> {
    let list = records(&steps(stitches, TenthMm::new(XXX_MAX_STEP)));
    let mut out = Vec::with_capacity(0x104 + list.len() * 2 + 100);
    header(&mut out, stitches, &list, threads.len());
    let place = out.len() - 4;
    stitch_records(&mut out, &list);
    let end = out.len();
    out[place..place + 4].copy_from_slice(&u32::try_from(end).unwrap_or(0).to_le_bytes());
    colour_table(&mut out, threads);
    out
}

/// The 256-byte header: record count, colour count, extents, last position and, last, the zero
/// placeholder of the colour table's offset (the four bytes before the records).
fn header(out: &mut Vec<u8>, stitches: &[Stitch], list: &[Record], colours: usize) {
    out.resize(0x17, 0);
    int32(out, list.len().saturating_sub(1));
    out.resize(out.len() + 0x0C, 0);
    int32(out, colours);
    int16(out, 0);
    let (left, top, right, bottom) = bounds(stitches);
    // invariant: whole tenths; `as` truncates as Python's `int`
    #[allow(clippy::cast_possible_truncation)]
    let int = |v: f64| v as i32;
    int16(out, int(right - left));
    int16(out, int(bottom - top));
    let end_at = list.last().map_or((0, 0), |r| (r.x, r.y));
    int16(out, end_at.0);
    int16(out, -end_at.1);
    int16(out, int(-left));
    int16(out, int(bottom));
    out.resize(out.len() + 0x42 + 4 + 0x73, 0);
    int16(out, 0x20);
    out.resize(out.len() + 0x08, 0);
    int32(out, 0);
}

/// The records: each a step from the last position.
fn stitch_records(out: &mut Vec<u8>, list: &[Record]) {
    let (mut xx, mut yy) = (0, 0);
    for r in list {
        let (dx, dy) = (r.x - xx, r.y - yy);
        (xx, yy) = (r.x, r.y);
        match r.step {
            Step::ColourChange => out.extend([0x7F, 0x08, int8(dx), int8(-dy)]),
            Step::End => break,
            Step::Stitch(..) if -124 < dx && dx < 124 && -124 < dy && dy < 124 => {
                out.extend([int8(dx), int8(-dy)]);
            }
            Step::Stitch(..) => {
                out.push(0x7D);
                int16(out, dx);
                int16(out, -dy);
            }
            Step::Trim => out.extend([0x7F, 0x03, int8(dx), int8(-dy)]),
            Step::Jump(..) => out.extend([0x7F, 0x01, int8(dx), int8(-dy)]),
        }
    }
}

/// The end mark, the colours as `00 R G B` padded to the slots, and the table's close.
fn colour_table(out: &mut Vec<u8>, threads: &[ThreadColour]) {
    out.extend([0x7F, 0x7F, 0x02, 0x14, 0x00, 0x00]);
    for thread in threads {
        let (r, g, b) = thread.channels();
        out.extend([0, r, g, b]);
    }
    out.resize(
        out.len() + 4 * COLOUR_SLOTS.saturating_sub(threads.len()),
        0,
    );
    out.extend(0xFFFF_FF00_u32.to_le_bytes());
    out.extend([0x00, 0x01]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embroidery::stitch::{StitchKind, StitchPoint};

    #[test]
    fn the_colour_table_follows_the_end_mark_and_the_offset_points_there() {
        let s = |x, y, kind| Stitch {
            at: StitchPoint::new(x, y),
            kind,
        };
        let list = [s(10, 5, StitchKind::Normal), s(10, 5, StitchKind::End)];
        let red = ThreadColour::rgb(200, 16, 46);
        let bytes = write_xxx(&list, &[red]);
        assert_eq!(&bytes[0xFC..0x100], 0x102_u32.to_le_bytes());
        assert_eq!(&bytes[0x100..0x102], [10, 5], "Y up in the file");
        assert_eq!(&bytes[0x102..0x108], [0x7F, 0x7F, 0x02, 0x14, 0, 0]);
        assert_eq!(&bytes[0x108..0x10C], [0, 200, 16, 46]);
        assert_eq!(bytes.len(), 0x10C + 20 * 4 + 6);
    }
}
