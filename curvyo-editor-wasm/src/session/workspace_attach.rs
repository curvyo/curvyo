//! `Session`'s joining of the open workspace document with its own file: after a link was handed to
//! it (`specs/yccg-cloud` c1 fix round 8, UX pass 7 N22 and N24), and before a save replaces the
//! file (c1 fix round 12, N47), so what another holder's writer wrote into the file stays.

use curvyo_document_core::{Document, WorkspaceShareRecord, unpack};

use super::Session;

/// What joining the open document with its file did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Joined {
    /// The document holds everything of the file already, or it is another document's file.
    Nothing,
    /// The file's changes went into the document.
    Changed,
    /// The file holds changes that could not go in.
    Refused,
}

impl Session {
    /// The open workspace document's file `file`, read again after the link was attached: the
    /// previous holder's background writer may have written records into it after the editor
    /// read it, and reported them written, so the link no longer carries them. They are the
    /// room's, so they go into the open document as received records: no unsaved change, never
    /// sent again. `true` when the document changed; `false` for a file of another document or
    /// one the document already holds. When the document still lacks something the marker's cursor
    /// covers, the file was written over: the room is read again (c1 fix round 12, N47).
    pub fn workspace_merge_open_file(&mut self, file: &[u8]) -> bool {
        let Some(own) = self.workspace_share_record() else {
            return false;
        };
        let joined = self.join_file(&own, file);
        if let Some(seq) = self.covered_lacking(own.document, &self.document) {
            self.refetch(seq);
        }
        joined == Joined::Changed
    }

    /// Whether the open document is one of a workspace, linked here or not.
    #[must_use]
    pub fn is_workspace_document(&self) -> bool {
        self.workspace_share_record().is_some() || self.document.workspace_share().is_some()
    }

    /// The file a save is about to replace, read just before the document is packed: what a
    /// workspace's writer wrote into it goes into the document first, with a link or without one
    /// (a workspace document opened as a local file, N39 and N47), since the marker's cursor may
    /// have passed it. Whether the save may replace the file: `false` when it holds changes of
    /// this document that cannot go in.
    pub fn workspace_join_file(&mut self, file: &[u8]) -> bool {
        self.workspace_share_record()
            .or_else(|| self.document.workspace_share())
            .is_none_or(|own| self.join_file(&own, file) != Joined::Refused)
    }

    /// Joins the open document `own` names with `file`; the file's changes are the room's or this
    /// device's own saved ones, so they are no unsaved change.
    fn join_file(&mut self, own: &WorkspaceShareRecord, file: &[u8]) -> Joined {
        let Ok(opened) = unpack(self.peer.wrapping_add(3), file) else {
            return Joined::Nothing;
        };
        let Some(record) = opened
            .workspace_share()
            .filter(|r| r.workspace == own.workspace && r.document == own.document)
        else {
            return Joined::Nothing;
        };
        let file_version = opened.version();
        if self.document.holds_version(&file_version) {
            return Joined::Nothing;
        }
        let before = self.document.version();
        let clean = before == self.saved;
        if !self.merge_snapshot(file) {
            return Joined::Refused;
        }
        // A record that waited for what the file brought goes in now.
        self.retry_unapplied();
        self.discard_follows(&before);
        if clean {
            self.saved = self.document.version();
        }
        // The file's acknowledged version counts once the document holds it.
        let acknowledged = |document: &Document, synced| {
            if document.holds_version(&record.synced_version) {
                document.version_join(synced, &record.synced_version)
            } else {
                synced.clone()
            }
        };
        if let Some(link) = self.sync.as_mut().filter(|l| l.workspace.is_some()) {
            if !link.export_wait {
                link.exported = self.document.version_join(&link.exported, &file_version);
            }
            link.synced = acknowledged(&self.document, &link.synced);
            link.changed = true;
            link.revision = link.revision.wrapping_add(1);
        } else if let Some(mut share) = self.document.workspace_share() {
            share.synced_version = acknowledged(&self.document, &share.synced_version);
            self.document.set_workspace_share(Some(share));
        }
        self.refresh_document_fonts();
        self.drop_gone_from_selection();
        Joined::Changed
    }
}
