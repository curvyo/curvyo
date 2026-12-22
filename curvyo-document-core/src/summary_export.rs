//! When a device sends its devices list's summary-only changes to the group room (ux-notes 18.10
//! answer A2): the first one after a quiet period at once, later ones at most once per window.
//!
//! The summary is committed to the local replica at once, so this device's own row changes in
//! the same step; only the export is held. Time is passed in.

use crate::came_from::UnixMillis;

/// The shortest time between two exports of summary-only changes (**Proposal**): another device
/// sees a save within this plus transit, inside criteria 44c's and 56's 30 s.
pub const SUMMARY_EXPORT_WINDOW_MS: i64 = 15_000;

/// The export state of one devices list's summary-only changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SummaryExport {
    /// When summaries last went out.
    last_sent: Option<UnixMillis>,
    /// A summary change waits for the window's end.
    held: bool,
}

impl SummaryExport {
    /// A summary-only change was committed at `now`: whether the caller exports now. Later
    /// changes within the window are held; the newest goes out at its end ([`Self::tick`]).
    pub fn summary_changed(&mut self, now: UnixMillis) -> bool {
        if self.quiet(now) {
            self.last_sent = Some(now);
            self.held = false;
            true
        } else {
            self.held = true;
            false
        }
    }

    /// Time passed: whether the held change goes out now.
    pub fn tick(&mut self, now: UnixMillis) -> bool {
        if self.held && self.quiet(now) {
            self.last_sent = Some(now);
            self.held = false;
            true
        } else {
            false
        }
    }

    /// Another devices-list change (a switch, a name) is exported at `now`: what was held goes
    /// out with it.
    pub fn other_change(&mut self, now: UnixMillis) {
        if self.held {
            self.held = false;
            self.last_sent = Some(now);
        }
    }

    /// When the held change goes out; `None` when nothing is held.
    #[must_use]
    pub fn due_at(&self) -> Option<UnixMillis> {
        let last = self.last_sent?;
        self.held
            .then(|| UnixMillis::new(last.get().saturating_add(SUMMARY_EXPORT_WINDOW_MS)))
    }

    /// No summary went out within the window before `now`; a clock that went back counts as
    /// quiet, so a held change is never stuck.
    fn quiet(&self, now: UnixMillis) -> bool {
        self.last_sent.is_none_or(|last| {
            let elapsed = now.get().saturating_sub(last.get());
            !(0..SUMMARY_EXPORT_WINDOW_MS).contains(&elapsed)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: i64) -> UnixMillis {
        UnixMillis::new(ms)
    }

    #[test]
    fn the_first_change_after_a_quiet_period_goes_out_at_once() {
        let mut export = SummaryExport::default();
        assert!(export.summary_changed(at(1_000)));
        assert_eq!(export.due_at(), None);
        // Quiet for a whole window: at once again.
        assert!(export.summary_changed(at(16_000)));
    }

    #[test]
    fn changes_within_the_window_are_held_and_the_newest_goes_out_at_its_end() {
        let mut export = SummaryExport::default();
        assert!(export.summary_changed(at(0)));
        assert!(!export.summary_changed(at(2_000)));
        assert!(!export.summary_changed(at(9_000)));
        assert_eq!(export.due_at(), Some(at(15_000)));
        assert!(!export.tick(at(14_999)));
        assert!(export.tick(at(15_000)));
        assert!(!export.tick(at(15_001)), "once");
        assert_eq!(export.due_at(), None);
        // The window restarts at the held export.
        assert!(!export.summary_changed(at(20_000)));
        assert_eq!(export.due_at(), Some(at(30_000)));
    }

    #[test]
    fn at_most_one_export_per_window() {
        let mut export = SummaryExport::default();
        let mut sent = Vec::new();
        for ms in (0..60_000).step_by(500) {
            if export.summary_changed(at(ms)) || export.tick(at(ms)) {
                sent.push(ms);
            }
        }
        assert!(
            sent.windows(2)
                .all(|w| w[1] - w[0] >= SUMMARY_EXPORT_WINDOW_MS)
        );
        assert_eq!(sent, vec![0, 15_000, 30_000, 45_000]);
    }

    #[test]
    fn another_change_takes_the_held_summary_along() {
        let mut export = SummaryExport::default();
        assert!(export.summary_changed(at(0)));
        assert!(!export.summary_changed(at(1_000)));
        export.other_change(at(3_000));
        assert_eq!(export.due_at(), None);
        assert!(!export.tick(at(20_000)), "nothing left to send");
        // A change with nothing held does not restart the window.
        let mut idle = SummaryExport::default();
        idle.other_change(at(0));
        assert!(idle.summary_changed(at(1)));
    }

    #[test]
    fn a_clock_that_went_back_does_not_hold_a_change_for_ever() {
        let mut export = SummaryExport::default();
        assert!(export.summary_changed(at(100_000)));
        assert!(export.summary_changed(at(50_000)));
    }

    #[test]
    fn the_window_is_fifteen_seconds() {
        assert_eq!(SUMMARY_EXPORT_WINDOW_MS, 15_000);
    }
}
