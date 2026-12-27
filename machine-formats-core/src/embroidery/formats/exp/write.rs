// SPDX-License-Identifier: AGPL-3.0-or-later AND MIT
// `write_exp` is transliterated from pyembroidery `pyembroidery/ExpWriter.py` (`write`)
// (https://github.com/EmbroidePy/pyembroidery, commit c16d1b46, MIT, Copyright (c) 2018 the
// pyembroidery authors); see `NOTICE.md`.

//! The Melco EXP writer (`specs/0160-embroidery` criteria 119, 121, `adrs.md` EM35): the stitch
//! records alone, two bytes a stitch and four a command, no header and no colours.

use crate::embroidery::stitch::{Stitch, TenthMm};
use crate::embroidery::stitch_steps::{Step, steps};

/// The longest step of one EXP record in tenths.
pub const EXP_MAX_STEP: i32 = 127;

/// One signed byte of a delta within ±127 (the split keeps every step there).
fn byte(v: i32) -> u8 {
    // invariant: `steps` splits at 127, so `v` is within -127..=127
    i8::try_from(v).unwrap_or(0).to_le_bytes()[0]
}

/// The EXP file of `stitches`: per step from the work-area centre a stitch `dx dy`, a jump
/// `80 04 dx dy`, a trim `80 80 07 00`, a colour change `80 01 00 00`; the end writes nothing.
/// Y counts up in the file, as in the stitch list (pyembroidery flips its Y-down frame here).
#[must_use]
pub fn write_exp(stitches: &[Stitch]) -> Vec<u8> {
    let mut out = Vec::with_capacity(stitches.len() * 2 + 16);
    for step in steps(stitches, TenthMm::new(EXP_MAX_STEP)) {
        match step {
            Step::Stitch(dx, dy) => out.extend([byte(dx), byte(dy)]),
            Step::Jump(dx, dy) => out.extend([0x80, 0x04, byte(dx), byte(dy)]),
            Step::Trim => out.extend([0x80, 0x80, 0x07, 0x00]),
            Step::ColourChange => out.extend([0x80, 0x01, 0x00, 0x00]),
            Step::End => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embroidery::stitch::{StitchKind, StitchPoint};

    #[test]
    fn a_step_up_is_a_positive_second_byte_and_a_long_jump_is_split() {
        let list = [
            Stitch {
                at: StitchPoint::new(0, 200),
                kind: StitchKind::Jump,
            },
            Stitch {
                at: StitchPoint::new(-1, 201),
                kind: StitchKind::Normal,
            },
            Stitch {
                at: StitchPoint::new(-1, 201),
                kind: StitchKind::End,
            },
        ];
        assert_eq!(
            write_exp(&list),
            [0x80, 0x04, 0, 100, 0x80, 0x04, 0, 100, 0xFF, 0x01]
        );
    }
}
