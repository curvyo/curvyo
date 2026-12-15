//! The Remove background toggle of Laser (auto) as a view of the picture's stack (`specs/cb8k`
//! criteria 21 to 23, `adrs.md` L6): no register of its own, only the existing Remove background
//! step switched on, added or switched off.

use curvyo_document_core::AdjustEntry;
use curvyo_laser_core::adjust::StepKind;

use crate::image_adjust_edit::{add_step, set_enabled};

/// The rows of the stack that hold a Remove background step, read or not, with their on state.
fn background_rows(entries: &[AdjustEntry]) -> impl Iterator<Item = (usize, bool)> + '_ {
    entries.iter().enumerate().filter_map(|(i, entry)| {
        let step = entry.step()?;
        (step.kind == StepKind::RemoveBackground.key()).then_some((i, step.enabled))
    })
}

/// Whether the toggle is pressed: the stack holds a Remove background step that is switched on
/// (criterion 21).
#[must_use]
pub fn background_toggle_pressed(entries: &[AdjustEntry]) -> bool {
    background_rows(entries).any(|(_, on)| on)
}

/// The row the toggle stands for: the first switched-on Remove background step, else the first
/// one; `None` without one.
#[must_use]
pub fn background_toggle_row(entries: &[AdjustEntry]) -> Option<usize> {
    background_rows(entries)
        .find(|&(_, on)| on)
        .or_else(|| background_rows(entries).next())
        .map(|(i, _)| i)
}

/// The stack after a press on the toggle and the row of its step (criterion 21): on switches on
/// the step that is there, or adds one with its defaults at `interval_um` at its pipeline place
/// (last); off switches every Remove background step off, their stored results kept. `None`
/// when the stack is already in that state.
#[must_use]
pub fn set_background_toggle(
    entries: &[AdjustEntry],
    on: bool,
    interval_um: u32,
) -> Option<(Vec<AdjustEntry>, usize)> {
    if on {
        if background_toggle_pressed(entries) {
            return None;
        }
        if let Some(row) = background_toggle_row(entries) {
            return set_enabled(entries, row, true).map(|next| (next, row));
        }
        let next = add_step(entries, StepKind::RemoveBackground, interval_um);
        let row = background_toggle_row(&next)?;
        return Some((next, row));
    }
    let row = background_rows(entries).find(|&(_, on)| on)?.0;
    let mut next = entries.to_vec();
    let on_rows: Vec<usize> = background_rows(entries)
        .filter(|&(_, on)| on)
        .map(|(i, _)| i)
        .collect();
    for i in on_rows {
        next = set_enabled(&next, i, false)?;
    }
    Some((next, row))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use curvyo_document_core::AdjustStep;

    fn step(kind: &str, enabled: bool) -> AdjustEntry {
        AdjustEntry::Step(AdjustStep {
            kind: kind.into(),
            enabled,
            fields: [
                ("softness_pct".to_owned(), 5),
                ("threshold_pct".to_owned(), 50),
            ]
            .into(),
        })
    }

    fn levels() -> AdjustEntry {
        StepKind::Levels.default_step(100).entry(true)
    }

    /// Criterion 21: on adds the step with its defaults last, or switches on the one there; off
    /// switches it off and keeps it; pressed exactly while one is on.
    #[test]
    fn the_toggle_adds_switches_and_reads_the_step() {
        let empty: Vec<AdjustEntry> = vec![levels()];
        assert!(!background_toggle_pressed(&empty));
        let (added, row) = set_background_toggle(&empty, true, 100).unwrap();
        assert_eq!(row, 1, "last, after the tone steps");
        assert_eq!(
            added[1],
            StepKind::RemoveBackground.default_step(100).entry(true)
        );
        assert!(background_toggle_pressed(&added));
        assert_eq!(set_background_toggle(&added, true, 100), None, "already on");
        let (off, row) = set_background_toggle(&added, false, 100).unwrap();
        assert_eq!((off.len(), row), (2, 1), "kept, switched off");
        assert!(!background_toggle_pressed(&off));
        assert_eq!(set_background_toggle(&off, false, 100), None, "already off");
        let (again, row) = set_background_toggle(&off, true, 100).unwrap();
        assert_eq!(
            (again, row),
            (added, 1),
            "the same step switched on, no second"
        );
        let two = vec![
            step("remove_background", false),
            step("remove_background", true),
        ];
        assert_eq!(background_toggle_row(&two), Some(1), "the one that is on");
    }
}
