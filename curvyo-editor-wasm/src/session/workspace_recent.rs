//! What the open workspace session tells the cloud's Recent (`specs/yccg-cloud` c3, ux-notes
//! 21.1 and 21.4): the opening of the document it bound, with the name and folders its list
//! holds, and the held list's paths that name the rows.

use curvyo_sync_core::Millis;

use super::Session;

/// A workspace and every document its held list shows, with the document's list path.
pub type HeldPaths = ([u8; 16], Vec<([u8; 16], Vec<String>)>);

/// One opening of a cloud document as its list names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentOpening {
    /// The workspace's id.
    pub workspace: [u8; 16],
    /// The document's id.
    pub document: [u8; 16],
    /// The shown names from the top folder down to the document's own, without extension.
    pub path: Vec<String>,
    /// When the session bound it.
    pub at: Millis,
}

impl Session {
    /// The oldest opening of a document this session bound to its workspace link (answer A3),
    /// once each; `None` when none is due. One the list does not name yet (a join that has not
    /// delivered it) stays due, and the next one is handed out meanwhile.
    pub fn take_recent_opening(&mut self) -> Option<RecentOpening> {
        let channel = self.workspace_channel_mut().filter(|c| !c.joining)?;
        let entries = channel.list.entries();
        let (index, path) = channel
            .recent_due
            .iter()
            .enumerate()
            .find_map(|(i, (d, _))| {
                entries
                    .iter()
                    .find(|entry| entry.document == Some(*d))
                    .map(|entry| (i, entry.path.clone()))
            })?;
        let (document, at) = channel.recent_due.remove(index);
        Some(RecentOpening {
            workspace: channel.workspace,
            document,
            path,
            at,
        })
    }

    /// The workspace and every document its held list shows with its path (a held list's name
    /// wins over the entry's, and a document it lacks is not shown, ux-notes 21.1); `None`
    /// without a workspace link or while it is joined.
    #[must_use]
    pub fn workspace_recent_paths(&self) -> Option<HeldPaths> {
        let channel = self.workspace_channel().filter(|c| !c.joining)?;
        let documents = channel
            .list
            .entries()
            .into_iter()
            .filter_map(|entry| Some((entry.document?, entry.path)))
            .collect();
        Some((channel.workspace, documents))
    }
}
