//! `Session`'s pushes of a workspace document that is not the open one (`specs/0095-workspace`
//! criterion 35, `specs/0096-own-devices-sync` criterion 14, `specs/yccg-cloud` c1): a new
//! document's first records and a file's changes the room has not acknowledged. A file says
//! "nothing acknowledged" until the room's `Ack` (`specs/yccg-cloud/adrs.md` note 2026-12-17).

use std::collections::BTreeSet;

use curvyo_document_core::{
    AssetHash, Document, DocumentVersion, WorkspaceShareRecord, pack, unpack,
};
use curvyo_sync_core::{RecordKind, SessionError, encode_inner_record};

use super::Session;
use crate::background_writer::image_assets;

impl Session {
    /// The file of `bytes` as workspace document `document` (`share.json` v2, nothing
    /// acknowledged yet), packed, without sending anything: Save to cloud stores it before the
    /// list edit and the adoption go out (architect review R6).
    ///
    /// # Errors
    /// `Ended` without a shared workspace or for bytes that do not open;
    /// `UnsupportedDocument` for an extended path history.
    pub fn workspace_mark_document(
        &self,
        document: [u8; 16],
        bytes: &[u8],
    ) -> Result<Vec<u8>, SessionError> {
        let adopted = self.marked_document(document, bytes)?;
        pack(&adopted, super::APP_VERSION).map_err(|_| SessionError::Ended)
    }

    fn marked_document(&self, document: [u8; 16], bytes: &[u8]) -> Result<Document, SessionError> {
        let workspace = self
            .workspace_channel()
            .ok_or(SessionError::Ended)?
            .workspace;
        let adopted = unpack(self.peer, bytes).map_err(|_| SessionError::Ended)?;
        if adopted.has_extended_path_history() {
            return Err(SessionError::UnsupportedDocument);
        }
        adopted.set_workspace_share(Some(WorkspaceShareRecord {
            workspace,
            document,
            synced_version: DocumentVersion::never(),
        }));
        Ok(adopted)
    }

    /// A document joins the shared workspace as `document` (New, Duplicate, Add to workspace,
    /// Save to cloud): the file's bytes with `share.json` v2 saying nothing is acknowledged, and
    /// its whole state pushed as the first records of its stream, so every member can build its
    /// file (criterion 35). The room's `Ack` marks the file later (a stored mark). Record it in
    /// the list first ([`Session::workspace_list_edit`]): the list goes out before the document.
    ///
    /// # Errors
    /// `Ended` without a shared workspace or for bytes that do not open.
    pub fn workspace_adopt_document(
        &mut self,
        document: [u8; 16],
        bytes: &[u8],
    ) -> Result<Vec<u8>, SessionError> {
        let adopted = self.marked_document(document, bytes)?;
        let updates = adopted
            .export_updates(&DocumentVersion::never())
            .map_err(|_| SessionError::Ended)?;
        let pictures = pictures_of(&adopted, &BTreeSet::new());
        let out = pack(&adopted, super::APP_VERSION).map_err(|_| SessionError::Ended)?;
        self.export_workspace_list();
        self.push_document(document, pictures, &updates, adopted.version())?;
        Ok(out)
    }

    /// Sends what the room has not acknowledged of the workspace document `document`, whose file
    /// is `file` (criterion 14: offline edits, also of documents never opened here; a refused or
    /// cut-off push after a reload): the changes after the file's acknowledged version and the
    /// pushes in flight, and the pictures that version does not show, that no asset record of the
    /// room brought and that are not in flight. The file is not rewritten; the room's `Ack`
    /// marks it.
    ///
    /// # Errors
    /// `Ended` without a shared workspace or for a file that does not open or names another
    /// document; `UnsupportedDocument`; `TooLarge` and the other push errors.
    pub fn workspace_send_unsent(
        &mut self,
        document: [u8; 16],
        file: &[u8],
    ) -> Result<(), SessionError> {
        let channel = self.workspace_channel().ok_or(SessionError::Ended)?;
        let workspace = channel.workspace;
        let held_assets = channel.room_assets.get(&document).cloned();
        let mark = channel.marks.version(document).cloned();
        let opened = unpack(self.peer, file).map_err(|_| SessionError::Ended)?;
        if opened.has_extended_path_history() {
            return Err(SessionError::UnsupportedDocument);
        }
        let record = opened
            .workspace_share()
            .filter(|r| r.workspace == workspace && r.document == document)
            .ok_or(SessionError::Ended)?;
        if let Some(seq) = self.covered_lacking(document, &opened) {
            // The records come back for the file's writer; what the file has of its own goes out
            // all the same.
            self.refetch(seq);
        }
        let link = self.sync.as_ref().ok_or(SessionError::Ended)?;
        let mut from = record.synced_version;
        // Acknowledged but not yet in the file (a document left unsaved, N22): not sent again.
        if let Some(mark) = mark {
            from = opened.version_join(&from, &mark);
        }
        if let Some(flying) = link.pushed.newest(document) {
            from = opened.version_join(&from, flying);
        }
        let current = opened.version();
        if opened.version_join(&current, &from) == from {
            return Ok(());
        }
        let updates = opened
            .export_updates(&from)
            .map_err(|_| SessionError::Ended)?;
        let mut skip: BTreeSet<AssetHash> = held_assets.unwrap_or_default();
        skip.extend(link.pushed.assets(document));
        if let Ok(then) = opened.at_version(&from, self.peer.wrapping_add(1)) {
            skip.extend(image_assets(&then));
        }
        let pictures = pictures_of(&opened, &skip);
        self.push_document(document, pictures, &updates, current)
    }

    /// Pushes a document's pictures, then its update bringing the room to `version`.
    fn push_document(
        &mut self,
        document: [u8; 16],
        pictures: Vec<(AssetHash, Vec<u8>)>,
        updates: &[u8],
        version: DocumentVersion,
    ) -> Result<(), SessionError> {
        let peer = self.peer;
        let link = self.sync.as_mut().ok_or(SessionError::Ended)?;
        for (hash, picture) in pictures {
            let id = link.client.push_stream(
                RecordKind::Asset,
                document,
                encode_inner_record(document, peer, &picture),
            )?;
            link.pushed.asset(id, document, hash);
        }
        let id = link.client.push_stream(
            RecordKind::Update,
            document,
            encode_inner_record(document, peer, updates),
        )?;
        link.pushed.update(id, document, version);
        self.sync_pump();
        Ok(())
    }
}

/// The pictures `document` shows that are not in `skip`, each once, with their bytes.
fn pictures_of(document: &Document, skip: &BTreeSet<AssetHash>) -> Vec<(AssetHash, Vec<u8>)> {
    let shown: BTreeSet<AssetHash> = image_assets(document).into_iter().collect();
    shown
        .into_iter()
        .filter(|hash| !skip.contains(hash))
        .filter_map(|hash| {
            let bytes = document.asset(&hash)?.to_vec();
            Some((hash, bytes))
        })
        .collect()
}
