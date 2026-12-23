//! The summary registers of a document node in a workspace list (ADR 17n3 decision 3 and its
//! notes 2026-12-17, ADR 0037 note 2026-12-17): `modified` (Unix milliseconds), `bytes` and
//! `pages`, each its own key of the node's meta, all `i64`, and since `specs/yccg-cloud` c2
//! `thumb`, the 16-byte binary hash of the document's sealed thumbnail blob (ADR 17n3 note
//! 2026-12-22 decision 3).
//!
//! Each key is its own register, so a concurrent rename (which writes only `name`) or move keeps
//! them. A build that predates them reads only the keys it knows and `format_version` stays 1;
//! it keeps them when it renames or moves the node and leaves them stale when it saves.

use loro::LoroValue;

use crate::came_from::UnixMillis;
use crate::workspace_list::{ListError, ListNodeId, WorkspaceList};
use crate::workspace_plan::EntryKind;
use crate::workspace_summary::{ByteCount, DocumentSummary};

const KEY_MODIFIED: &str = "modified";
const KEY_BYTES: &str = "bytes";
const KEY_PAGES: &str = "pages";
const KEY_THUMB: &str = "thumb";

impl WorkspaceList {
    /// Writes the summary of the saved document `node` in one commit, as the saving device does
    /// with its save (criterion 51).
    ///
    /// # Errors
    /// [`ListError::NotFound`] when `node` is no visible document; [`ListError::Encode`] for a
    /// size that does not fit a Loro integer.
    pub fn set_document_summary(
        &self,
        node: ListNodeId,
        summary: DocumentSummary,
    ) -> Result<(), ListError> {
        self.set_document_saved(node, summary, None)
    }

    /// Writes the summary of the saved document `node` and, when the save made a thumbnail, its
    /// `thumb` (the first 16 bytes of the PNG's SHA-256) in one commit; without one the earlier
    /// `thumb` stays (`specs/yccg-cloud` criterion 46 b).
    ///
    /// # Errors
    /// As [`WorkspaceList::set_document_summary`].
    pub fn set_document_saved(
        &self,
        node: ListNodeId,
        summary: DocumentSummary,
        thumb: Option<[u8; 16]>,
    ) -> Result<(), ListError> {
        if self.visible_kind(node) != Some(EntryKind::Document) {
            return Err(ListError::NotFound);
        }
        let meta = self.visible_meta(node)?;
        let bytes = i64::try_from(summary.bytes.0).map_err(|_| ListError::Encode)?;
        let values = [
            (KEY_MODIFIED, summary.modified.get()),
            (KEY_BYTES, bytes),
            (KEY_PAGES, i64::from(summary.pages)),
        ];
        for (key, value) in values {
            meta.insert(key, value).map_err(|_| ListError::Encode)?;
        }
        if let Some(hash) = thumb {
            meta.insert(KEY_THUMB, hash.to_vec())
                .map_err(|_| ListError::Encode)?;
        }
        self.doc.commit();
        Ok(())
    }
}

/// The summary a node's meta holds; `None` unless all three registers are there with their shape
/// (a negative size or count reads as absent).
pub(crate) fn read_summary<'a>(
    get: impl Fn(&str) -> Option<&'a LoroValue>,
) -> Option<DocumentSummary> {
    let int = |key: &str| match get(key) {
        Some(LoroValue::I64(value)) => Some(*value),
        _ => None,
    };
    Some(DocumentSummary {
        modified: UnixMillis::new(int(KEY_MODIFIED)?),
        bytes: ByteCount(u64::try_from(int(KEY_BYTES)?).ok()?),
        pages: u32::try_from(int(KEY_PAGES)?).ok()?,
    })
}

/// The `thumb` a node's meta holds; `None` unless it is a 16-byte binary.
pub(crate) fn read_thumb<'a>(get: impl Fn(&str) -> Option<&'a LoroValue>) -> Option<[u8; 16]> {
    match get(KEY_THUMB) {
        Some(LoroValue::Binary(bytes)) => <[u8; 16]>::try_from(bytes.as_slice()).ok(),
        _ => None,
    }
}
