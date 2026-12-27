// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// `write_pes` and `segments` are transliterated from pyembroidery `pyembroidery/PesWriter.py`
// (`write_version_1`, `write_pes_header_v1`, `write_pes_blocks`, `write_pes_sewsegheader`,
// `get_as_segments_blocks`, `write_pes_embsewseg_segments`) and `pyembroidery/EmbPattern.py`
// (`get_as_command_blocks`) (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46, MIT,
// Copyright (c) 2018 the pyembroidery authors); see `NOTICE.md`.

//! The Brother PES writer (`specs/0160-embroidery` criteria 119, 122, `adrs.md` EM35): version 1
//! as pyembroidery writes it by default (not truncated), one `CEmbOne` with its `CSewSeg`
//! segments, then the PEC block.

use crate::embroidery::formats::pes::pec_write::{bounds, pec_colours, write_pec};
use crate::embroidery::stitch::{Stitch, StitchKind};
use crate::embroidery::thread_colour::ThreadColour;

fn u16le(out: &mut Vec<u8>, v: u16) {
    out.extend(v.to_le_bytes());
}

fn i16le(out: &mut Vec<u8>, v: f64) {
    // invariant: a design's tenths are far inside i16 (Python's `int(v)` truncates)
    #[allow(clippy::cast_possible_truncation)]
    out.extend((v.trunc() as i16).to_le_bytes());
}

fn f32le(out: &mut Vec<u8>, v: f64) {
    #[allow(clippy::cast_possible_truncation)]
    out.extend((v as f32).to_le_bytes());
}

fn string16(out: &mut Vec<u8>, text: &str) {
    // invariant: the two names are seven bytes
    u16le(out, u16::try_from(text.len()).unwrap_or(0));
    out.extend(text.bytes());
}

/// A `CSewSeg` segment: its points, its thread's PEC index and its flag (0 sew, 1 jump).
type Segment = (Vec<(f64, f64)>, u8, u16);

/// The segments of `stitches` as pyembroidery cuts them: each run of needle points with its
/// thread's index and flag 0, each run of jumps as the line from the last needle point to its
/// end with flag 1; a colour change moves to the next thread, trims and the end add nothing.
/// Points are in pyembroidery's frame (Y down) less `adjust`.
fn segments(stitches: &[Stitch], colours: &[u8], adjust: (f64, f64)) -> Vec<Segment> {
    let at = |s: &Stitch| {
        (
            f64::from(s.at.x.get()) - adjust.0,
            -f64::from(s.at.y.get()) - adjust.1,
        )
    };
    let mut thread = 0;
    let mut code = colours.first().copied().unwrap_or(0);
    let mut sewn_to = (-adjust.0, -adjust.1);
    let mut out = Vec::new();
    for run in stitches.chunk_by(|a, b| a.kind == b.kind) {
        match run[0].kind {
            StitchKind::Jump => {
                // invariant: chunk_by yields no empty run
                let last = run.last().map_or(sewn_to, at);
                out.push((vec![sewn_to, last], code, 1));
            }
            StitchKind::ColourChange => {
                thread += 1;
                code = colours.get(thread).copied().unwrap_or(code);
            }
            StitchKind::Normal => {
                let points: Vec<(f64, f64)> = run.iter().map(at).collect();
                sewn_to = points[points.len() - 1];
                out.push((points, code, 0));
            }
            StitchKind::Trim | StitchKind::End => {}
        }
    }
    out
}

/// The `CEmbOne` head: its frame, its transform onto a 130 x 180 mm hoop and the design's size,
/// then the place of the section count, which is returned.
fn sew_seg_header(out: &mut Vec<u8>, width: f64, height: f64) -> usize {
    out.extend([0; 16]);
    let trans_x = 350.0 + 1300.0 / 2.0 + -width / 2.0;
    let trans_y = 100.0 + height + 1800.0 / 2.0 + -height / 2.0;
    for v in [1.0, 0.0, 0.0, 1.0, trans_x, trans_y] {
        f32le(out, v);
    }
    u16le(out, 1);
    u16le(out, 0);
    u16le(out, 0);
    i16le(out, width);
    i16le(out, height);
    out.extend([0; 8]);
    let place = out.len();
    u16le(out, 0);
    place
}

/// The PES version 1 file of `stitches` sewn in `threads` (one per colour block) labelled `name`:
/// `#PES0001`, the PEC block's offset, the version 1 head, one `CEmbOne` with the `CSewSeg`
/// segments and the colour log, then the PEC block ([`write_pec`]).
#[must_use]
pub fn write_pes(name: &str, stitches: &[Stitch], threads: &[ThreadColour]) -> Vec<u8> {
    let (left, top, right, bottom) = bounds(stitches);
    let colours = pec_colours(threads);
    let mut out = Vec::with_capacity(2048 + stitches.len() * 6);
    out.extend(b"#PES0001");
    out.extend([0; 4]);
    u16le(&mut out, 0x01);
    u16le(&mut out, 0x01);
    if stitches.is_empty() {
        u16le(&mut out, 0);
        u16le(&mut out, 0);
        u16le(&mut out, 0);
    } else {
        u16le(&mut out, 1);
        u16le(&mut out, 0xFFFF);
        u16le(&mut out, 0);
        string16(&mut out, "CEmbOne");
        let place = sew_seg_header(&mut out, right - left, bottom - top);
        u16le(&mut out, 0xFFFF);
        u16le(&mut out, 0);
        string16(&mut out, "CSewSeg");
        let mut log: Vec<(u16, u8)> = Vec::new();
        let mut section = 0_u16;
        for (points, code, flag) in segments(stitches, &colours, (left, bottom)) {
            if section > 0 {
                u16le(&mut out, 0x8003);
            }
            if log.last().is_none_or(|&(_, c)| c != code) {
                log.push((section, code));
            }
            u16le(&mut out, flag);
            u16le(&mut out, u16::from(code));
            u16le(&mut out, u16::try_from(points.len()).unwrap_or(u16::MAX));
            for (x, y) in points {
                i16le(&mut out, x);
                i16le(&mut out, y);
            }
            section += 1;
        }
        u16le(&mut out, u16::try_from(log.len()).unwrap_or(0));
        for (at, code) in log {
            u16le(&mut out, at);
            u16le(&mut out, u16::from(code));
        }
        out[place..place + 2].copy_from_slice(&section.to_le_bytes());
        u16le(&mut out, 0);
        u16le(&mut out, 0);
    }
    let pec = u32::try_from(out.len()).unwrap_or(0).to_le_bytes();
    out[8..12].copy_from_slice(&pec);
    out.extend(write_pec(name, stitches, threads));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embroidery::stitch::StitchPoint;

    #[test]
    fn version_1_points_to_its_pec_block_and_writes_y_down_segments() {
        let s = |x, y, kind| Stitch {
            at: StitchPoint::new(x, y),
            kind,
        };
        let list = [
            s(0, 50, StitchKind::Jump),
            s(0, 50, StitchKind::Normal),
            s(10, 60, StitchKind::Normal),
            s(10, 60, StitchKind::End),
        ];
        let bytes = write_pes("Page", &list, &[ThreadColour::rgb(255, 255, 0)]);
        assert_eq!(&bytes[..8], b"#PES0001");
        let pec = usize::try_from(u32::from_le_bytes(bytes[8..12].try_into().unwrap())).unwrap();
        assert_eq!(&bytes[pec..pec + 4], b"LA:P");
        // The needle segment (flag 0, Yellow 13, two points): the second 10 right, 10 up.
        let flag0 = bytes.windows(6).position(|w| w == [0, 0, 13, 0, 2, 0]);
        let at = flag0.unwrap() + 6;
        let point = |k: usize| i16::from_le_bytes([bytes[at + k], bytes[at + k + 1]]);
        assert_eq!((point(0), point(2)), (0, 0));
        assert_eq!((point(4), point(6)), (10, -10), "Y down: up is minus");
    }
}
