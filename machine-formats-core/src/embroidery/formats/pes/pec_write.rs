// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// `write_pec` and `encode` are transliterated from pyembroidery `pyembroidery/PecWriter.py`
// (`write_pec`, `write_pec_header`, `write_pec_block`, `write_value`, `pec_encode`)
// (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46, MIT, Copyright (c) 2018 the
// pyembroidery authors); see `NOTICE.md`.

//! The PEC block of a PES file (`specs/0160-embroidery` criterion 122, `adrs.md` EM35): the
//! 512-byte head with the label and the palette indices, the stitch block and the thumbnails.

use crate::embroidery::formats::pes::pec_thumbnail::{Bounds, thumbnails};
use crate::embroidery::stitch::{Stitch, StitchKind, TenthMm};
use crate::embroidery::stitch_steps::{Step, steps};
use crate::embroidery::thread_charts::PEC_CHART;
use crate::embroidery::thread_colour::ThreadColour;
use crate::embroidery::thread_match::nearest;

/// The longest step of the long form in tenths.
pub const PEC_MAX_STEP: i32 = 2047;
const JUMP_CODE: u16 = 0x10;
const TRIM_CODE: u16 = 0x20;

/// The PEC palette index of each of `threads` (one per colour block): the nearest of the 64 PEC
/// colours by CIE76 (criteria 120, 122).
#[must_use]
pub fn pec_colours(threads: &[ThreadColour]) -> Vec<u8> {
    threads.iter().map(|&t| nearest(t, &PEC_CHART)).collect()
}

/// The needle points' bounds in pyembroidery's frame (Y down): left, top, right, bottom; zeros
/// without a needle point.
pub(crate) fn bounds(stitches: &[Stitch]) -> Bounds {
    let mut needles = stitches.iter().filter(|s| s.kind == StitchKind::Normal);
    let Some(first) = needles.next() else {
        return (0.0, 0.0, 0.0, 0.0);
    };
    let at = |s: &Stitch| (f64::from(s.at.x.get()), -f64::from(s.at.y.get()));
    let (x, y) = at(first);
    needles.fold((x, y, x, y), |(l, t, r, b), s| {
        let (x, y) = at(s);
        (l.min(x), t.min(y), r.max(x), b.max(y))
    })
}

/// The label: printable ASCII of `name`, others as spaces, cut to 16 characters and padded.
fn label(name: &str) -> String {
    let text: String = name
        .chars()
        .map(|c| if c.is_ascii_graphic() { c } else { ' ' })
        .take(16)
        .collect();
    format!("LA:{text:<16}\r")
}

/// One coordinate: seven bits within -63..=62 unless `long`, else twelve bits with `flag`.
fn value(out: &mut Vec<u8>, v: i32, long: bool, flag: u16) {
    if !long && -64 < v && v < 63 {
        out.push(v.to_le_bytes()[0] & 0x7F);
    } else {
        // invariant: masked to twelve bits, so it fits
        let bits = u16::try_from(v & 0x0FFF).unwrap_or(0) | 0x8000 | (flag << 8);
        out.extend(bits.to_be_bytes());
    }
}

/// The stitch records (Y down in the file): a stitch short or long, a jump in the long form with
/// the jump code, the first jump after a trim with the trim code instead (Proposal: pyembroidery
/// marks every jump after the first one so), a colour change `FE B0` and `02`/`01` in turn, the end
/// `FF`.
fn encode(out: &mut Vec<u8>, stitches: &[Stitch]) {
    let mut jumping = true;
    let mut trimmed = false;
    let mut colour_two = true;
    for step in steps(stitches, TenthMm::new(PEC_MAX_STEP)) {
        match step {
            Step::Stitch(dx, dy) => {
                if trimmed {
                    value(out, 0, true, TRIM_CODE);
                    value(out, 0, true, TRIM_CODE);
                    trimmed = false;
                }
                if jumping {
                    if dx != 0 && dy != 0 {
                        value(out, 0, false, 0);
                        value(out, 0, false, 0);
                    }
                    jumping = false;
                }
                value(out, dx, false, 0);
                value(out, -dy, false, 0);
            }
            Step::Jump(dx, dy) => {
                jumping = true;
                let flag = if trimmed { TRIM_CODE } else { JUMP_CODE };
                trimmed = false;
                value(out, dx, true, flag);
                value(out, -dy, true, flag);
            }
            Step::ColourChange => {
                if jumping {
                    value(out, 0, false, 0);
                    value(out, 0, false, 0);
                    jumping = false;
                }
                out.extend([0xFE, 0xB0, if colour_two { 0x02 } else { 0x01 }]);
                colour_two = !colour_two;
            }
            Step::Trim => trimmed = true,
            Step::End => {
                out.push(0xFF);
                break;
            }
        }
    }
}

fn int16(out: &mut Vec<u8>, v: f64) {
    // invariant: a design's size in tenths is far inside u16 (Python's `int(round(v))`)
    #[allow(clippy::cast_possible_truncation)]
    let v = v.round_ties_even() as i64;
    out.extend(u16::try_from(v).unwrap_or(0).to_le_bytes());
}

/// The PEC block of `stitches` sewn in `threads` (one per colour block) labelled `name`: the
/// 512-byte head (label, icon size, the colour count less one and the palette indices), the stitch
/// block with its length and the design's size, then the thumbnails (criterion 122).
#[must_use]
pub fn write_pec(name: &str, stitches: &[Stitch], threads: &[ThreadColour]) -> Vec<u8> {
    let b = bounds(stitches);
    let colours = pec_colours(threads);
    let mut out = Vec::with_capacity(1024 + stitches.len() * 2);
    out.extend(label(name).bytes());
    out.extend([0x20; 12]);
    out.extend([0xFF, 0x00, 48 / 8, 38]);
    out.extend([0x20; 12]);
    // invariant: a plan has far fewer than 255 colour blocks
    out.push(u8::try_from(colours.len().saturating_sub(1)).unwrap_or(u8::MAX));
    out.extend(&colours);
    out.resize(512, 0x20);
    let start = out.len();
    out.extend([0x00, 0x00, 0, 0, 0, 0x31, 0xFF, 0xF0]);
    int16(&mut out, b.2 - b.0);
    int16(&mut out, b.3 - b.1);
    out.extend(0x1E0_u16.to_le_bytes());
    out.extend(0x1B0_u16.to_le_bytes());
    encode(&mut out, stitches);
    let length = u32::try_from(out.len() - start).unwrap_or(0).to_le_bytes();
    out[start + 2..start + 5].copy_from_slice(&length[..3]);
    out.extend(thumbnails(stitches, b));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embroidery::stitch::StitchPoint;

    #[test]
    fn values_take_the_short_or_long_form_and_y_points_down() {
        let mut out = Vec::new();
        value(&mut out, -1, false, 0);
        value(&mut out, 63, false, 0);
        value(&mut out, -300, true, JUMP_CODE);
        assert_eq!(out, [0x7F, 0x80, 0x3F, 0x9E, 0xD4]);
        let s = |x, y, kind| Stitch {
            at: StitchPoint::new(x, y),
            kind,
        };
        let mut out = Vec::new();
        encode(
            &mut out,
            &[
                s(0, 0, StitchKind::Normal),
                s(0, 5, StitchKind::Normal),
                s(0, 5, StitchKind::Trim),
                s(0, 105, StitchKind::Jump),
                s(0, 105, StitchKind::Normal),
                s(0, 105, StitchKind::End),
            ],
        );
        assert_eq!(
            out,
            [0, 0, 0, 0x7B, 0xA0, 0x00, 0xAF, 0x9C, 0, 0, 0xFF],
            "up 5 is -5; the jump after the trim carries the trim code"
        );
    }

    #[test]
    fn the_head_is_512_bytes_with_the_label_cut_to_16() {
        let s = |x, y, kind| Stitch {
            at: StitchPoint::new(x, y),
            kind,
        };
        let list = [s(0, 0, StitchKind::Normal), s(10, 0, StitchKind::Normal)];
        let bytes = write_pec(
            "A page name of twenty",
            &list,
            &[ThreadColour::rgb(255, 255, 0)],
        );
        assert_eq!(&bytes[..20], b"LA:A page name of t\r");
        assert_eq!(&bytes[48..50], [0, 13], "one colour, PEC Yellow");
        assert_eq!(bytes[50], 0x20);
        assert_eq!(&bytes[512 + 8..512 + 10], 10_u16.to_le_bytes());
    }
}
