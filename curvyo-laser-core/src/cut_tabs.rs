//! Where the tabs of one outline lie on a laser page (`specs/0139` criteria 2, 3, 5, 6, adrs L8,
//! L12): the laser's count rule and texts over the shared spans of
//! `curvyo_geometry_core::outline_tabs` (`0159` `adrs.md` S3), with the 1 mm shortest piece.

pub use curvyo_geometry_core::MeasuredPolyline as Measured;
pub use curvyo_geometry_core::outline_tabs::{Slide, TabSpan, arc_of, fraction_of, overlap};

use curvyo_geometry_core::outline_tabs;

use crate::cut_item_records::OwnTab;
use crate::operation_cut_options::{CutLength, TabCount};

/// The shortest burnt piece a tab may leave, 1 mm in µm (criterion 5, Proposal).
pub const MIN_PIECE_UM: f64 = 1_000.0;

/// The chip text of a width that leaves a piece under 1 mm (criterion 6, C6).
pub const NO_ROOM_TEXT: &str = "No room for this width.";

fn as_f64(um: i64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    // exact: page coordinates in µm are far below 2^53
    let value = um as f64;
    value
}

/// How many automatic tabs a path of `length` µm gets (criterion 2, adrs spec issue 5):
/// min(n, floor(L / 4W), floor(L / (W + 1 mm))); an open path at most floor(L / (W + 2 mm)), so
/// its two end pieces keep 1 mm too (lead decision 2026-11-27, Proposal).
#[must_use]
pub fn automatic_count(length: f64, count: TabCount, width: CutLength, closed: bool) -> usize {
    let w = as_f64(width.um());
    if count.get() == 0 || w <= 0.0 || length <= 0.0 {
        return 0;
    }
    let by_width = (length / (4.0 * w)).floor();
    let piece = if closed {
        MIN_PIECE_UM
    } else {
        2.0 * MIN_PIECE_UM
    };
    let by_piece = (length / (w + piece)).floor();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: both quotients are finite and at least 0
    let limit = by_width.min(by_piece) as usize;
    usize::from(count.get()).min(limit)
}

/// The automatic tabs of a path of `length` µm: k tabs centred at (i + 0.5) / k of the length.
#[must_use]
pub fn automatic(length: f64, count: TabCount, width: CutLength, closed: bool) -> Vec<TabSpan> {
    let k = automatic_count(length, count, width, closed);
    outline_tabs::spread_spans(length, k, as_f64(width.um()))
}

/// The spans of own `tabs` on `outline`, each at its own width or `width`.
#[must_use]
pub fn own_spans(outline: &Measured, tabs: &[OwnTab], width: CutLength) -> Vec<TabSpan> {
    outline_tabs::own_spans(
        outline,
        tabs.iter()
            .map(|tab| (tab.at, as_f64(tab.width.unwrap_or(width).um()))),
    )
}

/// Whether `spans` (in centre order) leave every burnt piece at least 1 mm (criterion 5).
#[must_use]
pub fn has_room(outline: &Measured, spans: &[TabSpan]) -> bool {
    outline_tabs::has_room(outline, spans, MIN_PIECE_UM)
}

/// Slides tab `index` of `spans` (in centre order) towards arc `target`, snapping to a node
/// within `snap` µm of arc (0 for none) and stopping where a neighbour's piece would fall
/// under 1 mm.
#[must_use]
pub fn slide(outline: &Measured, spans: &[TabSpan], index: usize, target: f64, snap: f64) -> Slide {
    outline_tabs::slide(outline, spans, index, target, snap, MIN_PIECE_UM)
}

/// `spans` with a new tab of `width` centred at `arc`, in centre order, and its index; `None`
/// when the 1 mm rule leaves no room there (criterion 5: nothing changes).
#[must_use]
pub fn add(
    outline: &Measured,
    spans: &[TabSpan],
    arc: f64,
    width: f64,
) -> Option<(Vec<TabSpan>, usize)> {
    outline_tabs::add(outline, spans, arc, width, MIN_PIECE_UM)
}

/// `spans` with tab `index` at `width`.
///
/// # Errors
/// [`NO_ROOM_TEXT`] when a piece would fall under 1 mm (criterion 6).
pub fn with_width(
    outline: &Measured,
    spans: &[TabSpan],
    index: usize,
    width: f64,
) -> Result<Vec<TabSpan>, &'static str> {
    outline_tabs::with_width(outline, spans, index, width, MIN_PIECE_UM).ok_or(NO_ROOM_TEXT)
}

/// The muted line under Count (criterion 2, C1): `None` while every path gets Count tabs (or
/// Count is 0); else "Placed: 3 per path", "Placed: 2 to 4 per path" (the range over every path,
/// when paths differ) or "Placed: none" for the per-path numbers `placed`.
#[must_use]
pub fn placed_text(count: TabCount, placed: &[usize]) -> Option<String> {
    let n = usize::from(count.get());
    if n == 0 || placed.iter().all(|&k| k >= n) {
        return None;
    }
    let low = placed.iter().copied().min().unwrap_or(0);
    let high = placed.iter().copied().max().unwrap_or(0);
    Some(if high == 0 {
        "Placed: none".to_owned()
    } else if low == high {
        format!("Placed: {low} per path")
    } else {
        format!("Placed: {low} to {high} per path")
    })
}

#[cfg(test)]
#[path = "cut_tabs_tests.rs"]
mod tests;
