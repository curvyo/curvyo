//! The workspace part of a sync link (`specs/0095-workspace` criteria 28 to 33, ADR 0037
//! decisions 5, 7 and 8): it routes the opened records of the workspace room by their inner
//! stream.
//!
//! The list stream goes into the list replica, the open document's stream to the editing
//! session, every other document's stream into the background queue that the host writes into
//! the files. A snapshot's parts are reassembled in `workspace_snapshot_route`; on a join its
//! streams become file writes. The marker cursor ([`WorkspaceChannel::persisted_cursor`]) never passes a record that is not
//! in a file yet.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use curvyo_document_core::{
    AssetHash, DocumentVersion, EntryKind, ListNodeId, UpdatesEnd, WorkspaceList,
};
use curvyo_sync_core::{RecordKind, SnapshotAssembler, StreamEntry, decode_inner_record};

/// What a background record carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundKind {
    /// Loro updates to import.
    Update,
    /// A picture's bytes for the asset store.
    Asset,
    /// The document's container bytes from a workspace snapshot, to merge.
    Container,
    /// Loro updates of this device's own edits of a document left unsaved (c1 UX pass 5, N22):
    /// pushed, but the room may not have acknowledged them yet, so they never advance a file's
    /// acknowledged version (c1 UX pass 6, N22).
    Sent,
}

/// One record of a document that is not open, waiting to be written into its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundItem {
    /// The room sequence it came with.
    pub seq: u64,
    /// The document id.
    pub document: [u8; 16],
    /// What it carries.
    pub kind: BackgroundKind,
    /// The payload, without the inner header.
    pub bytes: Vec<u8>,
}

/// Where a document of the workspace keeps its file on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentPlace {
    /// At this path in the folder (the last component ends in `.curvyo`).
    File(Vec<String>),
    /// Deleted from the list: its kept copy in the marker directory (criterion 40).
    Deleted,
}

/// A file the host writes into the workspace folder, in order: folders before what lies in
/// them (a join, criterion 28).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceWrite {
    /// Create this folder.
    Folder {
        /// Its path, one component per entry.
        path: Vec<String>,
    },
    /// Create this document file (the last component ends in `.curvyo`).
    Document {
        /// Its path.
        path: Vec<String>,
        /// The document id.
        document: [u8; 16],
        /// The sequence the bytes hold the room up to.
        seq: u64,
        /// The container bytes.
        bytes: Vec<u8>,
    },
    /// Keep this deleted document's state as its kept copy (a joined snapshot carries it, so
    /// the joiner can restore it too; criterion 40).
    Deleted {
        /// The document id.
        document: [u8; 16],
        /// The container bytes.
        bytes: Vec<u8>,
    },
}

/// Where an opened record goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Routed {
    /// To the open document, as a `0092` record of its own.
    Open(RecordKind, Vec<u8>),
    /// Nowhere further: the list took it, it was queued, or it was refused (`false`).
    Done(bool),
}

/// The workspace state of one sync link.
pub(super) struct WorkspaceChannel {
    pub(super) workspace: [u8; 16],
    /// The workspace's name (its folder's), for the texts.
    pub(super) name: String,
    pub(super) list: WorkspaceList,
    /// The list's Loro peer, the inner header of its records.
    pub(super) list_peer: u64,
    /// The list version whose changes went out.
    pub(super) list_exported: DocumentVersion,
    /// The list version each queued list push brings the relay to.
    pub(super) list_pushed: BTreeMap<u64, DocumentVersion>,
    /// The list version the relay acknowledged last.
    pub(super) list_synced: DocumentVersion,
    /// The open document's id, when it is a document of this workspace.
    pub(super) stream: Option<[u8; 16]>,
    /// Records applied to the open document since its file was last saved; they go back to the
    /// background queue when it is left unsaved.
    pub(super) unsaved: Vec<BackgroundItem>,
    /// Records of `unsaved` the open document does not hold (they build on history it lacks),
    /// by sequence and whether it is an own sent edit: a save never counts them as written and
    /// the workspace is not "Synced" while one waits (`specs/yccg-cloud` c1 fix round 7).
    pub(super) unapplied: BTreeSet<(u64, bool)>,
    /// When a record of `unapplied` is tried again next (`workspace_retry`).
    pub(super) retry_at: Option<curvyo_sync_core::Millis>,
    /// Records of other documents not yet handed to the host.
    pub(super) background: VecDeque<BackgroundItem>,
    /// Records handed to the host and not yet reported written, by document.
    pub(super) handed: BTreeMap<[u8; 16], Vec<BackgroundItem>>,
    /// File writes not yet taken by the host, and those taken but not reported written.
    pub(super) writes: VecDeque<WorkspaceWrite>,
    pub(super) writes_pending: BTreeMap<[u8; 16], u64>,
    /// The snapshot being reassembled and its sequence.
    pub(super) assembling: Option<(u64, SnapshotAssembler)>,
    /// Joining: the first snapshot gives the list and every document as a new file.
    pub(super) joining: bool,
    /// A joined document needs a feature of a newer build (ADR dqvc, sync join): its name and
    /// the first release that has it. The join is refused and nothing of it is written.
    pub(super) refused: Option<(String, Option<String>)>,
    /// Documents of the joined snapshot written so far and how many the list names.
    pub(super) received: Option<(usize, usize)>,
    /// The parts of the first snapshot, prepared by Share before the room exists.
    pub(super) prepared: Option<Vec<Vec<u8>>>,
    /// A snapshot the room asked for that the host has to build (decision 8), with the sequence
    /// it covers.
    pub(super) snapshot_due: Option<u64>,
    /// Whether the marker's files changed since the host last took them.
    pub(super) marker_changed: bool,
    /// This device committed a change of the list since the page last took the workspace's
    /// summary (`yccg-cloud` criterion 45a, ADR 17n3 note 2026-12-17).
    pub(super) summary_due: bool,
    /// The marker cursor the host last took.
    pub(super) marker_cursor: u64,
    /// The documents' file bytes the host gave for the snapshot being built.
    pub(super) snapshot_documents: Vec<StreamEntry>,
    /// This device's label: its own deletions show no notice.
    pub(super) me: String,
    /// Notices of other members' list changes not yet shown.
    pub(super) notices: Vec<String>,
    /// The labels of other members by the Loro peer of their list replica, learnt from their
    /// presence: a rename or move notice names its author ("Someone" when unknown).
    pub(super) authors: HashMap<u64, String>,
    /// Acknowledgements not yet in the files.
    pub(super) marks: super::workspace_marks::StoredMarks,
    /// What was written into the documents' files on this link, by document, with the highest
    /// sequence of it (memory only): a file that lacks some of it was written over
    /// (`workspace_lacking`).
    pub(super) written: BTreeMap<[u8; 16], (UpdatesEnd, u64)>,
    /// Pictures the room holds by document, as its asset records and acknowledgements showed
    /// them this session (memory only): never sent again.
    pub(super) room_assets: BTreeMap<[u8; 16], BTreeSet<AssetHash>>,
    /// The holder's sweep of this link (`workspace_sweep`).
    pub(super) sweep: super::workspace_sweep::Sweep,
}

impl WorkspaceChannel {
    pub(super) fn new(workspace: [u8; 16], name: &str, list: WorkspaceList, peer: u64) -> Self {
        let version = list.version();
        Self {
            workspace,
            name: name.to_owned(),
            list,
            list_peer: peer,
            list_exported: version.clone(),
            list_pushed: BTreeMap::new(),
            list_synced: version,
            stream: None,
            unsaved: Vec::new(),
            unapplied: BTreeSet::new(),
            retry_at: None,
            background: VecDeque::new(),
            handed: BTreeMap::new(),
            writes: VecDeque::new(),
            writes_pending: BTreeMap::new(),
            assembling: None,
            joining: false,
            refused: None,
            received: None,
            prepared: None,
            snapshot_due: None,
            marker_changed: true,
            summary_due: false,
            marker_cursor: 0,
            snapshot_documents: Vec::new(),
            me: String::new(),
            notices: Vec::new(),
            authors: HashMap::new(),
            marks: super::workspace_marks::StoredMarks::default(),
            written: BTreeMap::new(),
            room_assets: BTreeMap::new(),
            sweep: super::workspace_sweep::Sweep::default(),
        }
    }

    /// Routes one opened record of the room.
    pub(super) fn route(&mut self, seq: u64, kind: RecordKind, bytes: &[u8]) -> Routed {
        if kind == RecordKind::Snapshot {
            return self.route_part(seq, bytes);
        }
        let Ok((header, payload)) = decode_inner_record(bytes) else {
            return Routed::Done(false);
        };
        if header.stream == self.workspace {
            return Routed::Done(self.import_list(Some(header.peer), payload));
        }
        if self.joining {
            // Before the snapshot gave the documents, a live record has no file to go into:
            // the snapshot's tail is delivered after it, in order.
            return Routed::Done(true);
        }
        let item = BackgroundItem {
            seq,
            document: header.stream,
            kind: if kind == RecordKind::Asset {
                BackgroundKind::Asset
            } else {
                BackgroundKind::Update
            },
            bytes: payload.to_vec(),
        };
        if self.stream == Some(header.stream) {
            self.unsaved.push(item);
            return Routed::Open(kind, payload.to_vec());
        }
        if kind == RecordKind::Asset {
            self.room_holds(header.stream, &[AssetHash::of(payload)]);
        }
        self.background.push_back(item);
        Routed::Done(true)
    }

    /// Imports list changes; `author` is the list peer of the record's sender (none for a
    /// snapshot).
    pub(super) fn import_list(&mut self, author: Option<u64>, bytes: &[u8]) -> bool {
        let before = self.list.entries();
        let deleted_before: HashSet<ListNodeId> =
            self.list.deleted_entries().iter().map(|e| e.node).collect();
        let Ok(report) = self.list.import_updates(bytes) else {
            return false;
        };
        // Own changes go out at the tick they are made (and a resumed list's before its first
        // record arrives), so an import moves the export along with the list.
        self.list_exported = self.list.version();
        self.list_settle();
        self.marker_changed = true;
        self.notices.extend(super::workspace_notices::list_notices(
            &before,
            &self.list.entries(),
            &deleted_before,
            &self.list.deleted_entries(),
            !report.dropped_moves.is_empty(),
            &super::workspace_notices::NoticeNames {
                author: author
                    .and_then(|peer| self.authors.get(&peer))
                    .map_or("", String::as_str),
                me: &self.me,
                workspace: &self.name,
            },
        ));
        true
    }

    /// The room holds the whole list when no own push of it waits and every own change went out
    /// (c1 UX pass 4, N15): what came in came from the room, so the list is acknowledged.
    pub(super) fn list_settle(&mut self) {
        if self.list_pushed.is_empty() && self.list.version() == self.list_exported {
            self.list_synced = self.list.version();
        }
    }

    /// The file path of the document `id` as the list places it.
    pub(super) fn document_path(&self, id: [u8; 16]) -> Option<Vec<String>> {
        let entry = self
            .list
            .entries()
            .into_iter()
            .find(|e| e.document == Some(id))?;
        let mut path = entry.path;
        let last = path.last_mut()?;
        last.push_str(".curvyo");
        Some(path)
    }

    /// The host wrote the join's file of `document`.
    pub(super) fn document_written(&mut self, document: [u8; 16]) {
        if self.writes_pending.remove(&document).is_some() {
            self.marker_changed = true;
        }
    }

    /// The background records not yet handed out; they stay counted until reported written.
    pub(super) fn take_background(&mut self) -> Vec<BackgroundItem> {
        let items: Vec<BackgroundItem> = self.background.drain(..).collect();
        for item in &items {
            self.handed
                .entry(item.document)
                .or_default()
                .push(item.clone());
        }
        items
    }

    /// The holder changes (c1 fix round 4, R2): records handed to its writer and not reported
    /// written go back to the front of the queue, for the next holder's writer (a second import
    /// of them is idempotent).
    pub(super) fn return_handed(&mut self) {
        let mut items: Vec<BackgroundItem> = std::mem::take(&mut self.handed)
            .into_values()
            .flatten()
            .chain(self.background.drain(..))
            .collect();
        items.sort_by_key(|item| item.seq);
        self.background = items.into();
    }

    /// The records handed out for `document` did not reach its file: they go back to the front of
    /// the queue (c1 fix round 13, R11; a second import of one that did is idempotent).
    pub(super) fn background_unwritten(&mut self, document: [u8; 16]) {
        for item in self.handed.remove(&document).into_iter().flatten().rev() {
            self.background.push_front(item);
        }
    }

    /// The host wrote `document`'s file with every record up to `through`.
    pub(super) fn background_written(&mut self, document: [u8; 16], through: u64) {
        self.marks.file_written(document);
        if let Some(items) = self.handed.remove(&document) {
            let (written, waiting): (Vec<_>, Vec<_>) =
                items.into_iter().partition(|item| item.seq <= through);
            self.in_file(&written);
            if !waiting.is_empty() {
                self.handed.insert(document, waiting);
            }
            self.marker_changed = true;
        }
    }

    /// `items` are in their documents' files now. A snapshot's container and a picture are not
    /// counted: their changes are not read here (ADR 0037 decision 8 keeps that off the page).
    fn in_file(&mut self, items: &[BackgroundItem]) {
        for item in items {
            if matches!(item.kind, BackgroundKind::Update | BackgroundKind::Sent) {
                let (end, through) = self.written.entry(item.document).or_default();
                end.add(&item.bytes);
                *through = (*through).max(item.seq);
            }
        }
    }

    /// The room holds these pictures of `document`.
    pub(super) fn room_holds(&mut self, document: [u8; 16], assets: &[AssetHash]) {
        if !assets.is_empty() {
            self.room_assets
                .entry(document)
                .or_default()
                .extend(assets.iter().cloned());
        }
    }

    /// The highest sequence a save of the open document may count as written: every record of
    /// `unsaved` up to it is in the document, none it does not hold (c1 fix round 7).
    pub(super) fn applied_through(&self) -> Option<u64> {
        let below = self.unapplied.iter().map(|(seq, _)| *seq).min();
        self.unsaved
            .iter()
            .map(|item| item.seq)
            .filter(|seq| below.is_none_or(|lowest| *seq < lowest))
            .max()
    }

    /// The open document's file was saved with every record applied up to `through`.
    pub(super) fn open_saved(&mut self, through: u64) {
        let (written, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.unsaved)
            .into_iter()
            .partition(|item| item.seq <= through);
        self.unsaved = waiting;
        if !written.is_empty() {
            self.in_file(&written);
            self.marker_changed = true;
        }
    }

    /// The open document `stream` is left unsaved with `bytes`, its edits the room has taken:
    /// they wait for its file like a received record (at `seq`, the session's cursor), so the
    /// background writer writes them in (c1 UX pass 5, N22).
    pub(super) fn keep_sent(&mut self, stream: [u8; 16], seq: u64, bytes: Vec<u8>) {
        self.unsaved.push(BackgroundItem {
            seq,
            document: stream,
            kind: BackgroundKind::Sent,
            bytes,
        });
    }

    /// The open document becomes `stream` (or none): records of the one left unsaved go back to
    /// the background queue; records of the new one not yet in its file are returned, to be
    /// applied to it.
    pub(super) fn switch_stream(&mut self, stream: Option<[u8; 16]>) -> Vec<BackgroundItem> {
        let left: Vec<BackgroundItem> = std::mem::take(&mut self.unsaved);
        // What the left document did not hold goes to its file's writer with the rest.
        self.unapplied.clear();
        let mut queue: Vec<BackgroundItem> = self.background.drain(..).chain(left).collect();
        self.stream = stream;
        let mut opened = Vec::new();
        if let Some(id) = stream {
            opened.extend(self.handed.remove(&id).unwrap_or_default());
            let (mine, rest): (Vec<_>, Vec<_>) = queue.into_iter().partition(|i| i.document == id);
            opened.extend(mine);
            queue = rest;
        }
        queue.sort_by_key(|item| item.seq);
        opened.sort_by_key(|item| item.seq);
        self.background = queue.into();
        self.unsaved.clone_from(&opened);
        opened
    }

    /// The highest sequence the marker may name: every record up to it is in a file (ADR 0037
    /// decision 8), and so is every own acknowledged push (note 2026-12-17). `cursor` is the
    /// session's.
    pub(super) fn persisted_cursor(&self, cursor: u64) -> u64 {
        let waiting = self
            .unsaved
            .iter()
            .chain(&self.background)
            .chain(self.handed.values().flatten())
            .map(|item| item.seq)
            .chain(self.writes_pending.values().copied())
            .chain(self.marks.hold())
            .min();
        let cursor = waiting.map_or(cursor, |seq| cursor.min(seq.saturating_sub(1)));
        if self.joining { 0 } else { cursor }
    }

    /// Whether every record of a document that is not open up to `covers` is in its file, so
    /// the files can go into a snapshot covering it.
    pub(super) fn files_hold(&self, covers: u64) -> bool {
        self.background
            .iter()
            .chain(self.handed.values().flatten())
            .all(|item| item.seq > covers)
            && self.writes_pending.values().all(|seq| *seq > covers)
    }

    /// Whether a snapshot covering `covers` may be built now: the files hold every record up to
    /// it, no own acknowledged change up to it is missing from its file, and the open document
    /// lacks no record up to it. The relay prunes what a snapshot covers, so one built without a
    /// change would lose it for every later join (c1 fix round 8, R2).
    pub(super) fn snapshot_holds(&self, covers: u64) -> bool {
        self.files_hold(covers)
            && self.marks.hold().is_none_or(|seq| seq > covers)
            && self.unapplied.iter().all(|(seq, _)| *seq > covers)
    }

    /// Where the document `id` keeps its file: at the list's place, as a kept copy when it is
    /// deleted, `None` when the list does not know it (yet).
    pub(super) fn document_place(&self, id: [u8; 16]) -> Option<DocumentPlace> {
        if let Some(path) = self.document_path(id) {
            return Some(DocumentPlace::File(path));
        }
        self.list
            .tombstoned_documents()
            .contains(&id)
            .then_some(DocumentPlace::Deleted)
    }

    /// Every document of the workspace but the open one, with its place: the listed ones and
    /// the deleted ones, whose state stays in every snapshot (criterion 40).
    pub(super) fn closed_documents(&self) -> Vec<([u8; 16], DocumentPlace)> {
        let mut out: Vec<([u8; 16], DocumentPlace)> = self
            .list
            .entries()
            .into_iter()
            .filter_map(|entry| {
                let id = entry.document?;
                let mut path = entry.path;
                path.last_mut()?.push_str(".curvyo");
                Some((id, DocumentPlace::File(path)))
            })
            .collect();
        let mut deleted: Vec<[u8; 16]> = self.list.tombstoned_documents().into_iter().collect();
        deleted.sort_unstable();
        out.extend(deleted.into_iter().map(|id| (id, DocumentPlace::Deleted)));
        out.retain(|(id, _)| Some(*id) != self.stream);
        out
    }

    /// "Receiving 7 of 20" while a join's documents arrive.
    /// Documents whose records wait for their files (queued or with the background writer).
    pub(super) fn waiting_documents(&self) -> usize {
        self.documents_waiting().len()
    }

    /// The documents whose records wait for their files.
    pub(super) fn documents_waiting(&self) -> BTreeSet<[u8; 16]> {
        let mut documents: BTreeSet<[u8; 16]> = self.handed.keys().copied().collect();
        documents.extend(self.background.iter().map(|item| item.document));
        documents
    }

    /// The documents the list shows.
    pub(super) fn document_count(&self) -> usize {
        self.list
            .entries()
            .iter()
            .filter(|e| e.kind == EntryKind::Document)
            .count()
    }

    pub(super) fn receiving(&self) -> Option<(usize, usize)> {
        let (done, total) = self.received?;
        let written = done.saturating_sub(self.writes_pending.len());
        (self.joining || written < total).then_some((written, total))
    }
}

#[cfg(test)]
#[path = "workspace_channel_tests.rs"]
mod tests;
