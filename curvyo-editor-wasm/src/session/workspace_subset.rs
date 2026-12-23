//! `Session`'s workspace link in subset mode (relay protocol 5, ADR 17n3 notes 2026-12-22, plan
//! C2.2).
//!
//! A browser fetches documents on demand, sees each one's progress, cancels one, switches Keep;
//! the host writes the stored state per stream into its `|s|` keys.
//!
//! The host stores, per stream, the cursor of [`Session::workspace_stored_streams`] beside the
//! stream's bytes; it passes the same cursors back to [`Session::workspace_use_subset`] at the
//! next start. A cursor is given only once that stream's catch-up ended and never past a record
//! that is not in the stream's file yet, so a stored stream always holds every record up to it
//! ("stored means acknowledged" per stream, architect review 1 of c2, D).

use curvyo_sync_core::{Bytes, SessionError, stream_tag};

use super::Session;
use super::workspace_channel::WorkspaceChannel;

/// The cursors a subset session starts from, as the host stored them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldStreams {
    /// The untagged part's stored cursor.
    pub untagged: u64,
    /// Each stored stream (a document, or the workspace's list) with its stored cursor.
    pub streams: Vec<([u8; 16], u64)>,
    /// The documents whose file is on this device (Keep: a kept link's documents have files but
    /// no stored stream). Counted only when Keep starts a link that was already kept; pressed in
    /// subset mode, a file without a stored stream may be partial and is fetched again.
    pub here: Vec<[u8; 16]>,
}

/// The cursors the host stores now: the untagged part's (`None` before its catch-up ended) and
/// each stream's.
pub type StoredStreams = (Option<u64>, Vec<([u8; 16], u64)>);

/// What an opening shows (criterion 47 c, answer 20.13 A1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FetchShown {
    /// The document's stream arrived whole (the `Pong` after its `Fetch` came).
    pub done: bool,
    /// `(shown, total)`: `min(received, total)` against the list's `bytes` register; `None` in a
    /// room not converted (its list came untagged) or for a document without the register:
    /// "Receiving..." without numbers.
    pub numbers: Option<(u64, u64)>,
}

impl Session {
    /// Makes the workspace link a subset session from the host's stored cursors (a browser
    /// workspace that is not kept); before its socket opens, or it reconnects. `false` without a
    /// workspace link.
    pub fn workspace_use_subset(&mut self, held: &HeldStreams) -> bool {
        if !self.has_workspace_link() {
            return false;
        }
        if let Some(link) = self.sync.as_mut() {
            link.client.use_subset(held.untagged, &held.streams);
            if let Some(channel) = link.workspace.as_mut() {
                channel.received = None;
            }
        }
        self.sync_pump();
        true
    }

    /// Keep on this device (criterion 53): on, the link syncs the whole room in all mode; the
    /// listed documents that are neither held nor here (here only for a link that starts kept)
    /// are fetched first in subset mode, each from its snapshot, and the link goes over to all
    /// mode once they all arrived (c2 fault 1 c: all mode from the marker's cursor would miss a
    /// document evicted after an earlier Keep). A relay below protocol 5 has the link read the
    /// room from 0 instead (`ClientSession::use_subset`), and its catch-up ends Keep's fetch.
    /// Off, it goes back to subset mode with `held`. `false` without a workspace link.
    pub fn workspace_keep(&mut self, keep: bool, held: &HeldStreams) -> bool {
        if !self.has_workspace_link() {
            return false;
        }
        if let Some(link) = self.sync.as_mut()
            && let Some(channel) = link.workspace.as_mut()
        {
            channel.keep_fetch.clear();
            if keep {
                // `here` counts only for a link that starts kept (all mode, a workspace that was
                // already kept): in subset mode a file without a stored stream may be partial,
                // an opening still receiving (architect review 2 of c2, must 4).
                let from_subset = !link.client.fetched_streams().is_empty();
                let missing = channel.not_held(held, from_subset);
                let total = channel.document_count();
                if missing.is_empty() {
                    link.client.use_all(channel.marker_cursor);
                } else {
                    let mut streams = held.streams.clone();
                    streams.extend(missing.iter().map(|id| (*id, 0)));
                    link.client.use_subset(held.untagged, &streams);
                    if link.client.is_subset() {
                        // "Receiving 7 of 20" counts the documents still to come (54 a).
                        channel.received = Some((total.saturating_sub(missing.len()), total));
                        channel.keep_fetch = missing;
                    } else {
                        // No `Fetch` on this link (an older relay): the room is read whole.
                        link.client.use_all(0);
                    }
                }
            } else {
                link.client.use_subset(held.untagged, &held.streams);
                channel.received = None;
            }
        }
        self.sync_pump();
        true
    }

    /// Keep's fetch of the documents not here ended for `stream`: once none is left, the link
    /// goes over to all mode from below every stream's cursor (a record delivered twice imports
    /// as once).
    pub(super) fn workspace_keep_fetched(&mut self, stream: [u8; 16]) {
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        let Some(channel) = link.workspace.as_mut() else {
            return;
        };
        if !channel.keep_fetch.remove(&stream) {
            return;
        }
        if let Some((done, _)) = channel.received.as_mut() {
            *done += 1;
        }
        if !channel.keep_fetch.is_empty() || !link.client.is_subset() {
            return;
        }
        let since = link
            .client
            .fetched_streams()
            .into_iter()
            .map(|s| link.client.stored_stream_cursor(s).unwrap_or(0))
            .chain([
                link.client.stored_zero_cursor().unwrap_or(0),
                channel.marker_cursor,
            ])
            .min()
            .unwrap_or(0);
        channel.received = None;
        link.client.use_all(since);
    }

    /// Fetches the document `document` from `since` (its stored cursor, 0 when not stored) on
    /// the open connection: a press on it in a subset session.
    ///
    /// # Errors
    /// `Offline` while not online (nothing is queued, ux-notes 20.13 A7) or in all mode; `Ended`.
    pub fn workspace_fetch_document(
        &mut self,
        document: [u8; 16],
        since: u64,
    ) -> Result<(), SessionError> {
        let link = self.sync.as_mut().ok_or(SessionError::Ended)?;
        if link.workspace.is_none() {
            return Err(SessionError::Ended);
        }
        link.client.fetch_stream(document, since)?;
        self.sync_pump();
        Ok(())
    }

    /// Cancels the fetch of `document` (the button, another document, Close workspace): the link
    /// reconnects without it and what arrived of it and was not handed to the host is dropped;
    /// the open project is untouched (criterion 47 d).
    pub fn workspace_cancel_document(&mut self, document: [u8; 16]) {
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        let room = link.client.room();
        link.client.cancel_stream(document);
        if let Some(channel) = link.workspace.as_mut() {
            channel.drop_fetched(document, stream_tag(room, document));
        }
        self.sync_pump();
    }

    /// How far the opening of `document` is; `None` for a document this link does not fetch.
    #[must_use]
    pub fn workspace_fetch_progress(&self, document: [u8; 16]) -> Option<FetchShown> {
        let link = self.sync.as_ref()?;
        let channel = link.workspace.as_ref()?;
        let progress = link.client.fetch_progress(document)?;
        let total = channel
            .list
            .entries()
            .into_iter()
            .find(|e| e.document == Some(document))
            .and_then(|e| e.summary)
            .map(|summary| summary.bytes.0);
        let numbers = total
            .filter(|_| link.client.list_tagged())
            .map(|total| (progress.shown(Bytes(total)).0, total));
        Some(FetchShown {
            done: progress.done,
            numbers,
        })
    }

    /// The cursors the host stores now: the untagged part's and each fetched stream's whose
    /// catch-up ended, each lowered below the oldest of its records not yet in its file. `None`
    /// without a subset link.
    #[must_use]
    pub fn workspace_stored_streams(&self) -> Option<StoredStreams> {
        let link = self.sync.as_ref()?;
        let channel = link.workspace.as_ref()?;
        if !link.client.is_subset() {
            return None;
        }
        let untagged = link
            .client
            .stored_zero_cursor()
            .map(|cursor| channel.persisted_cursor(cursor));
        let streams = link
            .client
            .fetched_streams()
            .into_iter()
            .filter_map(|stream| {
                let cursor = link.client.stored_stream_cursor(stream)?;
                Some((stream, channel.persisted_stream_cursor(stream, cursor)))
            })
            .collect();
        Some((untagged, streams))
    }
}

impl WorkspaceChannel {
    /// The listed documents (deleted ones too, whose state every snapshot keeps) that `held`
    /// stores no stream of and, unless `from_subset`, has no file of.
    fn not_held(
        &self,
        held: &HeldStreams,
        from_subset: bool,
    ) -> std::collections::BTreeSet<[u8; 16]> {
        let mut listed: std::collections::BTreeSet<[u8; 16]> = self
            .list
            .entries()
            .into_iter()
            .filter_map(|e| e.document)
            .collect();
        listed.extend(self.list.tombstoned_documents());
        listed
            .into_iter()
            .filter(|id| {
                Some(*id) != self.stream
                    && (from_subset || !held.here.contains(id))
                    && !held.streams.iter().any(|(s, _)| s == id)
            })
            .collect()
    }

    /// The highest cursor of `stream` the host may store: every record of it up to there is in
    /// its file (the list's: in the marker's `list.loro`, which the host writes first).
    pub(super) fn persisted_stream_cursor(&self, stream: [u8; 16], cursor: u64) -> u64 {
        let open = (self.stream == Some(stream))
            .then(|| self.marks.open_lowest())
            .flatten();
        let waiting = self
            .unsaved
            .iter()
            .chain(&self.background)
            .chain(self.handed.values().flatten())
            .filter(|item| item.document == stream)
            .map(|item| item.seq)
            .chain(self.writes_pending.get(&stream).copied())
            .chain(self.marks.lowest_unwritten(stream))
            .chain(open)
            .min();
        let cursor = waiting.map_or(cursor, |seq| cursor.min(seq.saturating_sub(1)));
        if self.joining && stream != self.workspace {
            0
        } else {
            cursor
        }
    }

    /// A cancelled fetch: what was reassembled or queued of `document` and not handed to the
    /// host goes.
    pub(super) fn drop_fetched(&mut self, document: [u8; 16], tag: curvyo_sync_core::StreamTag) {
        self.tagged.forget_parts(&tag);
        self.background.retain(|item| item.document != document);
        self.tagged.fetched.remove(&document);
    }
}
