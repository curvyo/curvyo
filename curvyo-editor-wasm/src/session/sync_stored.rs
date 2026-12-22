//! `Session`'s use of the room's acknowledgements (`specs/yccg-cloud/adrs.md` note 2026-12-17
//! "c1: stored means acknowledged", decision 1): an acknowledged run advances the open
//! document's acknowledged version, or becomes the stored mark the holder writes into the file
//! of a document that is not open.

use curvyo_document_core::{pack, unpack};
use curvyo_sync_core::SessionError;

use super::Session;
use super::sync_pushes::{Advance, PLAIN};

impl Session {
    /// What an acknowledged run of one document's pushes gives.
    pub(super) fn stored_advance(&mut self, advance: Advance) {
        let Some(link) = self.sync.as_mut() else {
            return;
        };
        let open = link
            .workspace
            .as_ref()
            .map_or(advance.document == PLAIN, |c| {
                c.stream == Some(advance.document)
            });
        if let Some(channel) = link.workspace.as_mut() {
            channel.room_holds(advance.document, &advance.assets);
        }
        let Some(version) = advance.version else {
            return;
        };
        if open {
            link.synced = self.document.version_join(&link.synced, &version);
            if let Some(channel) = link.workspace.as_mut() {
                channel.marks.open_acknowledged(advance.first_seq, version);
                channel.marker_changed = true;
            }
        } else if let Some(channel) = link.workspace.as_mut() {
            channel
                .marks
                .acknowledged(advance.document, version, advance.first_seq);
            channel.marker_changed = true;
        }
        link.revision = link.revision.wrapping_add(1);
    }

    /// The documents whose file lacks the room's acknowledgement: the holder reads each, has it
    /// marked ([`Session::workspace_mark_stored`]) and writes it.
    #[must_use]
    pub fn workspace_stored_documents(&self) -> Vec<[u8; 16]> {
        self.workspace_channel()
            .map(|c| c.marks.unwritten())
            .unwrap_or_default()
    }

    /// The file `file` of `document` with its `synced_version` joined with the room's
    /// acknowledgement; `None` when it already says so (or holds no record of this workspace),
    /// and when the file lacks changes the acknowledgement covers: then the mark stays unwritten.
    ///
    /// # Errors
    /// `Ended` for a file that does not open or pack.
    pub fn workspace_mark_stored(
        &mut self,
        document: [u8; 16],
        file: &[u8],
    ) -> Result<Option<Vec<u8>>, SessionError> {
        let peer = self.peer;
        let Some(channel) = self.workspace_channel_mut() else {
            return Ok(None);
        };
        let workspace = channel.workspace;
        let Some(version) = channel.marks.hand_out(document) else {
            return Ok(None);
        };
        let opened = unpack(peer, file).map_err(|_| SessionError::Ended)?;
        let Some(mut record) = opened
            .workspace_share()
            .filter(|r| r.workspace == workspace && r.document == document)
        else {
            return Ok(None);
        };
        // A file that lacks some of the acknowledged changes (a document left unsaved whose sent
        // edits the writer has not written yet) cannot say the room holds them: the mark stays,
        // and with it the marker's cursor, until the file holds them (c1 UX pass 6, N22). When no
        // record of it waits to be written (an own edit left unsaved before it went out whole),
        // the room is read again from the mark, so the edit comes back as a record for the file
        // (c1 fix round 8, R1).
        if !opened.holds_version(&version) {
            channel.marks.not_written(document);
            let waiting = channel.documents_waiting().contains(&document);
            if let Some(seq) = channel
                .marks
                .lowest_unwritten(document)
                .filter(|_| !waiting)
            {
                self.refetch(seq);
            }
            return Ok(None);
        }
        let joined = opened.version_join(&record.synced_version, &version);
        if joined == record.synced_version {
            return Ok(None);
        }
        record.synced_version = joined;
        opened.set_workspace_share(Some(record));
        pack(&opened, super::APP_VERSION)
            .map(Some)
            .map_err(|_| SessionError::Ended)
    }

    /// The file of `document` was written with the mark of [`Session::workspace_mark_stored`].
    pub fn workspace_stored_written(&mut self, document: [u8; 16]) {
        if let Some(channel) = self.workspace_channel_mut() {
            channel.marks.written(document);
            channel.marker_changed = true;
        }
    }
}
