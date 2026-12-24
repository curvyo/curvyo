//! The rule after a restore (`specs/yccg-cloud` criterion 101, adrs.md §e.6): a `Welcome` whose
//! head is below what this session holds comes from a server started on a backup, so the session
//! reads on from that head and asks the app for a fresh snapshot of everything it holds.

use super::ClientSession;

impl ClientSession {
    /// A `Welcome` with `head_seq` below this session's room cursor (all mode) or below a
    /// stream's cursor: every cursor goes back to that head, a waiting record above it is
    /// dropped (the restored room numbers its new records from there), and the snapshots follow
    /// at the end of the catch-up ([`Self::snapshot_after_restore`]). Returns whether it was so.
    pub(super) fn welcome_below_cursor(&mut self, head_seq: u64) -> bool {
        let room_ahead = !self.is_subset() && self.delivered > head_seq;
        if !room_ahead && !self.tagged.book.any_above(head_seq) {
            return false;
        }
        self.delivered = self.delivered.min(head_seq);
        self.head_seq = head_seq;
        self.tagged.book.rewind_all(head_seq);
        self.subset_rewind_all(head_seq);
        self.pending.retain(|incoming| incoming.seq <= head_seq);
        self.resynced_through = None;
        self.restored = Some(head_seq);
        true
    }

    /// The catch-up after such a `Welcome` ended: what the restored room lacks and this session
    /// holds goes up as a whole snapshot, or in subset mode one per stream held whole, each at
    /// its cursor, as after a rotation. The keyring entries the relay lacks went out before, at
    /// the catch-up's first `Pong` (`resend_unconfirmed`).
    pub(super) fn snapshot_after_restore(&mut self) {
        if self.restored.take().is_some() {
            self.snapshot_everything();
        }
    }
}
