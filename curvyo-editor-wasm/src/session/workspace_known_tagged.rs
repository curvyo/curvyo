//! Whether a workspace link's room is known to be tagged, as local sync state the host keeps
//! (architect review 1 of c2, should 7): the host passes in what it stored and stores what the
//! session hands out; nothing stored means unknown.

use super::Session;

impl Session {
    /// The host stored that the workspace's room is tagged: the link pushes under its streams'
    /// tags from its first push ([`curvyo_sync_core::ClientSession::assume_tagged`]; a wrong value
    /// is harmless). `false` without a workspace link.
    pub fn workspace_assume_tagged(&mut self) -> bool {
        let Some(link) = self.sync.as_mut().filter(|link| link.workspace.is_some()) else {
            return false;
        };
        link.client.assume_tagged();
        true
    }

    /// Whether the workspace link knows its room is tagged, for the host to store.
    #[must_use]
    pub fn workspace_room_tagged(&self) -> bool {
        self.sync
            .as_ref()
            .is_some_and(|link| link.workspace.is_some() && link.client.is_tagged())
    }
}
