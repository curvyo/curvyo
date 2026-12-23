//! `WorkspaceChannel`'s background queue (`specs/0095-workspace` criteria 31 and 32): the records
//! of documents that are not open, handed to the host's writer and held until it reports them
//! written. Moved out of `workspace_channel` unchanged (c2 stage 3 leftovers).

use std::collections::BTreeSet;

use super::workspace_channel::{BackgroundItem, WorkspaceChannel};

impl WorkspaceChannel {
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
        self.stuck.written(document);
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
}
