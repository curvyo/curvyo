//! The workspace list's registers and summary as this session writes and reads them, with the
//! state of a new workspace's first snapshot (`specs/yccg-cloud` c1, `ux-notes.md` 18.10 answers
//! A1 to A4).

use curvyo_document_core::{ByteCount, DocumentSummary, ListError, UnixMillis, WorkspaceSummary};
use curvyo_sync_core::{Millis, NackReason, ShareSnapshot, thumbnail_hash};
use curvyo_ui_core::cloud_access_text::Access;
use curvyo_ui_core::cloud_list_text::NotMade;

use super::Session;
use super::sync::SyncEnd;

/// Where a new workspace's making stands, as the form shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MakeVerdict {
    /// The room is not admitted or its first snapshot is not stored yet.
    Waiting,
    /// The relay stored the first snapshot: the room is made.
    Stored,
    /// Nothing was made, and why (the words are `cloud_list_text::not_made`).
    Refused(NotMade),
}

impl Session {
    /// A save of the open workspace document wrote `bytes` of container at `now`: its
    /// registers `modified`, `bytes` and `pages` go into the list in one commit, and the list
    /// goes out with the next pump (`yccg-cloud` criterion 45b).
    ///
    /// # Errors
    /// [`ListError::NotFound`] without a shared workspace, without an open workspace document
    /// or when the list does not name it (yet).
    pub fn workspace_record_save(
        &mut self,
        bytes: ByteCount,
        now: UnixMillis,
    ) -> Result<(), ListError> {
        let document = self
            .workspace_channel()
            .and_then(|channel| channel.stream)
            .ok_or(ListError::NotFound)?;
        let pages = u32::try_from(self.document.pages().len()).unwrap_or(u32::MAX);
        self.record_document(document, bytes, pages, now, None)
    }

    /// A save of the open workspace document was written at `now`: its registers with the size
    /// of the container that save packed, the document without the previews (thumbnail, page
    /// pictures) a device joins into its own file, so the row is the size every device holds of
    /// it and does not jump at a first save (c1 UX pass 5, N23).
    ///
    /// # Errors
    /// As [`Session::workspace_record_save`]; [`ListError::NotFound`] before a written save.
    pub fn workspace_record_saved(&mut self, now: UnixMillis) -> Result<(), ListError> {
        self.workspace_record_saved_with_thumbnail(now, None)
    }

    /// As [`Session::workspace_record_saved`], with the thumbnail the save made (the container's
    /// `thumbnail.png`, or the page's 80 x 56 drawing of it): when it is a thumbnail picture
    /// (`is_thumbnail_png`), its sealed blob is queued before the list push and its hash goes
    /// into the `thumb` register in the same list commit (`specs/yccg-cloud` criterion 46 a, b).
    /// `None`, or a picture over 16 KiB, sends none and leaves the earlier one.
    ///
    /// # Errors
    /// As [`Session::workspace_record_saved`].
    pub fn workspace_record_saved_with_thumbnail(
        &mut self,
        now: UnixMillis,
        thumbnail: Option<&[u8]>,
    ) -> Result<(), ListError> {
        let bytes = self.saved_size.ok_or(ListError::NotFound)?;
        let document = self
            .workspace_channel()
            .and_then(|channel| channel.stream)
            .ok_or(ListError::NotFound)?;
        let pages = u32::try_from(self.document.pages().len()).unwrap_or(u32::MAX);
        self.record_document(document, ByteCount(bytes), pages, now, thumbnail)
    }

    /// The registers of workspace document `document` (a document of this session's workspace,
    /// open or not: Save to cloud writes the one it just adopted) in one list commit.
    ///
    /// # Errors
    /// [`ListError::NotFound`] without a shared workspace or when the list does not name it.
    pub fn workspace_record_document(
        &mut self,
        document: [u8; 16],
        bytes: ByteCount,
        pages: u32,
        now: UnixMillis,
    ) -> Result<(), ListError> {
        self.record_document(document, bytes, pages, now, None)
    }

    fn record_document(
        &mut self,
        document: [u8; 16],
        bytes: ByteCount,
        pages: u32,
        now: UnixMillis,
        thumbnail: Option<&[u8]>,
    ) -> Result<(), ListError> {
        let link = self.sync.as_mut().ok_or(ListError::NotFound)?;
        let channel = link.workspace.as_deref_mut().ok_or(ListError::NotFound)?;
        if channel.joining {
            return Err(ListError::NotFound);
        }
        let node = channel
            .list
            .entries()
            .into_iter()
            .find(|entry| entry.document == Some(document))
            .ok_or(ListError::NotFound)?
            .node;
        // The blob goes into the session before the list push that names it (ADR 17n3 note
        // 2026-12-22 decision 3); the register only when it was queued.
        let thumb = thumbnail
            .filter(|png| link.client.put_thumbnail(document, png).unwrap_or(false))
            .map(thumbnail_hash);
        channel.list.set_document_saved(
            node,
            DocumentSummary {
                modified: now,
                bytes,
                pages,
            },
            thumb,
        )?;
        channel.marker_changed = true;
        self.export_workspace_list();
        self.bump_share_revision();
        self.sync_pump();
        Ok(())
    }

    /// The workspace's summary as its list replica gives it (`WorkspaceSummary::of`); `None`
    /// without a shared workspace or while it is being joined.
    #[must_use]
    pub fn workspace_summary(&self) -> Option<WorkspaceSummary> {
        let channel = self.workspace_channel().filter(|c| !c.joining)?;
        Some(WorkspaceSummary::of(&channel.list))
    }

    /// The workspace's summary once after this device committed a change of the list (a save's
    /// registers, a document created, deleted, restored, moved or renamed in the tree, a move
    /// another program made), `None` when it committed none since the last take (ADR 17n3 note
    /// 2026-12-17: "written by a device after it committed a save or a list change"). Changes
    /// that arrived from the room never make it due.
    pub fn take_workspace_summary(&mut self) -> Option<WorkspaceSummary> {
        let channel = self.workspace_channel_mut().filter(|c| !c.joining)?;
        if !std::mem::take(&mut channel.summary_due) {
            return None;
        }
        Some(WorkspaceSummary::of(&channel.list))
    }

    /// The summary a first write may take (answer A1, architect review S6): only from a replica
    /// that is caught up with its room (online, not joining) and either names a document or is
    /// the version the room acknowledged, so a list that is not loaded yet never writes
    /// `documents 0`.
    #[must_use]
    pub fn workspace_first_summary(&self) -> Option<WorkspaceSummary> {
        let link = self.sync.as_ref().filter(|l| l.online)?;
        let channel = link.workspace.as_ref().filter(|c| !c.joining)?;
        let summary = WorkspaceSummary::of(&channel.list);
        let confirmed = channel.list.version() == channel.list_synced;
        (summary.documents.is_some_and(|d| d > 0) || confirmed).then_some(summary)
    }

    /// Whether the relay admitted this session's new room at least once and the session caught
    /// up with it (the room exists on the server since then, whatever the link's state now):
    /// Cancel then deletes it (architect review R1).
    #[must_use]
    pub fn workspace_room_admitted(&self) -> bool {
        self.sync
            .as_ref()
            .is_some_and(|link| link.client.share_snapshot().is_some())
    }

    /// Where a new workspace's first snapshot stands (answers A3 and A4): what the cloud refused
    /// comes first, then the relay's verdict on the snapshot.
    #[must_use]
    pub fn workspace_make_verdict(&self) -> MakeVerdict {
        let Some(link) = self.sync.as_ref() else {
            return MakeVerdict::Refused(NotMade::Refused);
        };
        match link.cloud.access() {
            Some(Access::LoginRequired) => return MakeVerdict::Refused(NotMade::LoginRequired),
            Some(Access::AccountDisabled) => {
                return MakeVerdict::Refused(NotMade::AccountDisabled);
            }
            Some(Access::NeedsNewer) => return MakeVerdict::Refused(NotMade::Refused),
            None => {}
        }
        match link.client.share_snapshot() {
            Some(ShareSnapshot::Stored) => MakeVerdict::Stored,
            // A genesis is never refused as full: the first snapshot meets the account's or the
            // instance's quota, whatever the room's own `Usage` says (A3).
            Some(ShareSnapshot::Refused(NackReason::Full)) => {
                MakeVerdict::Refused(NotMade::CloudFull)
            }
            Some(ShareSnapshot::Refused(_)) => MakeVerdict::Refused(NotMade::Refused),
            Some(ShareSnapshot::Waiting) | None => match link.ended {
                Some(SyncEnd::Refused | SyncEnd::Removed | SyncEnd::Left | SyncEnd::Deleted) => {
                    MakeVerdict::Refused(NotMade::Refused)
                }
                None => MakeVerdict::Waiting,
            },
        }
    }

    /// Create pressed again after "not made": the same session reconnects now and asks for the
    /// snapshot again (answer A4); there is never a second genesis.
    pub fn workspace_retry_make(&mut self, now: Millis) {
        if let Some(link) = self.sync.as_mut() {
            link.now = now;
            link.client.retry_share(now);
        }
        self.sync_pump();
    }
}
