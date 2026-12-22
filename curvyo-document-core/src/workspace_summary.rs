//! The summaries of a cloud workspace's documents and of the workspace as a whole
//! (`specs/yccg-cloud` criterion 45, ADR 17n3 notes 2026-12-17): their value types and the rule
//! that derives a workspace's summary from its list replica.
//!
//! A document's summary is written by the device that saves it, as three registers of its list
//! node (`crate::workspace_list`); a workspace's summary is derived from the list replica only,
//! never from files or a store, and goes into the devices list's `summaries` map
//! (`crate::devices_list_summaries`).

use crate::came_from::UnixMillis;
use crate::workspace_list::WorkspaceList;
use crate::workspace_plan::EntryKind;

/// A number of bytes: a packed container's size, or the sum of several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct ByteCount(pub u64);

/// What the saving device wrote about one document of a workspace list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentSummary {
    /// When it was saved, by the saving device's clock.
    pub modified: UnixMillis,
    /// The size of its packed container.
    pub bytes: ByteCount,
    /// How many pages it has.
    pub pages: u32,
}

/// A workspace's row values as the devices list holds them; each one is optional (ux-notes 18.10
/// answer A1): a row never shows a value it does not have (criterion 45c).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorkspaceSummary {
    /// The newest `modified` of its visible documents; absent when none has one.
    pub modified: Option<UnixMillis>,
    /// The sum of its visible documents' `bytes`; absent unless every one of them has it.
    pub bytes: Option<ByteCount>,
    /// How many visible documents it has.
    pub documents: Option<u32>,
}

impl WorkspaceSummary {
    /// The summary of `list` by the A1 rule: `documents` always, `bytes` only when every visible
    /// document has its registers (a partial sum would show a value the row does not have),
    /// `modified` the newest register.
    #[must_use]
    pub fn of(list: &WorkspaceList) -> Self {
        let documents: Vec<Option<DocumentSummary>> = list
            .entries()
            .into_iter()
            .filter(|entry| entry.kind == EntryKind::Document)
            .map(|entry| entry.summary)
            .collect();
        let bytes = documents
            .iter()
            .try_fold(0_u64, |sum, summary| {
                summary.map(|s| sum.saturating_add(s.bytes.0))
            })
            .map(ByteCount);
        Self {
            modified: documents.iter().flatten().map(|s| s.modified).max(),
            bytes,
            documents: Some(u32::try_from(documents.len()).unwrap_or(u32::MAX)),
        }
    }
}
