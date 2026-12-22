//! The holder's sweep of a workspace link (`specs/yccg-cloud/adrs.md` note 2026-12-17, decision
//! 4, S6): after the link's first catch-up every document that is not open is handed to the page
//! once, which sends what its file has not had acknowledged; a refused or cut-off change goes
//! out without the document being opened.

use std::collections::BTreeSet;

use super::Session;
use super::workspace_channel::DocumentPlace;

/// Which documents the sweep of this link handed out and which it finished.
#[derive(Debug, Clone, Default)]
pub(super) struct Sweep {
    handed: BTreeSet<[u8; 16]>,
    swept: BTreeSet<[u8; 16]>,
}

impl Sweep {
    /// Whether `document` was swept on this link.
    pub(super) fn is_swept(&self, document: [u8; 16]) -> bool {
        self.swept.contains(&document)
    }

    /// The link leaves its session (c1 fix round 4, R1): a pass of the old holder ends there, so
    /// what it was handed is due again, and the document left (`left`) is swept again, since its
    /// edits made while the link was offline were never exported.
    pub(super) fn link_moved(&mut self, left: Option<[u8; 16]>) {
        self.handed.clear();
        if let Some(id) = left {
            self.swept.remove(&id);
        }
    }
}

impl Session {
    /// The documents to sweep now, with their file paths: once the link is caught up, every
    /// document of the list with a file, not deleted, not the open one, not swept on this link,
    /// with no record waiting for the writer; each listed once.
    #[must_use]
    pub fn workspace_sweep_due(&mut self) -> Vec<([u8; 16], Vec<String>)> {
        let Some(link) = self.sync.as_mut().filter(|l| l.ended.is_none() && l.online) else {
            return Vec::new();
        };
        let Some(channel) = link.workspace.as_mut().filter(|c| !c.joining) else {
            return Vec::new();
        };
        let waiting = channel.documents_waiting();
        let due: Vec<([u8; 16], Vec<String>)> = channel
            .closed_documents()
            .into_iter()
            .filter_map(|(id, place)| match place {
                DocumentPlace::File(path) => Some((id, path)),
                DocumentPlace::Deleted => None,
            })
            .filter(|(id, _)| {
                !channel.sweep.handed.contains(id)
                    && !channel.sweep.swept.contains(id)
                    && !waiting.contains(id)
            })
            .collect();
        channel.sweep.handed.extend(due.iter().map(|(id, _)| *id));
        due
    }

    /// The page sent what `document`'s file had not had acknowledged (or the writer wrote it and
    /// the page sent its unsent changes).
    pub fn workspace_swept(&mut self, document: [u8; 16]) {
        if let Some(channel) = self.workspace_channel_mut() {
            channel.sweep.handed.remove(&document);
            channel.sweep.swept.insert(document);
        }
        self.bump_share_revision();
    }
}
