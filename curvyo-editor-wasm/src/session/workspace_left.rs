//! `Session`'s leaving of a workspace document (`specs/yccg-cloud` c1 UX passes 5 and 6, N22):
//! the link taken out of the session with the edits the room took kept for the file, and those
//! edits applied again when the document opens.

use curvyo_document_core::Document;

use super::Session;
use super::workspace_sync::WorkspaceLink;

impl Session {
    /// Takes the workspace's link out of this session (the maker switches documents); `None`
    /// when it carries none or the link has ended (left, removed, refused). Records applied to
    /// this document but not in its file go back to the background queue.
    pub fn take_workspace_link(&mut self) -> Option<WorkspaceLink> {
        if !self.has_workspace_link() {
            return None;
        }
        // What was made offline goes with the link, unless the maker discarded it.
        self.sync_export_held(false);
        let sent = self.sent_unsaved();
        let mut link = self.sync.take()?;
        link.discarded = None;
        self.document.set_live_share(false);
        let synced = link.synced.clone();
        let cursor = link.client.cursor();
        if let Some(channel) = link.workspace.as_mut() {
            if let (Some(stream), Some(bytes)) = (channel.stream, sent) {
                // The hold sits at the own records' sequence when it lies before the cursor
                // (c1 fix round 8, R1c).
                let at = channel
                    .marks
                    .open_lowest()
                    .map_or(cursor, |seq| seq.min(cursor));
                channel.keep_sent(stream, at, bytes);
            }
            // What the room acknowledged of this document and its saved file may lack becomes
            // its mark; its pushes in flight stay and mark it when answered.
            if let Some(stream) = channel.stream {
                channel.marks.open_left(stream, synced);
            }
            channel.sweep.link_moved(channel.stream);
            channel.switch_stream(None);
        }
        link.remote.clear();
        link.packed_through = None;
        Some(WorkspaceLink(link))
    }

    /// The edits since the last save, all of them pushed to the room (sent, or queued in the
    /// link's outbox, which goes with the link); `None` when there are none or some were never
    /// pushed. They are the room's, so a document left unsaved (Discard) must not keep an older
    /// file than the room holds (c1 UX pass 5, N22).
    /// After Discard only the edits pushed before it count (criterion 51 h, c1 fix round 10).
    fn sent_unsaved(&self) -> Option<Vec<u8>> {
        let link = self.sync.as_ref()?;
        let version = self.document.version();
        if version == self.saved || self.document.is_view_only() {
            return None;
        }
        link.workspace.as_ref()?.stream?;
        if version == link.exported {
            return self.document.export_updates(&self.saved).ok();
        }
        if link.discarded.as_ref() != Some(&version) {
            return None;
        }
        let pushed = self
            .document
            .at_version(&link.exported, self.peer.wrapping_add(1))
            .ok()?;
        let bytes = pushed.export_updates(&self.saved).ok()?;
        let saved = self.document.version_join(&self.saved, &link.exported);
        (saved != self.saved).then_some(bytes)
    }

    /// The maker answered Discard for the open cloud document (criterion 51 h): the edits not
    /// exported yet (made while the link was offline) are never sent; edits already pushed stay
    /// the room's and reach the file when the document is left.
    pub fn workspace_discard_unsent(&mut self) {
        let version = self.document.version();
        if let Some(link) = self.sync.as_mut().filter(|l| l.workspace.is_some()) {
            link.discarded = Some(version);
        }
    }

    /// Whether a Discard of the open cloud document still keeps edits back: its action did not
    /// leave the document (a cancelled file chooser), so the page opens the document again from its
    /// file and the room's content (c1 fix round 11, UX pass 9 N42, **(Proposal)**).
    #[must_use]
    pub fn workspace_discard_pending(&self) -> bool {
        self.sync
            .as_ref()
            .is_some_and(|link| link.ended.is_none() && link.discarded.is_some())
    }

    /// Records or a file took the open document from `before` to its version now: a Discard
    /// answered at `before` still holds, since no edit of the maker's came after it (c1 fix round
    /// 11, architect review 4 R8). Only a local commit ends it.
    pub(super) fn discard_follows(&mut self, before: &curvyo_document_core::DocumentVersion) {
        let version = self.document.version();
        if let Some(link) = self.sync.as_mut()
            && link.discarded.as_ref() == Some(before)
        {
            link.discarded = Some(version);
        }
    }

    /// This device's own edits of the document, sent while it was left unsaved: back in the
    /// document and no unsaved change, but never counted as acknowledged by the room (their
    /// `Ack` or the room's own records say so; c1 UX pass 6, N22).
    pub(super) fn apply_own_sent(&mut self, sent: &[(u64, Vec<u8>)]) {
        if sent.is_empty() {
            return;
        }
        let before = self.document.version();
        let clean = before == self.saved;
        let mut changed = false;
        let mut refetch = None;
        for (seq, bytes) in sent {
            // A change that builds on a record not applied yet waits for it among the records
            // the document does not hold; a save never counts it (c1 fix round 7).
            let applied = self.document.import_shared_updates(bytes).is_ok();
            self.workspace_applied((*seq, true), applied);
            if !applied {
                refetch = refetch.or(Some(*seq));
            }
            changed |= applied;
        }
        if let Some(seq) = refetch {
            self.refetch(seq);
        }
        if !changed {
            return;
        }
        self.discard_follows(&before);
        if clean {
            self.saved = self.document.version();
        }
        if let Some(link) = self.sync.as_mut() {
            link.changed = true;
        }
    }

    /// Whether `file`, the workspace document `document` as its file has it, lacks something the
    /// marker's cursor covers: a record written into the file on this link, or the file's own
    /// acknowledged version. Such a file was written over by something that did not join it (c1
    /// fix round 12, N47); the sequence to read the room again for.
    pub(super) fn covered_lacking(&self, document: [u8; 16], file: &Document) -> Option<u64> {
        let channel = self.workspace_channel()?;
        let record = file
            .workspace_share()
            .filter(|r| r.workspace == channel.workspace && r.document == document)?;
        let written = channel.written.get(&document);
        if let Some((_, through)) = written.filter(|(end, _)| !file.holds_updates(end)) {
            return Some(*through);
        }
        (!file.holds_version(&record.synced_version))
            .then(|| written.map_or(1, |(_, through)| *through))
    }

    /// The opened document did not hold its mark's acknowledged version when it was bound: once
    /// its own sent edits are in and it holds it, the version counts as acknowledged. One it still
    /// lacks (an own edit whose file was never written, c1 fix round 8, R1) keeps its hold in the
    /// open marks, which no save releases while the document lacks it, and the room is read
    /// again from before it, so the edit comes back as a record of the room.
    pub(super) fn opened_mark_lacking(
        &mut self,
        mark: &curvyo_document_core::DocumentVersion,
        unwritten: Option<u64>,
    ) {
        if self.document.holds_version(mark) {
            let joined = self.sync.as_ref().map(|link| {
                (
                    self.document.version_join(&link.synced, mark),
                    self.document.version_join(&link.exported, mark),
                )
            });
            if let (Some(link), Some((synced, exported))) = (self.sync.as_mut(), joined) {
                link.synced = synced;
                link.exported = exported;
            }
            return;
        }
        self.refetch(unwritten.unwrap_or(1));
    }
}
