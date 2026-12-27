// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// Transliterated from pyembroidery `pyembroidery/PesReader.py` (`read`, `read_pes_string`,
// `read_pes_metadata`, `read_pes_thread`, `read_pes_header_version_*`), commit c16d1b46, MIT,
// Copyright (c) 2018 the pyembroidery authors; see `NOTICE.md`.

//! The PES reader (`specs/0160-embroidery` criteria 134, 138, `adrs.md` EM44): the version's
//! header for its threads (versions 5 to 10 list them), then the PEC block it points to.

use super::pec_read::read_pec;
use crate::embroidery::read::{Cursor, EmbroideryRead, Pen};
use crate::embroidery::thread_colour::ThreadColour;

/// The bytes skipped around a header's strings, per version (`read_pes_header_version_*`): after
/// the metadata, before the first extra string, before the second (or `None`), and before the
/// three counts.
fn layout(magic: &[u8]) -> Option<(usize, Option<usize>, usize)> {
    Some(match magic {
        b"#PES0050" | b"#PES0055" | b"#PES0056" => (24, None, 24),
        b"#PES0060" | b"#PES0070" => (36, None, 24),
        b"#PES0080" => (38, None, 26),
        b"#PES0090" => (14, Some(30), 34),
        b"#PES0100" => (14, Some(38), 34),
        _ => return None,
    })
}

/// pyembroidery's `read_pes_string`: a length byte and that many bytes.
fn skip_string(f: &mut Cursor<'_>) -> Option<()> {
    let n = f.u8()?;
    f.skip(usize::from(n))
}

/// The threads of a version 5 to 10 header from just after the PEC offset; empty when the header
/// has programmable fills, motifs or feather patterns, as pyembroidery stops there.
fn header_threads(f: &mut Cursor<'_>, magic: &[u8]) -> Option<Vec<ThreadColour>> {
    let (first, second, counts) = layout(magic)?;
    f.skip(4)?;
    for _ in 0..5 {
        skip_string(f)?;
    }
    f.skip(first)?;
    skip_string(f)?;
    if let Some(second) = second {
        f.skip(second)?;
        skip_string(f)?;
    }
    f.skip(counts)?;
    for _ in 0..3 {
        if f.array::<2>()? != [0, 0] {
            return Some(Vec::new());
        }
    }
    let count = u16::from_le_bytes(f.array()?);
    let mut threads = Vec::new();
    for _ in 0..count {
        skip_string(f)?;
        let rgb = f.u24_be()?;
        f.skip(5)?;
        for _ in 0..3 {
            skip_string(f)?;
        }
        let [_, r, g, b] = rgb.to_be_bytes();
        threads.push(ThreadColour::rgb(r, g, b));
    }
    Some(threads)
}

/// The PES file `bytes`.
pub(crate) fn read(bytes: &[u8]) -> EmbroideryRead {
    let mut f = Cursor::new(bytes, 0);
    let Some(magic) = f.take(8) else {
        return Pen::default().finish(Vec::new(), true);
    };
    if magic == b"#PEC0001" {
        return read_pec(bytes, 8, &[]);
    }
    let Some(pec) = f.u32_le().and_then(|p| usize::try_from(p).ok()) else {
        return Pen::default().finish(Vec::new(), true);
    };
    let chart = header_threads(&mut f, magic).unwrap_or_default();
    read_pec(bytes, pec, &chart)
}
