//! A workspace link in a tagged room (relay protocol 5, ADR 17n3 notes 2026-12-22, plan C2.2):
//! each stream's snapshot reassembled by its tag and routed by its sealed stream id, a join that
//! holds documents back until the list places them, and snapshots due per stream.

use std::collections::BTreeSet;

use curvyo_sync_core::{RecordKind, RoomId, StreamEntry, StreamTag, TaggedSnapshots};

use super::Session;
use super::workspace_channel::{Routed, WorkspaceChannel};

/// The tagged part of a workspace link's state.
pub(super) struct TaggedRoute {
    /// The streams' snapshots being reassembled.
    parts: TaggedSnapshots,
    /// A join's document snapshots that came before the list's.
    pub(super) held_back: Vec<(u64, StreamEntry)>,
    /// A join received the list (from a whole snapshot or the list's own).
    pub(super) list_received: bool,
    /// The documents a join received from their streams' snapshots.
    joined: BTreeSet<[u8; 16]>,
    /// A snapshot entry came under another stream's tag since the session last looked.
    fault: bool,
    /// Which streams the due snapshot covers: `None` for all of them (a whole snapshot, or in a
    /// tagged room the conversion), else only these.
    pub(super) scope: Option<BTreeSet<[u8; 16]>>,
    /// The streams whose fetch ended in this session (subset mode).
    pub(super) fetched: BTreeSet<[u8; 16]>,
}

impl TaggedRoute {
    pub(super) fn new(workspace: [u8; 16]) -> Self {
        Self {
            parts: TaggedSnapshots::new(RoomId(workspace)),
            held_back: Vec::new(),
            list_received: false,
            joined: BTreeSet::new(),
            fault: false,
            scope: None,
            fetched: BTreeSet::new(),
        }
    }
}

impl TaggedRoute {
    /// Drops what was reassembled of stream `tag` (a cancelled fetch).
    pub(super) fn forget_parts(&mut self, tag: &StreamTag) {
        self.parts.forget(tag);
    }
}

impl WorkspaceChannel {
    /// One opened record of a tagged stream: an update or asset routes as any record (the session
    /// checked its sealed stream against the tag); a snapshot part is reassembled by its tag and
    /// its entry routed by its sealed stream id.
    pub(super) fn route_tagged(
        &mut self,
        tag: StreamTag,
        seq: u64,
        kind: RecordKind,
        bytes: &[u8],
    ) -> Routed {
        if kind != RecordKind::Snapshot {
            return self.route(seq, kind, bytes);
        }
        let Ok(got) = self.tagged.parts.push(tag, seq, bytes) else {
            return Routed::Done(false);
        };
        self.tagged.fault |= got.mismatched;
        let mut open = None;
        let mut fine = true;
        for entry in got.entries {
            if self.joining {
                self.tagged.joined.insert(entry.stream);
            }
            match self.snapshot_entry(seq, entry) {
                Routed::Open(_, bytes) => open = Some(bytes),
                Routed::Done(ok) => fine &= ok,
            }
        }
        self.end_join_when_whole();
        open.map_or(Routed::Done(fine), |bytes| {
            Routed::Open(RecordKind::Snapshot, bytes)
        })
    }

    /// The join's held-back documents, now that the list places them.
    pub(super) fn route_held_back(&mut self) -> bool {
        let mut fine = true;
        for (seq, entry) in std::mem::take(&mut self.tagged.held_back) {
            if let Routed::Done(ok) = self.snapshot_entry(seq, entry) {
                fine &= ok;
            }
        }
        fine
    }

    /// A tagged room's join is over once the list and the snapshot of every document it names,
    /// deleted ones too, arrived; a document without a snapshot yet ends it with its first record.
    fn end_join_when_whole(&mut self) {
        if !self.joining || !self.tagged.list_received {
            return;
        }
        let listed = self.list.entries().into_iter().filter_map(|e| e.document);
        let mut all = listed.chain(self.list.tombstoned_documents());
        if all.all(|id| self.tagged.joined.contains(&id)) {
            self.joining = false;
        }
    }

    /// The session caught up: a tagged room's join that received its list is over (its catch-up
    /// may carry snapshots only, and no record that would end it).
    pub(super) fn caught_up(&mut self) {
        if self.joining && self.tagged.list_received {
            self.joining = false;
        }
    }

    /// Whether a snapshot entry came under another stream's tag since the last call.
    pub(super) fn take_fault(&mut self) -> bool {
        std::mem::take(&mut self.tagged.fault)
    }

    /// Whether the due snapshot holds `stream`.
    pub(super) fn in_scope(&self, stream: [u8; 16]) -> bool {
        self.tagged
            .scope
            .as_ref()
            .is_none_or(|streams| streams.contains(&stream))
    }
}

impl Session {
    /// One opened record of a tagged stream of the workspace room.
    pub(super) fn route_workspace_tagged(
        &mut self,
        tag: StreamTag,
        seq: u64,
        kind: RecordKind,
        bytes: &[u8],
    ) {
        self.route_workspace(seq, |channel| channel.route_tagged(tag, seq, kind, bytes));
    }

    /// One stream's snapshot is due (a tagged room): the host builds it from that document's file
    /// as for a whole one, unless a whole one is due already, which holds it.
    pub(super) fn workspace_stream_snapshot_asked(&mut self, stream: [u8; 16], covers_seq: u64) {
        let Some(channel) = self.workspace_channel_mut() else {
            return;
        };
        match (channel.snapshot_due, channel.tagged.scope.as_mut()) {
            (Some(_), None) => {}
            (Some(due), Some(streams)) => {
                streams.insert(stream);
                channel.snapshot_due = Some(due.max(covers_seq));
            }
            (None, _) => {
                channel.tagged.scope = Some(BTreeSet::from([stream]));
                channel.snapshot_due = Some(covers_seq);
            }
        }
    }

    /// The catch-up of a fetched stream ended (subset mode): its stored state may be written.
    pub(super) fn workspace_stream_fetched(&mut self, stream: Option<[u8; 16]>) {
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        if let Some(channel) = link.workspace.as_mut() {
            channel.marker_changed = true;
            if let Some(id) = stream {
                channel.tagged.fetched.insert(id);
            }
            // A subset join is over once its list came (its catch-up ended before the list's
            // fetch did, `ux-notes.md` 20.2).
            if stream == Some(channel.workspace) {
                channel.caught_up();
                if link.client.is_subset() && channel.keep_fetch.is_empty() {
                    // A subset link receives no workspace whole: no "Receiving 7 of 20" (but
                    // Keep's fetch of the documents not here counts them, 54 a).
                    channel.received = None;
                }
                if !channel.joining && link.join == Some(super::sync::JoinPhase::Downloading) {
                    link.join = Some(super::sync::JoinPhase::Done);
                }
            }
        }
        if let Some(id) = stream {
            self.workspace_keep_fetched(id);
        }
    }
}
