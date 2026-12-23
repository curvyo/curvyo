//! `Session`'s "Not in sync" (`specs/yccg-cloud` ux-notes 20.8, c1 review 3 items 1 and 3): which
//! documents' changes from another device have kept failing here for [`STUCK_AFTER_MS`] on the
//! host's clock, and their way out, the stream read again by its own `Fetch`.

use std::collections::{BTreeMap, BTreeSet};

use curvyo_sync_core::Millis;

use super::Session;

/// How long a document's received changes keep failing before it reads "Not in sync" (ms)
/// **(Proposal, `STUCK_AFTER_MS` of ux-notes 20.8)**.
pub(super) const STUCK_AFTER_MS: u64 = 60_000;

/// The documents whose received changes fail, and since when.
#[derive(Debug, Default)]
pub(super) struct StuckDocuments {
    /// Documents whose file the background writer could not write, not written since.
    write_failed: BTreeSet<[u8; 16]>,
    /// Since when each failing document fails.
    since: BTreeMap<[u8; 16], Millis>,
}

impl StuckDocuments {
    /// The background writer could not write `document`'s records into its file.
    pub(super) fn write_failed(&mut self, document: [u8; 16]) {
        self.write_failed.insert(document);
    }

    /// `document`'s file was written.
    pub(super) fn written(&mut self, document: [u8; 16]) {
        self.write_failed.remove(&document);
    }

    /// Get again: `document` counts its 60 s from now on.
    pub(super) fn restart(&mut self, document: [u8; 16]) {
        self.since.remove(&document);
        self.write_failed.remove(&document);
    }

    /// The documents failing now are `open` (the open document, when a record waits that it
    /// cannot hold) and those whose write failed; the others are no longer failing.
    fn update(&mut self, open: Option<[u8; 16]>, now: Millis) {
        let failing: BTreeSet<[u8; 16]> = self.write_failed.iter().copied().chain(open).collect();
        self.since.retain(|id, _| failing.contains(id));
        for id in failing {
            self.since.entry(id).or_insert(now);
        }
    }

    /// The documents that have failed for [`STUCK_AFTER_MS`] at `now`.
    pub(super) fn stuck(&self, now: Millis) -> BTreeSet<[u8; 16]> {
        self.since
            .iter()
            .filter(|(_, at)| now.since(**at) >= STUCK_AFTER_MS)
            .map(|(id, _)| *id)
            .collect()
    }
}

impl Session {
    /// The timer's turn (from `sync_tick`): which documents fail now.
    pub(super) fn stuck_due(&mut self, now: Millis) {
        if let Some(channel) = self.workspace_channel_mut() {
            let open = channel.stream.filter(|_| !channel.unapplied.is_empty());
            channel.stuck.update(open, now);
        }
    }

    /// The documents of the workspace that read "Not in sync" now (ux-notes 20.8).
    #[must_use]
    pub fn workspace_stuck(&self) -> BTreeSet<[u8; 16]> {
        self.sync
            .as_ref()
            .and_then(|link| Some(link.workspace.as_ref()?.stuck.stuck(link.now)))
            .unwrap_or_default()
    }

    /// The file paths of the documents that read "Not in sync", for the tree's rows.
    #[must_use]
    pub fn workspace_stuck_paths(&self) -> Vec<Vec<String>> {
        let Some(channel) = self.workspace_channel() else {
            return Vec::new();
        };
        self.workspace_stuck()
            .into_iter()
            .filter_map(|id| channel.document_path(id))
            .collect()
    }

    /// Download again on a stuck document's row ("Get again from the cloud", ux-notes 20.8):
    /// its stream is read again from its snapshot by its own `Fetch`; a link without `Fetch` (all
    /// mode, an older relay) reads the room again from its snapshot. The document stays open and
    /// nothing of this device is dropped; it reads "Not in sync" again after the next 60 s if
    /// the change still does not apply.
    pub fn workspace_get_again(&mut self, document: [u8; 16]) {
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        if let Some(channel) = link.workspace.as_mut() {
            channel.stuck.restart(document);
        }
        if !link.client.refetch_stream(document, true) {
            link.client.resync();
        }
        self.sync_pump();
    }

    /// [`Self::workspace_get_again`] for the document at the file path `path`; `false` when the
    /// list names none there.
    pub fn workspace_get_again_at(&mut self, path: &[String]) -> bool {
        let Some(document) = self.workspace_channel().and_then(|channel| {
            channel
                .closed_documents()
                .into_iter()
                .chain(channel.stream.and_then(|id| {
                    Some((id, super::workspace_channel::DocumentPlace::File(channel.document_path(id)?)))
                }))
                .find(|(_, place)| {
                    matches!(place, super::workspace_channel::DocumentPlace::File(p) if p == path)
                })
                .map(|(id, _)| id)
        }) else {
            return false;
        };
        self.workspace_get_again(document);
        true
    }

    /// A record of `document` does not go in (it builds on history missing here): its stream is
    /// read again by its own `Fetch`, once per room head; without `Fetch` the room is read again
    /// from `seq` as before (c1 review 3 item 1).
    pub(super) fn repair_stream(&mut self, document: [u8; 16], seq: u64) {
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        if !link.client.refetch_stream(document, false) {
            link.client.refetch(seq);
        }
        self.sync_pump();
    }
}
