//! How the parts of a workspace snapshot reach a sync link's workspace state (`specs/0095-workspace`
//! criteria 28 and 40, ADR 0037 decision 8): on a join they become the list and file writes,
//! later they are queued like any other record of a document.

use curvyo_document_core::{EntryKind, WorkspaceList};
use curvyo_sync_core::{RecordKind, SnapshotAssembler, StreamEntry};

use super::workspace_channel::{
    BackgroundItem, BackgroundKind, Routed, WorkspaceChannel, WorkspaceWrite,
};

impl WorkspaceChannel {
    /// One part of a workspace snapshot: its completed streams are routed.
    pub(super) fn route_part(&mut self, seq: u64, part: &[u8]) -> Routed {
        let starts_new = self.assembling.as_ref().is_none_or(|(at, _)| *at != seq);
        if starts_new {
            self.assembling = Some((seq, SnapshotAssembler::default()));
        }
        let Some((_, assembler)) = self.assembling.as_mut() else {
            return Routed::Done(false);
        };
        let Ok(entries) = assembler.push_part(part) else {
            self.assembling = None;
            return Routed::Done(false);
        };
        let complete = assembler.is_complete();
        let mut open: Option<Vec<u8>> = None;
        let mut fine = true;
        for entry in entries {
            match self.snapshot_entry(seq, entry) {
                Routed::Open(_, bytes) => open = Some(bytes),
                Routed::Done(ok) => fine &= ok,
            }
        }
        // A tagged room's untagged snapshot has no entry: the join goes on with the streams'.
        if complete {
            self.assembling = None;
            if self.tagged.list_received {
                self.joining = false;
            }
        }
        match open {
            Some(bytes) => Routed::Open(RecordKind::Snapshot, bytes),
            None => Routed::Done(fine),
        }
    }

    pub(super) fn snapshot_entry(&mut self, seq: u64, entry: StreamEntry) -> Routed {
        if entry.stream == self.workspace {
            if self.joining {
                let Ok(list) = WorkspaceList::from_snapshot(self.list_peer, &entry.bytes) else {
                    return Routed::Done(false);
                };
                self.list = list;
                self.list_exported = self.list.version();
                self.list_synced = self.list.version();
                self.marker_changed = true;
                self.queue_folders();
                self.tagged.list_received = true;
                return Routed::Done(self.route_held_back());
            }
            return Routed::Done(self.import_list(None, &entry.bytes));
        }
        if self.joining && !self.tagged.list_received {
            // A tagged room sends its streams' snapshots by tag: a document's may come before
            // the list that places it.
            self.tagged.held_back.push((seq, entry));
            return Routed::Done(true);
        }
        if self.joining {
            let Some(path) = self.document_path(entry.stream) else {
                if self.list.tombstoned_documents().contains(&entry.stream) {
                    self.writes_pending.insert(entry.stream, seq);
                    self.writes.push_back(WorkspaceWrite::Deleted {
                        document: entry.stream,
                        bytes: entry.bytes,
                    });
                }
                return Routed::Done(true);
            };
            // The registry of the sender against this build's: a feature this build cannot
            // work with refuses the join before a byte is written; a `readonly` one opens the
            // file view only (`Session::open`).
            if let Err(curvyo_document_core::OpenError::FeatureRequired { feature, since }) =
                curvyo_document_core::check_recovery_copy(&entry.bytes)
            {
                self.refused.get_or_insert((feature, since));
                return Routed::Done(true);
            }
            if let Some((done, _)) = self.received.as_mut() {
                *done += 1;
            }
            self.note_safe_name(entry.stream, &path);
            self.writes_pending.insert(entry.stream, seq);
            self.writes.push_back(WorkspaceWrite::Document {
                path,
                document: entry.stream,
                seq,
                bytes: entry.bytes,
            });
            return Routed::Done(true);
        }
        let item = BackgroundItem {
            seq,
            document: entry.stream,
            kind: BackgroundKind::Container,
            bytes: entry.bytes,
        };
        if self.stream == Some(entry.stream) {
            let bytes = item.bytes.clone();
            self.unsaved.push(item);
            return Routed::Open(RecordKind::Snapshot, bytes);
        }
        self.background.push_back(item);
        Routed::Done(true)
    }

    /// Every folder of the list, parents first, as writes; the count of documents to receive.
    fn queue_folders(&mut self) {
        let entries = self.list.entries();
        let documents = entries
            .iter()
            .filter(|e| e.kind == EntryKind::Document)
            .count();
        self.received = Some((0, documents));
        for entry in entries {
            if entry.kind == EntryKind::Folder {
                self.writes
                    .push_back(WorkspaceWrite::Folder { path: entry.path });
            }
        }
    }

    /// A document arriving under a name this file system refuses is written under its safe
    /// name and the maker is told (`specs/0096-own-devices-sync` criterion 15); its id stays.
    fn note_safe_name(&mut self, id: [u8; 16], path: &[String]) {
        let Some(node) = self.list.find_document(id) else {
            return;
        };
        let (Some(stored), Some(file)) = (self.list.stored_name(node), path.last()) else {
            return;
        };
        if curvyo_document_core::check_entry_name(&stored).is_err() {
            let shown = file.strip_suffix(".curvyo").unwrap_or(file);
            self.notices
                .push(curvyo_ui_core::devices_text::renamed_file_notice(
                    &stored, shown,
                ));
        }
    }
}
