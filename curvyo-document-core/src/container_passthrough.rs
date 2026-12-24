//! What an opened file carries that this build does not interpret and a save writes back unchanged
//! (ADR dqvc decision 9): unknown manifest fields, unknown feature entries, unknown zip members.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use loro::{Frontiers, LoroDoc};
use zip::ZipArchive;

use crate::error::OpenError;
use crate::features::{FeatureEntry, ReadOnlyNotice};

/// The most unknown-member bytes a file may carry; past it the file is refused as damaged rather
/// than silently shortened.
const MAX_PASSTHROUGH_BYTES: u64 = 256 * 1024 * 1024;

/// How many builds `written_by` remembers, newest first.
const WRITTEN_BY_KEPT: usize = 4;

/// Members this build reads, writes or regenerates itself; every other name is passed through.
const OWN_MEMBERS: &[&str] = &[
    "manifest.json",
    "document.loro",
    // Derived, rebuilt by every save: the plain export and the page list.
    "document.json",
    crate::LIBRARY_MEMBER,
    // The share record and its legacy forms.
    "share.json",
    "keyring.log",
    crate::container_ended::ENDED_MEMBER,
];

fn is_own(name: &str) -> bool {
    // `assets/` is the asset store's: it reads the names it knows and leaves the others out, as before.
    OWN_MEMBERS.contains(&name) || name.ends_with('/') || name.starts_with("assets/")
}

/// The pass-through state of one opened [`crate::Document`].
#[derive(Debug, Default, Clone)]
pub(crate) struct Passthrough {
    /// Manifest fields this build has no field for.
    pub(crate) extra: serde_json::Map<String, serde_json::Value>,
    /// The `features` of the opened file.
    pub(crate) features: BTreeMap<String, FeatureEntry>,
    /// Members of the opened file this build does not know, name and bytes.
    pub(crate) members: Vec<(String, Vec<u8>)>,
    /// The builds that saved the file, newest first, before this session.
    pub(crate) written_by: Vec<String>,
    /// Set when the file uses a `readonly` feature this build does not know.
    pub(crate) notice: Option<ReadOnlyNotice>,
    /// The file lists a feature this build does not know (and does not refuse): nodes of an
    /// unknown kind are then opaque nodes, not damage (ADR dqvc decision 11c).
    pub(crate) opaque_ok: bool,
    /// The `document.loro` bytes of the opened file with the frontiers they stood at, taken before
    /// any open-time write. A save of a document that has not changed since writes them back, so
    /// an unchanged file keeps its bytes whatever Loro's encoder writes today
    /// (`specs/tqjr-loro-1-21/adrs.md` L4).
    pub(crate) opened_loro: Option<(Frontiers, Vec<u8>)>,
}

impl Passthrough {
    /// Reads the unknown members of `archive`, with what the manifest already gave.
    ///
    /// # Errors
    /// [`OpenError::Damaged`] when a member cannot be read or the unknown ones are too large.
    pub(crate) fn read_members(
        &mut self,
        archive: &mut ZipArchive<Cursor<&[u8]>>,
    ) -> Result<(), OpenError> {
        let mut total = 0_u64;
        for index in 0..archive.len() {
            let file = archive.by_index(index).map_err(|_| OpenError::Damaged)?;
            let name = file.name().map_err(|_| OpenError::Damaged)?.into_owned();
            if is_own(&name) {
                continue;
            }
            total += file.size();
            if total > MAX_PASSTHROUGH_BYTES {
                return Err(OpenError::Damaged);
            }
            let mut bytes = Vec::new();
            file.take(MAX_PASSTHROUGH_BYTES)
                .read_to_end(&mut bytes)
                .map_err(|_| OpenError::Damaged)?;
            self.members.push((name, bytes));
        }
        Ok(())
    }

    /// The opened `document.loro` bytes when `doc` has not changed since the open: no pending
    /// change and the same frontiers.
    pub(crate) fn unchanged_loro(&self, doc: &LoroDoc) -> Option<&[u8]> {
        let (frontiers, bytes) = self.opened_loro.as_ref()?;
        (doc.get_pending_txn_len() == 0 && doc.oplog_frontiers() == *frontiers)
            .then_some(bytes.as_slice())
    }

    /// `written_by` for the next save: this build first, then the earlier ones without it.
    pub(crate) fn written_by_with(&self, app_version: &str) -> Vec<String> {
        let mut out = vec![app_version.to_owned()];
        out.extend(
            self.written_by
                .iter()
                .filter(|b| *b != app_version)
                .cloned(),
        );
        out.truncate(WRITTEN_BY_KEPT);
        out
    }
}
