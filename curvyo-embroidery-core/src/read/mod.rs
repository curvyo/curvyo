// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// `interpolate_trims` is transliterated from pyembroidery `pyembroidery/EmbPattern.py`
// (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46, MIT, Copyright (c) 2018 the
// pyembroidery authors); see `NOTICE.md`.

//! The embroidery file readers (`specs/0160-embroidery` criteria 134, 138, 139, 143, `adrs.md`
//! EM44): one pure function from a file's bytes to its stitch list and threads per format, read
//! as pyembroidery reads it, Y up from the file's origin.

mod dst;
mod exp;
mod jef;
mod pec;
mod pes;
mod u01;
mod vp3;
mod xxx;

pub use dst::{DstRead, read_dst};

use crate::operation::ThreadColour;
use crate::stitch::{Stitch, StitchKind, StitchPoint};

/// A file format an embroidery file is imported from, recognised by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportFormat {
    /// Tajima DST.
    Dst,
    /// Janome JEF.
    Jef,
    /// Melco EXP.
    Exp,
    /// Brother PES (with its PEC block).
    Pes,
    /// Pfaff VP3.
    Vp3,
    /// Singer XXX.
    Xxx,
    /// Barudan U01.
    U01,
}

impl ImportFormat {
    /// Every format, in the order of the picker's filter (criterion 134).
    pub const ALL: [Self; 7] = [
        Self::Dst,
        Self::Jef,
        Self::Exp,
        Self::Pes,
        Self::Vp3,
        Self::Xxx,
        Self::U01,
    ];

    /// The extension without its dot, lower case.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Dst => "dst",
            Self::Jef => "jef",
            Self::Exp => "exp",
            Self::Pes => "pes",
            Self::Vp3 => "vp3",
            Self::Xxx => "xxx",
            Self::U01 => "u01",
        }
    }

    /// The format of a file named `file_name`, by its extension in any case; `None` for another.
    #[must_use]
    pub fn of_file_name(file_name: &str) -> Option<Self> {
        let (_, extension) = file_name.rsplit_once('.')?;
        Self::ALL
            .into_iter()
            .find(|f| f.extension().eq_ignore_ascii_case(extension))
    }
}

/// One thread of a file: its colour and name where the format stores them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReadThread {
    /// The colour (VP3, XXX, PES; JEF and PEC by their chart index).
    pub rgb: Option<ThreadColour>,
    /// The thread's name (VP3).
    pub name: Option<String>,
}

/// An embroidery file as read.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EmbroideryRead {
    /// The stitch list, absolute, Y up, in tenths from the file's origin, ending with the end.
    pub stitches: Vec<Stitch>,
    /// The threads in the file's order (none for DST, EXP and U01).
    pub threads: Vec<ReadThread>,
    /// The file ended before its end record or inside a record: what came before is kept.
    pub truncated: bool,
}

/// The eight colours, in order and repeated, of the colour blocks of a file that stores none
/// (criterion 138, `ux-notes.md` 25.3).
pub const FALLBACK_THREADS: [(u8, u8, u8); 8] = [
    (0x1A, 0x1A, 0x1A),
    (0xC6, 0x28, 0x28),
    (0x15, 0x65, 0xC0),
    (0xF9, 0xA8, 0x25),
    (0x2E, 0x7D, 0x32),
    (0xEF, 0x6C, 0x00),
    (0x6A, 0x1B, 0x9A),
    (0x00, 0x83, 0x8F),
];

impl EmbroideryRead {
    /// The thread colour of colour block `block` (0 first): the file's, else the fallback
    /// colours in turn.
    #[must_use]
    pub fn block_colour(&self, block: usize) -> ThreadColour {
        self.threads
            .get(block)
            .and_then(|t| t.rgb)
            .unwrap_or_else(|| {
                let (r, g, b) = FALLBACK_THREADS[block % FALLBACK_THREADS.len()];
                ThreadColour::rgb(r, g, b)
            })
    }
}

/// One colour block of a file: its index among the file's blocks and its runs, each the needle
/// points between two jumps, trims or colour changes in file order (criterion 135).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadBlock {
    /// The block's index in the file, 0 first (its thread's index).
    pub index: usize,
    /// The runs, none empty.
    pub runs: Vec<Vec<StitchPoint>>,
}

impl EmbroideryRead {
    /// The colour blocks that hold a needle point, each cut into runs: a jump, a trim or a colour
    /// change ends a run, so consecutive jumps are one travel.
    #[must_use]
    pub fn blocks(&self) -> Vec<ReadBlock> {
        let mut blocks: Vec<ReadBlock> = Vec::new();
        let mut index = 0;
        let mut run: Vec<StitchPoint> = Vec::new();
        let end_run = |blocks: &mut Vec<ReadBlock>, run: &mut Vec<StitchPoint>, index| {
            if run.is_empty() {
                return;
            }
            let points = std::mem::take(run);
            match blocks.last_mut() {
                Some(b) if b.index == index => b.runs.push(points),
                _ => blocks.push(ReadBlock {
                    index,
                    runs: vec![points],
                }),
            }
        };
        for stitch in &self.stitches {
            match stitch.kind {
                StitchKind::Normal => run.push(stitch.at),
                StitchKind::Jump | StitchKind::Trim | StitchKind::End => {
                    end_run(&mut blocks, &mut run, index);
                }
                StitchKind::ColourChange => {
                    end_run(&mut blocks, &mut run, index);
                    index += 1;
                }
            }
        }
        end_run(&mut blocks, &mut run, index);
        blocks
    }

    /// Whether the file gave no needle point (criterion 139).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.stitches.iter().any(|s| s.kind == StitchKind::Normal)
    }
}

/// The file `bytes` read as `format`. A file that is not the format or is damaged gives what was
/// read before the damage, possibly nothing.
#[must_use]
pub fn read(format: ImportFormat, bytes: &[u8]) -> EmbroideryRead {
    match format {
        ImportFormat::Dst => dst::read(bytes),
        ImportFormat::Jef => jef::read(bytes),
        ImportFormat::Exp => exp::read(bytes),
        ImportFormat::Pes => pes::read(bytes),
        ImportFormat::Vp3 => vp3::read(bytes),
        ImportFormat::Xxx => xxx::read(bytes),
        ImportFormat::U01 => u01::read(bytes),
    }
}

/// A bounds-checked reader over a file's bytes: every read past the end gives `None`.
pub(crate) struct Cursor<'a> {
    bytes: &'a [u8],
    pub(crate) at: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) const fn new(bytes: &'a [u8], at: usize) -> Self {
        Self { bytes, at }
    }

    pub(crate) fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let out = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(out)
    }

    pub(crate) fn skip(&mut self, n: usize) -> Option<()> {
        self.take(n).map(|_| ())
    }

    pub(crate) fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    pub(crate) fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    pub(crate) fn u16_be(&mut self) -> Option<u16> {
        self.array().map(u16::from_be_bytes)
    }

    pub(crate) fn i16_le(&mut self) -> Option<i16> {
        self.array().map(i16::from_le_bytes)
    }

    pub(crate) fn i32_be(&mut self) -> Option<i32> {
        self.array().map(i32::from_be_bytes)
    }

    pub(crate) fn u32_le(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }

    pub(crate) fn u24_be(&mut self) -> Option<u32> {
        let [a, b, c] = self.array()?;
        Some(u32::from_be_bytes([0, a, b, c]))
    }

    pub(crate) fn u24_le(&mut self) -> Option<u32> {
        let [a, b, c] = self.array()?;
        Some(u32::from_le_bytes([a, b, c, 0]))
    }
}

/// pyembroidery's `signed8`.
pub(crate) fn signed8(b: u8) -> i32 {
    i32::from(i8::from_le_bytes([b]))
}

/// Builds the absolute list from relative steps, Y up.
#[derive(Debug, Default)]
pub(crate) struct Pen {
    at: (i32, i32),
    pub(crate) stitches: Vec<Stitch>,
}

impl Pen {
    /// Moves by `dx`, `dy` and records `kind` there.
    pub(crate) fn push(&mut self, dx: i32, dy: i32, kind: StitchKind) {
        self.at = (self.at.0.saturating_add(dx), self.at.1.saturating_add(dy));
        self.stitches.push(Stitch {
            at: StitchPoint::new(self.at.0, self.at.1),
            kind,
        });
    }

    /// Moves to `x`, `y` and records `kind` there.
    pub(crate) fn push_at(&mut self, x: i32, y: i32, kind: StitchKind) {
        self.at = (x, y);
        self.stitches.push(Stitch {
            at: StitchPoint::new(x, y),
            kind,
        });
    }

    /// The list with its end record, as read.
    pub(crate) fn finish(mut self, threads: Vec<ReadThread>, truncated: bool) -> EmbroideryRead {
        self.push(0, 0, StitchKind::End);
        EmbroideryRead {
            stitches: self.stitches,
            threads,
            truncated,
        }
    }
}

/// The colour of `index` in a chart whose index is its position plus one, modulo the chart and
/// its placeholder, as pyembroidery's `get_thread_set()[index % len]`; `None` for the
/// placeholder.
pub(crate) fn chart_colour(chart: &[(u8, u8, u8)], index: usize) -> Option<ThreadColour> {
    let index = index % (chart.len() + 1);
    let (r, g, b) = *chart.get(index.checked_sub(1)?)?;
    Some(ThreadColour::rgb(r, g, b))
}

/// pyembroidery's `interpolate_trims`: a trim before the jumps of a run that reach `jumps` in
/// number or move more than `distance` tenths in X or Y since the last needle point, unless a
/// trim or colour change came first; with `clipping`, jumps that sum to no move are left out.
pub(crate) fn interpolate_trims(
    stitches: Vec<Stitch>,
    jumps: Option<usize>,
    distance: Option<i32>,
    clipping: bool,
) -> Vec<Stitch> {
    let mut out: Vec<Stitch> = Vec::with_capacity(stitches.len());
    let mut last = StitchPoint::ORIGIN;
    let (mut count, mut start, mut sum) = (0_usize, 0_usize, (0_i32, 0_i32));
    let (mut jumping, mut trimmed) = (false, true);
    for stitch in stitches {
        let (dx, dy) = (
            stitch.at.x.get() - last.x.get(),
            stitch.at.y.get() - last.y.get(),
        );
        last = stitch.at;
        match stitch.kind {
            StitchKind::Normal => (trimmed, jumping) = (false, false),
            StitchKind::ColourChange | StitchKind::Trim => (trimmed, jumping) = (true, false),
            StitchKind::Jump | StitchKind::End => {}
        }
        if stitch.kind != StitchKind::Jump {
            out.push(stitch);
            continue;
        }
        if !jumping {
            (count, start, sum, jumping) = (0, out.len(), (0, 0), true);
        }
        count += 1;
        sum = (sum.0 + dx, sum.1 + dy);
        out.push(stitch);
        let far = distance.is_some_and(|d| sum.0.abs() > d || sum.1.abs() > d);
        if !trimmed && (jumps == Some(count) || far) {
            let at = start
                .checked_sub(1)
                .map_or(StitchPoint::ORIGIN, |k| out[k].at);
            out.insert(
                start,
                Stitch {
                    at,
                    kind: StitchKind::Trim,
                },
            );
            start += 1;
            trimmed = true;
        }
        if clipping && sum == (0, 0) {
            out.truncate(start);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: i32, y: i32, kind: StitchKind) -> Stitch {
        Stitch {
            at: StitchPoint::new(x, y),
            kind,
        }
    }

    #[test]
    fn the_extension_names_the_format_in_any_case() {
        assert_eq!(
            ImportFormat::of_file_name("poster.DST"),
            Some(ImportFormat::Dst)
        );
        assert_eq!(
            ImportFormat::of_file_name("a.b.u01"),
            Some(ImportFormat::U01)
        );
        assert_eq!(ImportFormat::of_file_name("poster.svg"), None);
        assert_eq!(ImportFormat::of_file_name("dst"), None);
    }

    #[test]
    fn three_jumps_make_a_trim_and_jumps_that_return_are_clipped() {
        use StitchKind::{Jump, Normal, Trim};
        let list = vec![
            s(0, 0, Normal),
            s(10, 0, Normal),
            s(12, 2, Jump),
            s(8, -2, Jump),
            s(10, 0, Jump),
            s(50, 0, Jump),
            s(50, 0, Normal),
        ];
        let out = interpolate_trims(list, Some(3), None, true);
        assert_eq!(
            out,
            [
                s(0, 0, Normal),
                s(10, 0, Normal),
                s(10, 0, Trim),
                s(50, 0, Jump),
                s(50, 0, Normal)
            ]
        );
    }

    #[test]
    fn a_far_jump_trims_unless_a_colour_change_came_first() {
        use StitchKind::{ColourChange, Jump, Normal, Trim};
        let list = vec![
            s(0, 0, Normal),
            s(40, 0, Jump),
            s(40, 0, Normal),
            s(40, 0, ColourChange),
            s(90, 0, Jump),
            s(90, 0, Normal),
        ];
        let kinds: Vec<StitchKind> = interpolate_trims(list, None, Some(30), true)
            .iter()
            .map(|s| s.kind)
            .collect();
        assert_eq!(
            kinds,
            [Normal, Trim, Jump, Normal, ColourChange, Jump, Normal]
        );
    }

    #[test]
    fn jumps_trims_and_colour_changes_end_runs_and_a_colour_change_a_block() {
        use StitchKind::{ColourChange, End, Jump, Normal, Trim};
        let read = EmbroideryRead {
            stitches: vec![
                s(0, 0, Normal),
                s(5, 0, Normal),
                s(5, 0, Normal),
                s(9, 0, Jump),
                s(20, 0, Jump),
                s(20, 0, Normal),
                s(20, 0, Trim),
                s(30, 0, Jump),
                s(30, 0, Normal),
                s(30, 0, ColourChange),
                s(30, 0, ColourChange),
                s(40, 0, Normal),
                s(40, 0, End),
            ],
            ..EmbroideryRead::default()
        };
        let p = StitchPoint::new;
        assert_eq!(
            read.blocks(),
            [
                ReadBlock {
                    index: 0,
                    runs: vec![
                        vec![p(0, 0), p(5, 0), p(5, 0)],
                        vec![p(20, 0)],
                        vec![p(30, 0)]
                    ]
                },
                ReadBlock {
                    index: 2,
                    runs: vec![vec![p(40, 0)]]
                }
            ]
        );
        assert!(!read.is_empty());
        assert!(EmbroideryRead::default().is_empty());
    }

    #[test]
    fn a_block_without_a_file_colour_takes_the_fallback_colours_in_turn() {
        let read = EmbroideryRead {
            threads: vec![ReadThread {
                rgb: Some(ThreadColour::rgb(1, 2, 3)),
                name: None,
            }],
            ..EmbroideryRead::default()
        };
        assert_eq!(read.block_colour(0), ThreadColour::rgb(1, 2, 3));
        assert_eq!(read.block_colour(1).hex(), "#C62828");
        assert_eq!(read.block_colour(8).hex(), "#1A1A1A");
        assert_eq!(read.block_colour(9).hex(), "#C62828");
    }
}
