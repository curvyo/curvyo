// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// `write_jef` is transliterated from pyembroidery `pyembroidery/JefWriter.py` (`write`,
// `write_hoop_edge_distance`) (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46, MIT,
// Copyright (c) 2018 the pyembroidery authors); see `NOTICE.md`.

//! The Janome JEF writer (`specs/0160-embroidery` criteria 119, 120, `adrs.md` EM35): a 116-byte
//! header with counts, hoop and extents, the thread chart indices, then two-byte stitches.

use crate::embroidery::formats::dst::write::{Extents, extents};
use crate::embroidery::formats::jef::hoops::hoop_of;
use crate::embroidery::stitch::{Stitch, TenthMm};
use crate::embroidery::stitch_steps::{Step, steps};
use crate::embroidery::thread_charts::JEF_CHART;
use crate::embroidery::thread_colour::ThreadColour;
use crate::embroidery::thread_match::nearest;

/// The longest step of one JEF record in tenths.
pub const JEF_MAX_STEP: i32 = 127;
/// The header's 14-character date: fixed, so two exports are byte-identical (criterion 119).
const NO_DATE: &[u8; 14] = b"00000000000000";
/// The zero-length jumps that mean a trim (pyembroidery's `trims` setting with `trim_at` 3).
const TRIM_JUMPS: usize = 3;

/// One signed byte of a delta within ±127 (the split keeps every step there).
fn byte(v: i32) -> u8 {
    // invariant: `steps` splits at 127, so `v` is within -127..=127
    i8::try_from(v).unwrap_or(0).to_le_bytes()[0]
}

fn int32(out: &mut Vec<u8>, v: i64) {
    // invariant: counts and tenths of a design stay far inside i32
    out.extend(i32::try_from(v).unwrap_or(i32::MAX).to_le_bytes());
}

/// The JEF index of each of `threads` (one per colour block): the nearest colour of Janome's
/// chart by CIE76 (criterion 120).
#[must_use]
pub fn jef_colours(threads: &[ThreadColour]) -> Vec<u8> {
    threads.iter().map(|&t| nearest(t, &JEF_CHART)).collect()
}

/// The edge distances of a hoop of `half` (half width, half height in tenths) round `e`: left,
/// top, right, bottom, or four -1 when the design leaves the hoop.
fn edges(out: &mut Vec<u8>, half: (i32, i32), e: Extents) {
    let sides = [
        half.0 - e.minus_x,
        half.1 - e.plus_y,
        half.0 - e.plus_x,
        half.1 - e.minus_y,
    ];
    let inside = sides.iter().all(|&d| d >= 0);
    for d in sides {
        int32(out, i64::from(if inside { d } else { -1 }));
    }
}

/// The JEF file of `stitches` sewn in `threads` (one per colour block): the stitch-data offset,
/// the fixed date, the colour and point counts, the hoop code (criterion 120), the extents from
/// the work-area centre (left, top, right, bottom), the edge distances to the 110 x 110, 50 x 50
/// and 140 x 200 hoops and a custom one, the chart indices, then per step a stitch `dx dy`, a jump
/// `80 02 dx dy`, a trim as three zero jumps, a colour change `80 01 00 00`, and `80 10` last.
/// Y counts up in the file, as in the stitch list.
#[must_use]
pub fn write_jef(stitches: &[Stitch], threads: &[ThreadColour]) -> Vec<u8> {
    let steps = steps(stitches, TenthMm::new(JEF_MAX_STEP));
    let colours = jef_colours(threads);
    let count = |pred: fn(&Step) -> bool| steps.iter().filter(|s| pred(s)).count();
    let points = 1
        + count(|s| matches!(s, Step::Stitch(..)))
        + 2 * count(|s| matches!(s, Step::Jump(..) | Step::ColourChange))
        + 2 * TRIM_JUMPS * count(|s| matches!(s, Step::Trim));
    let e = extents(stitches);
    let colour_count = i64::try_from(colours.len()).unwrap_or(0);
    let mut out = Vec::with_capacity(0x74 + colours.len() * 8 + steps.len() * 2);
    int32(&mut out, 0x74 + colour_count * 8);
    int32(&mut out, 0x14);
    out.extend(NO_DATE);
    out.extend([0, 0]);
    int32(&mut out, colour_count);
    int32(&mut out, i64::try_from(points).unwrap_or(0));
    int32(&mut out, i64::from(hoop_of(e).code));
    for side in [e.minus_x, e.plus_y, e.plus_x, e.minus_y] {
        int32(&mut out, i64::from(side));
    }
    edges(&mut out, (550, 550), e);
    edges(&mut out, (250, 250), e);
    edges(&mut out, (700, 1000), e);
    edges(&mut out, (700, 1000), e);
    for &c in &colours {
        int32(&mut out, i64::from(c));
    }
    for _ in &colours {
        int32(&mut out, 0x0D);
    }
    for step in steps {
        match step {
            Step::Stitch(dx, dy) => out.extend([byte(dx), byte(dy)]),
            Step::ColourChange => out.extend([0x80, 0x01, 0, 0]),
            Step::Trim => {
                for _ in 0..TRIM_JUMPS {
                    out.extend([0x80, 0x02, 0, 0]);
                }
            }
            Step::Jump(dx, dy) => out.extend([0x80, 0x02, byte(dx), byte(dy)]),
            Step::End => break,
        }
    }
    out.extend([0x80, 0x10]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embroidery::stitch::{StitchKind, StitchPoint};

    #[test]
    fn the_header_is_116_bytes_and_a_step_up_is_a_positive_second_byte() {
        let s = |x, y, kind| Stitch {
            at: StitchPoint::new(x, y),
            kind,
        };
        let list = [
            s(0, 0, StitchKind::Normal),
            s(1, 2, StitchKind::Normal),
            s(1, 2, StitchKind::End),
        ];
        let red = ThreadColour::rgb(255, 0, 0);
        let bytes = write_jef(&list, &[red]);
        assert_eq!(&bytes[0..4], &(0x74_u32 + 8).to_le_bytes());
        assert_eq!(&bytes[24..28], &1_u32.to_le_bytes(), "one colour");
        assert_eq!(
            &bytes[28..32],
            &3_u32.to_le_bytes(),
            "two stitches and the end"
        );
        assert_eq!(&bytes[32..36], &1_u32.to_le_bytes(), "50 x 50 hoop");
        assert_eq!(&bytes[0x74..0x78], &10_u32.to_le_bytes(), "Red is index 10");
        assert_eq!(&bytes[0x7C..], [0, 0, 1, 2, 0x80, 0x10]);
    }
}
