// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// `write_u01` is transliterated from pyembroidery `pyembroidery/U01Writer.py` (`write`)
// (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46, MIT, Copyright (c) 2018 the
// pyembroidery authors); see `NOTICE.md`.

//! The Barudan U01 writer (`specs/0160-embroidery` criteria 128, 130, `adrs.md` EM35): a 256-byte
//! header with the extents and the count, then three bytes a record; a colour change is a needle
//! set and no colours are written.

use crate::embroidery::formats::pes::pec_write::bounds;
use crate::embroidery::stitch::{Stitch, TenthMm};
use crate::embroidery::stitch_steps::{Record, Step, records, steps};

/// The longest step of one U01 record in tenths.
pub const U01_MAX_STEP: i32 = 127;
/// The needles pyembroidery's encoder cycles through for the needle sets (`needle_count`).
const NEEDLES: u8 = 5;

fn int16(out: &mut Vec<u8>, v: f64) {
    // invariant: tenths of a design stay far inside i16; `as` truncates as Python's `int`
    #[allow(clippy::cast_possible_truncation)]
    out.extend((v as i16).to_le_bytes());
}

/// One U01 record of the command bits `code` and the step `dx`, `dy` (Y down).
fn record(out: &mut Vec<u8>, code: u8, dx: i32, dy: i32) {
    let mut cmd = 0x80 | code;
    if dy >= 0 {
        cmd |= 0x40;
    }
    if dx <= 0 {
        cmd |= 0x20;
    }
    // invariant: `steps` splits at 127, so both are within 0..=127
    let byte = |v: i32| u8::try_from(v.unsigned_abs()).unwrap_or(0x7F);
    out.extend([cmd, byte(dy), byte(dx)]);
}

/// The U01 file of `stitches`: 128 `0` characters, the extents (left, -bottom, right, -top in
/// pyembroidery's Y-down frame), the record count and the last position, zeros to 256 bytes,
/// then per record a stitch, a jump (`01`), a trim (`07`) or a needle set (`08` plus the needle,
/// 1 to 5 in turn, one before the first stitch and one at each colour change, as pyembroidery's
/// encoder writes a colour change for U01), and `F8 00 00` last.
#[must_use]
pub fn write_u01(stitches: &[Stitch]) -> Vec<u8> {
    let mut list = Vec::with_capacity(stitches.len() + 8);
    let mut needle = 1;
    list.push(Record {
        x: 0,
        y: 0,
        step: Step::ColourChange,
    });
    list.extend(records(&steps(stitches, TenthMm::new(U01_MAX_STEP))));
    let mut out = Vec::with_capacity(0x100 + list.len() * 3);
    out.extend([b'0'; 0x80]);
    let (left, top, right, bottom) = bounds(stitches);
    int16(&mut out, left);
    int16(&mut out, -bottom);
    int16(&mut out, right);
    int16(&mut out, -top);
    out.extend(0_i32.to_le_bytes());
    // invariant: a design's record count stays far inside i32
    out.extend(
        i32::try_from(list.len() + 1)
            .unwrap_or(i32::MAX)
            .to_le_bytes(),
    );
    let end_at = list.last().copied().unwrap_or(list[0]);
    int16(&mut out, f64::from(end_at.x));
    int16(&mut out, f64::from(-end_at.y));
    out.resize(0x100, 0);
    let (mut xx, mut yy) = (0, 0);
    for r in &list {
        let (dx, dy) = (r.x - xx, r.y - yy);
        (xx, yy) = (r.x, r.y);
        match r.step {
            Step::Stitch(..) => record(&mut out, 0x00, dx, dy),
            Step::Jump(..) => record(&mut out, 0x01, dx, dy),
            Step::Trim => record(&mut out, 0x07, dx, dy),
            Step::ColourChange => {
                record(&mut out, 0x08 + needle, dx, dy);
                needle = needle % NEEDLES + 1;
            }
            Step::End => break,
        }
    }
    out.extend([0xF8, 0x00, 0x00]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embroidery::stitch::{StitchKind, StitchPoint};

    #[test]
    fn records_carry_their_signs_in_the_command_and_a_needle_set_comes_first() {
        let s = |x, y, kind| Stitch {
            at: StitchPoint::new(x, y),
            kind,
        };
        let list = [
            s(10, 5, StitchKind::Normal),
            s(10, 5, StitchKind::ColourChange),
            s(10, 5, StitchKind::End),
        ];
        let bytes = write_u01(&list);
        assert_eq!(&bytes[..0x80], [b'0'; 0x80]);
        assert_eq!(bytes.len(), 0x100 + 3 * 3 + 3);
        // The needle set 1, then the stitch right and up (Y down -5: the 0x40 bit off).
        assert_eq!(&bytes[0x100..0x106], [0xE9, 0, 0, 0x80, 5, 10]);
        assert_eq!(&bytes[0x106..0x109], [0xEA, 0, 0], "needle 2");
        assert_eq!(&bytes[bytes.len() - 3..], [0xF8, 0, 0]);
    }
}
