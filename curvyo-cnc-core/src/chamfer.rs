//! A Chamfer's tool-centre loops on one item (`specs/bn46-cnc-flat-and-round-operations`
//! criterion 26, `adrs.md` FR3).

use crate::job_moves::Skip;
use crate::operation::Side;
use crate::profile_toolpath::{ItemLoops, ItemOutline, profile_loops};

/// A Chamfer's tool-centre loops on `outlines`: the outlines offset by `offset_mm` (the bit's
/// Tip / 2) on `side`, the outlines themselves for a pointed bit; an open path or a vanished
/// offset is a skip, never a block (criterion 26).
#[must_use]
pub fn chamfer_item(outlines: &[ItemOutline], side: Side, offset_mm: f64) -> ItemLoops {
    let loops = if offset_mm < 1e-6 {
        if outlines.iter().any(|o| !o.closed) {
            return ItemLoops::Skipped(Skip::OpenPath);
        }
        profile_loops(outlines, Side::OnLine, 0.0)
    } else {
        profile_loops(outlines, side, offset_mm)
    };
    match loops {
        ItemLoops::OpenPath => ItemLoops::Skipped(Skip::OpenPath),
        ItemLoops::TooNarrow => ItemLoops::Skipped(Skip::TooSmall),
        other => other,
    }
}
