//! `Session`'s retry of the received records the open workspace document could not hold yet
//! (`specs/yccg-cloud` c1 fix round 8, UX pass 7 N24): on a short timer and after every save,
//! instead of only when another record arrives.

use curvyo_sync_core::Millis;

use super::Session;

/// How often a record the open document could not hold is tried again (ms) **(Proposal)**.
pub(super) const RETRY_MS: u64 = 2_000;

impl Session {
    /// The timer's turn (from `sync_tick`): a waiting record is tried again at most every
    /// [`RETRY_MS`].
    pub(super) fn retry_waiting_due(&mut self, now: Millis) {
        let Some(channel) = self.workspace_channel_mut() else {
            return;
        };
        if channel.unapplied.is_empty() {
            channel.retry_at = None;
            return;
        }
        match channel.retry_at {
            Some(at) if now < at => return,
            _ => channel.retry_at = Some(now.plus(RETRY_MS)),
        }
        self.retry_waiting_records();
    }

    /// Tries the records the open document does not hold again. Received records are no unsaved
    /// change of this device; one that still does not go in has its stream read again, once per
    /// room head (`workspace_stuck`), and keeps the workspace "Syncing" meanwhile, "Not in sync"
    /// after 60 s. `true` when the document
    /// changed.
    pub(super) fn retry_waiting_records(&mut self) -> bool {
        let Some(channel) = self.workspace_channel() else {
            return false;
        };
        if channel.unapplied.is_empty() {
            return false;
        }
        // Own commits go out first: the export mark moves past the records that go in.
        self.sync_export();
        let before = self.document.version();
        let clean = before == self.saved;
        let changed = self.retry_unapplied();
        self.discard_follows(&before);
        if changed {
            if clean {
                self.saved = self.document.version();
            }
            self.refresh_document_fonts();
            self.drop_gone_from_selection();
            if let Some(link) = self.sync.as_mut() {
                if !link.export_wait {
                    link.exported = self.document.version();
                }
                link.changed = true;
                link.revision = link.revision.wrapping_add(1);
            }
        }
        let lowest = self
            .workspace_channel()
            .and_then(|c| Some((c.stream?, c.unapplied.iter().map(|(seq, _)| *seq).min()?)));
        if let Some((stream, seq)) = lowest {
            self.repair_stream(stream, seq);
        }
        changed
    }
}
