//! The one sync state of a workspace link (`specs/yccg-cloud/adrs.md` note 2026-12-17, decision 5,
//! S7): which documents have changes the room has not acknowledged, and whether everything is
//! settled. The header, the row, the alert and My devices read it.

use std::collections::BTreeSet;

use curvyo_sync_core::NackReason;
use curvyo_ui_core::cloud_access_text::Access;

use super::Session;
use super::device_facts::OwnState;
use super::workspace_channel::DocumentPlace;

/// [`Session::workspace_unsent_facts`]: the open document is a cloud document.
pub const FACT_CLOUD: u8 = 1;
/// [`Session::workspace_unsent_facts`]: the room acknowledged every edit of it.
pub const FACT_ACKNOWLEDGED: u8 = 2;
/// [`Session::workspace_unsent_facts`]: the link is connected and caught up.
pub const FACT_ONLINE: u8 = 4;
/// [`Session::workspace_unsent_facts`]: the workspace is settled.
pub const FACT_SETTLED: u8 = 8;

impl Session {
    /// The documents with changes the room has not acknowledged: the open one when its version
    /// differs from the acknowledged one, every document with a push in flight; and whether the
    /// list has such changes.
    fn unacknowledged(&self) -> (BTreeSet<[u8; 16]>, bool) {
        let Some(link) = self.sync.as_ref() else {
            return (BTreeSet::new(), false);
        };
        let mut documents = link.pushed.documents();
        let Some(channel) = link.workspace.as_ref() else {
            return (documents, false);
        };
        if let Some(stream) = channel.stream
            && self.document.version() != link.synced
        {
            documents.insert(stream);
        }
        let list = !channel.list_pushed.is_empty() || channel.list.version() != channel.list_synced;
        (documents, list)
    }

    /// How many documents have changes the room has not acknowledged, the list counting as one
    /// when no document waits **(Proposal)**: the "n changes waiting" of the header and the row.
    /// A save's registers go into the list with the document they describe, so an edited and
    /// saved document is one change (c1 fix round 11, UX pass 9 N41).
    #[must_use]
    pub fn workspace_waiting(&self) -> usize {
        let (documents, list) = self.unacknowledged();
        documents.len() + usize::from(list && documents.is_empty())
    }

    /// Whether the sweep of this link is done: every listed document with a file but the open
    /// one was swept.
    fn sweep_done(&self) -> bool {
        self.workspace_channel().is_none_or(|channel| {
            channel.closed_documents().iter().all(|(id, place)| {
                matches!(place, DocumentPlace::Deleted) || channel.sweep.is_swept(*id)
            })
        })
    }

    /// Whether the open document is a workspace document whose every change the room has
    /// acknowledged: its unsaved edits live in the room, so a recovery copy of them is not kept
    /// (c1 fix round 8, UX pass 7 N32).
    #[must_use]
    pub fn workspace_edits_acknowledged(&self) -> bool {
        self.sync.as_ref().is_some_and(|link| {
            link.ended.is_none()
                && link.workspace.as_ref().is_some_and(|c| c.stream.is_some())
                && self.document.version() == link.synced
        })
    }

    /// The facts the page's unsent rule reads (`frontend/src/lib/unsentEdits.ts`, criterion 51 f
    /// to j, c1 fix round 10), as bits: `FACT_CLOUD` the open document is a cloud document (a
    /// document of the link's workspace, the link not ended), `FACT_ACKNOWLEDGED` the room
    /// acknowledged every edit of it, `FACT_ONLINE` the link is connected and caught up,
    /// `FACT_SETTLED` the workspace is settled.
    #[must_use]
    pub fn workspace_unsent_facts(&self) -> u8 {
        let cloud = self.sync.as_ref().is_some_and(|link| {
            link.ended.is_none() && link.workspace.as_ref().is_some_and(|c| c.stream.is_some())
        });
        if !cloud {
            return 0;
        }
        let mut facts = FACT_CLOUD;
        if self.workspace_edits_acknowledged() {
            facts |= FACT_ACKNOWLEDGED;
        }
        if self.sync_online() {
            facts |= FACT_ONLINE;
        }
        if self.workspace_settled() {
            facts |= FACT_SETTLED;
        }
        facts
    }

    /// Whether the workspace is settled: online, swept, nothing waiting, refused or being
    /// received, no record waiting for a file and none the open document lacks. Only then is it
    /// "Synced": every file holds every record of its document the room delivered, and
    /// everything made here is acknowledged (c1 fix round 7).
    #[must_use]
    pub fn workspace_settled(&self) -> bool {
        let Some(link) = self.sync.as_ref().filter(|l| l.ended.is_none()) else {
            return false;
        };
        let Some(channel) = link.workspace.as_ref() else {
            return false;
        };
        link.online
            && link.client.write_blocked().is_none()
            && channel.receiving().is_none()
            && channel.waiting_documents() == 0
            && channel.unapplied.is_empty()
            && channel.writes_pending.is_empty()
            && self.workspace_waiting() == 0
            && self.sweep_done()
    }

    /// Documents done of total while online and not settled ("Syncing 2 of 5 documents"): a
    /// document is not done while it waits, is not swept or has records waiting for its file;
    /// a stuck one ("Not in sync", ux-notes 20.8) leaves the count as done.
    pub(super) fn syncing_progress(&self) -> (usize, usize) {
        let Some(channel) = self.workspace_channel() else {
            return (0, 0);
        };
        let (mut open, _) = self.unacknowledged();
        open.extend(channel.documents_waiting());
        // The open document is not done while it lacks a record the room delivered (c1 fix
        // round 7).
        if !channel.unapplied.is_empty() {
            open.extend(channel.stream);
        }
        open.extend(
            channel
                .closed_documents()
                .into_iter()
                .filter(|(id, place)| {
                    matches!(place, DocumentPlace::File(_)) && !channel.sweep.is_swept(*id)
                })
                .map(|(id, _)| id),
        );
        for id in self.workspace_stuck() {
            open.remove(&id);
        }
        let total = channel.document_count().max(open.len());
        (total - open.len(), total)
    }

    /// Whether the header reads "Not in sync": a document is stuck and nothing else syncs
    /// (the order of ux-notes 20.8: Offline / full / store, Syncing, Not in sync, Synced).
    pub(super) fn not_in_sync(&self) -> bool {
        let (done, total) = self.syncing_progress();
        done == total && !self.workspace_stuck().is_empty()
    }

    /// This device's state in the workspace; `needs_admin` from the device group's plan.
    pub(super) fn own_state(&self, needs_admin: bool) -> OwnState {
        let Some((link, channel)) = self
            .sync
            .as_ref()
            .and_then(|l| Some((l, l.workspace.as_ref()?)))
        else {
            return OwnState::InSync;
        };
        let waiting = self.workspace_waiting();
        if let Some((done, total)) = channel.receiving() {
            return OwnState::Receiving { done, total };
        }
        if needs_admin {
            return OwnState::NotAdmin;
        }
        if link.cloud.access() == Some(Access::NeedsNewer) {
            return OwnState::NeedsNewer;
        }
        if !link.online {
            return OwnState::Offline { waiting };
        }
        match link.client.write_blocked() {
            Some(NackReason::Full) => return OwnState::Full { waiting },
            Some(NackReason::Store) => return OwnState::CannotStore { waiting },
            Some(NackReason::Rate | NackReason::Tagged) | None => {}
        }
        if self.workspace_settled() {
            return OwnState::InSync;
        }
        if self.not_in_sync() {
            return OwnState::NotInSync;
        }
        let (done, total) = self.syncing_progress();
        OwnState::Syncing { done, total }
    }
}
