// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// The readers are transliterated from pyembroidery `pyembroidery/JefReader.py`,
// `pyembroidery/ExpReader.py`, `pyembroidery/PesReader.py`, `pyembroidery/PecReader.py`,
// `pyembroidery/Vp3Reader.py`, `pyembroidery/XxxReader.py` and `pyembroidery/U01Reader.py`
// (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46, MIT, Copyright (c) 2018 the
// pyembroidery authors); see `NOTICE.md`.

//! Test-only readers of the job files (`specs/0160-embroidery` criterion 123, `adrs.md` EM35):
//! each gives the stitch list back in the plan's frame (Y up, tenths from the work-area centre)
//! with its header's values. Slice 12 moves them into `src/` as importers.

pub mod exp_read;
pub mod jef_read;
pub mod pec_read;
pub mod u01_read;
pub mod vp3_read;
pub mod xxx_read;

use curvyo_embroidery_core::{Extents, Stitch, StitchKind, StitchPoint};

/// What a reader gives back.
#[derive(Debug, Default)]
pub struct Read {
    /// The stitch list, absolute, Y up.
    pub stitches: Vec<Stitch>,
    /// The chart indices of the colour blocks (JEF, PES).
    pub colours: Vec<u8>,
    /// The header's extents from the centre (JEF).
    pub extents: Option<Extents>,
    /// The header's hoop code (JEF).
    pub hoop: Option<u32>,
    /// The header's design width and height (PEC).
    pub size: Option<(i32, i32)>,
    /// The PEC label.
    pub label: Option<String>,
    /// The PEC thumbnails, 228 bytes each.
    pub icons: Vec<Vec<u8>>,
    /// The threads as RGB (VP3, XXX).
    pub rgb: Vec<(u8, u8, u8)>,
    /// The thread names (VP3).
    pub names: Vec<String>,
}

/// Builds the absolute list from relative steps.
#[derive(Default)]
pub struct Pen {
    at: (i32, i32),
    pub stitches: Vec<Stitch>,
}

impl Pen {
    pub fn push(&mut self, dx: i32, dy: i32, kind: StitchKind) {
        self.at = (self.at.0 + dx, self.at.1 + dy);
        self.stitches.push(Stitch {
            at: StitchPoint::new(self.at.0, self.at.1),
            kind,
        });
    }
}

/// pyembroidery's `signed8`.
pub fn signed8(b: u8) -> i32 {
    i32::from(i8::from_le_bytes([b]))
}

/// A little-endian `u32` at `at`.
pub fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}
