// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// `write_vp3` is transliterated from pyembroidery `pyembroidery/Vp3Writer.py` (`write`,
// `write_file`, `write_design_block`, `write_vp3_colorblock`, `vp3_write_thread`,
// `write_stitches_block`) (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46, MIT,
// Copyright (c) 2018 the pyembroidery authors); see `NOTICE.md`.

//! The Pfaff VP3 writer (`specs/0160-embroidery` criteria 128, 129, `adrs.md` EM35): nested
//! blocks with their lengths, the producer text the caller passes, one colour block per thread with its
//! RGB and name, and the needle points relative to the block's start; jumps are not written.

use crate::embroidery::formats::pes::pec_write::bounds;
use crate::embroidery::stitch::{Stitch, TenthMm};
use crate::embroidery::stitch_steps::{Record, Step, records, steps_split};
use crate::embroidery::thread_colour::ThreadColour;

/// The longest needle step pyembroidery splits a VP3 stitch at, in tenths.
pub const VP3_MAX_STITCH: i32 = 255;
/// The longest jump pyembroidery splits a VP3 travel at, in tenths.
pub const VP3_MAX_JUMP: i32 = 3200;

fn int16(out: &mut Vec<u8>, v: i32) {
    // invariant: steps and counts of a design stay inside i16 (the split keeps steps there)
    out.extend(i16::try_from(v).unwrap_or(0).to_be_bytes());
}

fn int32(out: &mut Vec<u8>, v: i64) {
    // invariant: hundredths of tenths of a design stay far inside i32
    out.extend(i32::try_from(v).unwrap_or(0).to_be_bytes());
}

/// pyembroidery's `int` of a float: towards zero.
#[allow(clippy::cast_possible_truncation)]
fn int(v: f64) -> i64 {
    // invariant: tenths of a design, far inside i64
    v as i64
}

/// A string as a 16-bit length of UTF-16 bytes and the text (`vp3_write_string_16`).
fn string16(out: &mut Vec<u8>, text: &str) {
    let units: Vec<u16> = text.encode_utf16().collect();
    int16(out, i32::try_from(units.len() * 2).unwrap_or(0));
    for unit in units {
        out.extend(unit.to_be_bytes());
    }
}

/// A string as a 16-bit length and its bytes (`vp3_write_string_8`; printable ASCII only).
fn string8(out: &mut Vec<u8>, text: &str) {
    int16(out, i32::try_from(text.len()).unwrap_or(0));
    out.extend(text.as_bytes());
}

/// Opens a block of `tag`: its tag bytes and a length placeholder; returns where it is.
fn open(out: &mut Vec<u8>, tag: [u8; 3]) -> usize {
    out.extend(tag);
    out.extend([0; 4]);
    out.len() - 4
}

/// Closes the block whose length sits at `at`: the bytes after the length (`vp3_patch_byte_offset`).
fn close(out: &mut [u8], at: usize) {
    let length = out.len() - at - 4;
    out[at..at + 4].copy_from_slice(&u32::try_from(length).unwrap_or(0).to_be_bytes());
}

/// `name` as a thread name: printable ASCII, others as spaces (criterion 129).
fn ascii(name: &str) -> String {
    name.chars()
        .map(|c| if (' '..='~').contains(&c) { c } else { ' ' })
        .collect()
}

/// The VP3 file of `stitches` sewn in `threads` named `names` (one each per colour block).
#[must_use]
pub fn write_vp3(
    producer: &str,
    stitches: &[Stitch],
    threads: &[ThreadColour],
    names: &[String],
) -> Vec<u8> {
    let list = records(&steps_split(
        stitches,
        TenthMm::new(VP3_MAX_STITCH),
        TenthMm::new(VP3_MAX_JUMP),
    ));
    let blocks = split_blocks(&list);
    let mut out = Vec::with_capacity(256 + list.len() * 2);
    let bounds = bounds(stitches);
    let file = file_header(&mut out, producer, bounds, &list, blocks.len());
    let (design, centre) = design_header(&mut out, producer, bounds, blocks.len());
    for (index, block) in blocks.iter().enumerate() {
        let thread = threads
            .get(index)
            .copied()
            .unwrap_or(ThreadColour::rgb(0, 0, 0));
        let name = names.get(index).map_or_else(String::new, |n| ascii(n));
        colour_block(&mut out, index == 0, centre, block, thread, &name);
    }
    close(&mut out, design);
    close(&mut out, file);
    out
}

/// The colour blocks: each from its colour change (the first from the start) to the next.
fn split_blocks(list: &[Record]) -> Vec<&[Record]> {
    let mut blocks: Vec<&[Record]> = Vec::new();
    let mut start = 0;
    for (pos, r) in list.iter().enumerate() {
        if r.step == Step::ColourChange {
            blocks.push(&list[start..pos]);
            start = pos;
        }
    }
    blocks.push(&list[start..]);
    blocks
}

/// The file header up to the opening of the file block: producer, extents, counts. Returns the
/// file block's length position.
fn file_header(
    out: &mut Vec<u8>,
    producer: &str,
    (left, top, right, bottom): (f64, f64, f64, f64),
    list: &[Record],
    block_count: usize,
) -> usize {
    out.extend(b"%vsm%");
    out.push(0);
    string16(out, producer);
    let file = open(out, [0, 2, 0]);
    string16(out, "");
    int32(out, int(right * 100.0));
    int32(out, int(top * -100.0));
    int32(out, int(left * 100.0));
    int32(out, int(bottom * -100.0));
    let ends = list.iter().filter(|r| r.step == Step::End).count();
    int32(out, i64::try_from(list.len() - ends).unwrap_or(0));
    out.push(0);
    out.push(u8::try_from(block_count).unwrap_or(u8::MAX));
    out.extend([12, 0, 1]);
    file
}

/// The design block's header up to its colour blocks: the centre, the half extents, the producer
/// and the block count. Returns the design block's length position and the design's centre.
fn design_header(
    out: &mut Vec<u8>,
    producer: &str,
    (left, top, right, bottom): (f64, f64, f64, f64),
    block_count: usize,
) -> (usize, (f64, f64)) {
    let design = open(out, [0, 3, 0]);
    let (width, height) = (right - left, bottom - top);
    let (half_width, half_height) = (width / 2.0, height / 2.0);
    let (center_x, center_y) = (right - half_width, bottom - half_height);
    int32(out, int(center_x) * 100);
    int32(out, int(center_y) * -100);
    out.extend([0, 0, 0]);
    int32(out, int(half_width) * -100);
    int32(out, int(half_width) * 100);
    int32(out, int(half_height) * -100);
    int32(out, int(half_height) * 100);
    int32(out, int(width) * 100);
    int32(out, int(height) * 100);
    string16(out, "");
    out.extend([0x64, 0x64]);
    for v in [4096, 0, 0, 4096] {
        int32(out, v);
    }
    out.extend(b"xxPP\x01\x00");
    string16(out, producer);
    int16(out, i32::try_from(block_count).unwrap_or(0));
    (design, (center_x, center_y))
}

/// One colour block (`write_vp3_colorblock`): its start from the centre, its thread, its shift
/// and its stitches.
fn colour_block(
    out: &mut Vec<u8>,
    first: bool,
    (center_x, center_y): (f64, f64),
    block: &[Record],
    thread: ThreadColour,
    name: &str,
) {
    let at = open(out, [0, 5, 0]);
    let (first_x, first_y) = match block.first() {
        Some(r) if !first => (r.x, r.y),
        _ => (0, 0),
    };
    let (last_x, last_y) = block.last().map_or((0, 0), |r| (r.x, r.y));
    int32(out, int(f64::from(first_x) - center_x) * 100);
    int32(out, int(-(f64::from(first_y) - center_y)) * 100);
    out.extend([1, 0]);
    let (r, g, b) = thread.channels();
    out.extend([r, g, b]);
    out.extend([0, 0, 0, 5, 0x28]);
    string8(out, "");
    string8(out, name);
    string8(out, "");
    int32(out, i64::from(last_x - first_x) * 100);
    int32(out, -i64::from(last_y - first_y) * 100);
    let stitches = open(out, [0, 1, 0]);
    out.extend([0x0A, 0xF6, 0x00]);
    stitch_records(out, block, (first_x, first_y));
    close(out, stitches);
    out.push(0);
    close(out, at);
}

/// The stitch records of one block, each a step from the last position (starting at `from`).
fn stitch_records(out: &mut Vec<u8>, block: &[Record], from: (i32, i32)) {
    let (mut last_x, mut last_y) = from;
    for r in block {
        match r.step {
            Step::End => {
                // The machine does not trim by itself: the end is a trim.
                out.extend([0x80, 0x03]);
                break;
            }
            Step::Trim => {
                out.extend([0x80, 0x03]);
                continue;
            }
            Step::ColourChange | Step::Jump(..) => continue,
            Step::Stitch(..) => {}
        }
        let (dx, dy) = (r.x - last_x, r.y - last_y);
        (last_x, last_y) = (r.x, r.y);
        if (-127..=127).contains(&dx) && (-127..=127).contains(&dy) {
            out.extend([dx.to_le_bytes()[0], dy.to_le_bytes()[0]]);
        } else {
            out.extend([0x80, 0x01]);
            int16(out, dx);
            int16(out, dy);
            out.extend([0x80, 0x02]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embroidery::stitch::{StitchKind, StitchPoint};

    #[test]
    fn the_header_names_the_producer_and_a_thread_its_rgb_and_name() {
        let s = |x, y, kind| Stitch {
            at: StitchPoint::new(x, y),
            kind,
        };
        let list = [s(10, 5, StitchKind::Normal), s(10, 5, StitchKind::End)];
        let red = ThreadColour::rgb(200, 16, 46);
        let bytes = write_vp3("Sewing", &list, &[red], &["Fill 1 ä".to_owned()]);
        assert_eq!(&bytes[..6], b"%vsm%\0");
        assert_eq!(&bytes[6..8], [0, 12], "12 bytes of UTF-16");
        assert_eq!(&bytes[8..20], b"\0S\0e\0w\0i\0n\0g");
        let thread = [1, 0, 200, 16, 46, 0, 0, 0, 5, 0x28, 0, 0, 0, 8];
        let at = bytes.windows(14).position(|w| w == thread).unwrap();
        assert_eq!(&bytes[at + 14..at + 22], b"Fill 1  ");
        assert!(
            bytes.windows(4).any(|w| w == [10, 0xFB, 0x80, 0x03]),
            "Y down"
        );
    }
}
