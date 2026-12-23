//! `Session`'s files of a shared workspace (`specs/0095-workspace` criteria 28, 32 and 33; ADR
//! 0037 decisions 1, 7 and 8): what it hands the host to write (a join's files, the background
//! records, the marker) and the workspace snapshot the host builds from the files.

use curvyo_crypto_core::keyring::encode_log;
use curvyo_document_core::{DocumentVersion, WorkspaceRoomRecord, pack};
use curvyo_sync_core::{
    SessionError, SnapshotAssembler, StreamEntry, encode_snapshot_stream, split_snapshot,
};

use super::Session;
use super::workspace_channel::{
    BackgroundItem, BackgroundKind, DocumentPlace, WorkspaceChannel, WorkspaceWrite,
};

/// The marker's files of a shared workspace (ADR 0037 decision 1).
pub struct MarkerFiles {
    /// `share.json`.
    pub share_json: Vec<u8>,
    /// `keyring.log`.
    pub keyring_log: Vec<u8>,
    /// `list.loro`.
    pub list: Vec<u8>,
}

impl Session {
    /// The room asked for a snapshot: Share's prepared one goes out at once, any later one is
    /// built by the host from the files (decision 8).
    pub(super) fn workspace_snapshot_asked(&mut self, covers_seq: u64) {
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        let Some(channel) = link.workspace.as_mut() else {
            return;
        };
        // The prepared parts stay until the relay stored them: a new workspace's retry asks
        // for the same first snapshot again (`workspace_prepared_stored` drops them). On a
        // server of protocol 5 the room is tagged from this first snapshot (criterion 41 d).
        if let Some(parts) = channel.prepared.clone() {
            if link.client.tags_streams() {
                if let Some(entries) = prepared_entries(&parts) {
                    let _ = link
                        .client
                        .upload_stream_snapshots(&entries, covers_seq, true);
                }
            } else {
                let _ = link.client.upload_snapshot_parts(&parts, covers_seq);
            }
        } else {
            // A whole snapshot holds every stream: in a tagged room it is the conversion again.
            channel.tagged.scope = None;
            channel.snapshot_due = Some(covers_seq);
        }
    }

    /// Drops the prepared first snapshot once the relay stored it, so a later due snapshot is the
    /// host's own and the parts do not stay in memory.
    pub(super) fn workspace_prepared_stored(&mut self) {
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        if link.client.share_snapshot() == Some(curvyo_sync_core::ShareSnapshot::Stored)
            && let Some(channel) = link.workspace.as_mut()
        {
            channel.prepared = None;
        }
    }

    /// The sequence a snapshot the host has to build covers, once every record up to it is in
    /// the files; `None` while none is due or the background writer is behind.
    #[must_use]
    pub fn workspace_snapshot_ready(&self) -> Option<u64> {
        let channel = self.workspace_channel()?;
        let covers = channel.snapshot_due?;
        channel.snapshot_holds(covers).then_some(covers)
    }

    /// The documents whose files go into the snapshot: every one but the open one, with its
    /// place (a deleted document's kept copy too, criterion 40).
    #[must_use]
    pub fn workspace_snapshot_documents(&self) -> Vec<([u8; 16], DocumentPlace)> {
        self.workspace_channel()
            .map(|channel| {
                let mut documents = channel.closed_documents();
                documents.retain(|(id, _)| channel.in_scope(*id));
                documents
            })
            .unwrap_or_default()
    }

    /// One document's file bytes for the snapshot being built.
    pub fn add_workspace_snapshot_document(&mut self, document: [u8; 16], bytes: Vec<u8>) {
        if let Some(channel) = self.workspace_channel_mut() {
            channel.snapshot_documents.push(StreamEntry {
                stream: document,
                bytes,
            });
        }
    }

    /// Uploads the snapshot that is due with the documents added (decision 8).
    ///
    /// # Errors
    /// As [`Session::upload_workspace_snapshot`]; `Ended` when none is due.
    pub fn finish_workspace_snapshot(&mut self, snapshot_id: [u8; 16]) -> Result<(), SessionError> {
        let channel = self.workspace_channel_mut().ok_or(SessionError::Ended)?;
        let covers = channel.snapshot_due.ok_or(SessionError::Ended)?;
        // Taken, not kept: after a refusal the host adds them again for the next try.
        let documents = std::mem::take(&mut channel.snapshot_documents);
        self.upload_workspace_snapshot(covers, documents, snapshot_id)
    }

    /// The file path of the workspace document `document`, as the list places it.
    #[must_use]
    pub fn workspace_document_path(&self, document: [u8; 16]) -> Option<Vec<String>> {
        self.workspace_channel()?.document_path(document)
    }

    /// Uploads a workspace snapshot covering `covers_seq`: the list and the open document from
    /// this session, every other document's file bytes from the host (`documents`). The host
    /// wrote every record up to `covers_seq` into those files first.
    ///
    /// # Errors
    /// `NoKey`, `TooLarge`, `Ended` as [`curvyo_sync_core::ClientSession::upload_snapshot_parts`].
    pub fn upload_workspace_snapshot(
        &mut self,
        covers_seq: u64,
        documents: Vec<StreamEntry>,
        snapshot_id: [u8; 16],
    ) -> Result<(), SessionError> {
        if self.document.has_extended_path_history()
            || documents.iter().any(|entry| {
                curvyo_document_core::unpack(self.peer, &entry.bytes)
                    .map_or(true, |document| document.has_extended_path_history())
            })
        {
            return Err(SessionError::UnsupportedDocument);
        }
        let open = self.workspace_channel().and_then(|c| c.stream);
        let open_bytes = open.map(|_| self.snapshot_open_document()).transpose()?;
        let link = self.sync.as_mut().ok_or(SessionError::Ended)?;
        let channel = link.workspace.as_mut().ok_or(SessionError::Ended)?;
        let mut entries = Vec::new();
        if channel.in_scope(channel.workspace) {
            entries.push(StreamEntry {
                stream: channel.workspace,
                bytes: channel.list.snapshot().map_err(|_| SessionError::Ended)?,
            });
        }
        if let (Some(stream), Some(bytes)) = (open, open_bytes)
            && channel.in_scope(stream)
        {
            entries.push(StreamEntry { stream, bytes });
        }
        entries.extend(
            documents
                .into_iter()
                .filter(|e| Some(e.stream) != open && channel.in_scope(e.stream)),
        );
        if link.client.tags_streams() {
            // One snapshot per stream (ADR 17n3 notes 2026-12-22); a whole one converts the room.
            let convert = channel.tagged.scope.is_none();
            link.client
                .upload_stream_snapshots(&entries, covers_seq, convert)?;
        } else {
            let parts = split_snapshot(&encode_snapshot_stream(&entries), snapshot_id);
            link.client.upload_snapshot_parts(&parts, covers_seq)?;
        }
        channel.snapshot_due = None;
        channel.tagged.scope = None;
        let leave = link.leave_after_snapshot;
        self.sync_pump();
        if leave {
            // A person leave waited for this snapshot (ADR 0041 decision 3).
            self.leave_after_snapshot();
        }
        Ok(())
    }

    /// The open document as a workspace snapshot carries it: without the edits that did not go
    /// out (held while the link is offline or refused, or kept back by a Discard), which a later
    /// Discard may still drop (`specs/yccg-cloud` criterion 51 h, c1 fix round 13, R13).
    ///
    /// # Errors
    /// `Ended` when it cannot be packed, or when the version that went out lacks a record written
    /// into the file on this link: the relay prunes what a snapshot covers, so it stays due.
    pub(super) fn snapshot_open_document(&mut self) -> Result<Vec<u8>, SessionError> {
        let ended = |_| SessionError::Ended;
        let unsent = self
            .gone_out()
            .filter(|out| !self.document.is_view_only() && *out != self.document.version());
        let Some(out) = unsent else {
            self.write_project_colours();
            return pack(&self.document, super::APP_VERSION).map_err(ended);
        };
        let link = self.sync.as_ref().ok_or(SessionError::Ended)?;
        let channel = link.workspace.as_ref().ok_or(SessionError::Ended)?;
        let then = self
            .document
            .at_version(&out, self.peer.wrapping_add(4))
            .map_err(|_| SessionError::Ended)?;
        let written = channel.stream.and_then(|id| channel.written.get(&id));
        if written.is_some_and(|(end, _)| !then.holds_updates(end)) {
            return Err(SessionError::Ended);
        }
        // Its pictures: those it shows and those that went out or came in, never a held edit's.
        let mut pictures = super::sync_records::received_assets(&then);
        pictures.extend(link.assets.iter().cloned());
        for bytes in pictures.iter().filter_map(|hash| self.document.asset(hash)) {
            then.insert_asset(&bytes).map_err(|_| SessionError::Ended)?;
        }
        then.set_workspace_share(self.document.workspace_share());
        pack(&then, super::APP_VERSION).map_err(ended)
    }

    /// The open workspace document's version whose changes went out or came in: the exported and
    /// the acknowledged one with every received record the document holds, also while a bind's
    /// first export still waits and `exported` alone is not exact.
    fn gone_out(&self) -> Option<DocumentVersion> {
        let link = self.sync.as_ref()?;
        let channel = link.workspace.as_ref()?;
        channel.stream?;
        let known = self.document.version_join(&link.exported, &link.synced);
        Some(
            channel
                .unsaved
                .iter()
                .filter(|item| matches!(item.kind, BackgroundKind::Update | BackgroundKind::Sent))
                .fold(known, |held, item| {
                    self.document.held_after(&held, &item.bytes)
                }),
        )
    }

    /// The files of a join to write, folders first, in order.
    pub fn take_workspace_writes(&mut self) -> Vec<WorkspaceWrite> {
        self.workspace_channel_mut()
            .map(|c| c.writes.drain(..).collect())
            .unwrap_or_default()
    }

    /// The next file of a join to write, `None` when there is none.
    pub fn next_workspace_write(&mut self) -> Option<WorkspaceWrite> {
        self.workspace_channel_mut()?.writes.pop_front()
    }

    /// The host wrote the joined document `document`'s file.
    pub fn workspace_document_written(&mut self, document: [u8; 16]) {
        if let Some(channel) = self.workspace_channel_mut() {
            channel.document_written(document);
        }
        self.bump_share_revision();
    }

    /// The records of documents that are not open, for the background writer; they keep the
    /// marker cursor back until [`Session::background_written`].
    pub fn take_background(&mut self) -> Vec<BackgroundItem> {
        self.workspace_channel_mut()
            .map(WorkspaceChannel::take_background)
            .unwrap_or_default()
    }

    /// The next record for the background writer; it keeps the marker cursor back until
    /// [`Session::background_written`].
    pub fn take_background_one(&mut self) -> Option<BackgroundItem> {
        let channel = self.workspace_channel_mut()?;
        let item = channel.background.pop_front()?;
        channel
            .handed
            .entry(item.document)
            .or_default()
            .push(item.clone());
        Some(item)
    }

    /// Whether the host may write `document`'s file in the background: never the open one.
    #[must_use]
    pub fn workspace_may_write(&self, document: [u8; 16]) -> bool {
        self.workspace_channel()
            .is_some_and(|c| c.stream != Some(document))
    }

    /// The background writer wrote `document`'s file with every record up to `through`.
    pub fn background_written(&mut self, document: [u8; 16], through: u64) {
        if let Some(channel) = self.workspace_channel_mut() {
            channel.background_written(document, through);
        }
    }

    /// What the background writer gave for `document`'s file did not reach it (the editor took the
    /// workspace over, or the host refused the write): its records are handed out again, since the
    /// writer forgot them with its answer (`specs/yccg-cloud` c1 fix round 13, R11).
    pub fn background_unwritten(&mut self, document: [u8; 16]) {
        if let Some(channel) = self.workspace_channel_mut() {
            channel.background_unwritten(document);
        }
    }

    /// The background writer could not import `document`'s records into its file (one builds on
    /// history the file lacks): they stay waiting, keep the cursor before them, and the document's
    /// stream is fetched again from its snapshot (without `Fetch` the room), once per head, so
    /// what they build on comes back (`specs/yccg-cloud` c1 fix round 7, c1 review 3 item 1); the
    /// document fails from now on (`workspace_stuck`).
    pub fn background_write_failed(&mut self, document: [u8; 16]) {
        let Some(channel) = self.workspace_channel_mut() else {
            return;
        };
        channel.stuck.write_failed(document);
        let Some(seq) = channel
            .handed
            .get(&document)
            .and_then(|items| items.iter().map(|item| item.seq).min())
        else {
            return;
        };
        self.repair_stream(document, seq);
    }

    /// The marker's files when they changed since the last call (the host writes them).
    pub fn take_workspace_marker(&mut self) -> Option<MarkerFiles> {
        let link = self.sync.as_mut()?;
        if link.ended.is_some() {
            return None;
        }
        let cursor = link.client.cursor();
        let channel = link.workspace.as_mut()?;
        if channel.joining {
            return None;
        }
        let persisted = channel.persisted_cursor(cursor);
        if !channel.marker_changed && persisted == channel.marker_cursor {
            return None;
        }
        let record = WorkspaceRoomRecord {
            server: link.server.clone(),
            workspace: channel.workspace,
            server_seq: persisted,
            synced_version: channel.list_synced.clone(),
        };
        let files = MarkerFiles {
            share_json: record.to_bytes().ok()?,
            keyring_log: encode_log(&link.client.keyring_entries()).ok()?,
            list: channel.list.snapshot().ok()?,
        };
        channel.marker_changed = false;
        channel.marker_cursor = persisted;
        Some(files)
    }
}

/// The entries of Share's prepared first snapshot, read back from its parts' plaintexts.
fn prepared_entries(parts: &[Vec<u8>]) -> Option<Vec<StreamEntry>> {
    let mut assembler = SnapshotAssembler::default();
    let mut entries = Vec::new();
    for part in parts {
        entries.extend(assembler.push_part(part).ok()?);
    }
    assembler.is_complete().then_some(entries)
}
