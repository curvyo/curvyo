//! The map `summaries` of the devices list (ADR 0040 note 2026-12-17, ADR 17n3 notes 2026-12-17):
//! one register per workspace, key its id (32 hex characters), value `{modified, bytes,
//! documents}` (`i64` each, each optional).
//!
//! It is a map of its own and not fields of `workspaces.<id>`, whose whole value is one register:
//! a summary written after a save never carries an old `on` back over a switch-off. A reader that
//! predates it ignores the map, so `format_version` stays 1. A workspace row reads only this map.

use std::collections::HashMap;

use loro::LoroValue;

use crate::came_from::UnixMillis;
use crate::devices_list::{DevicesList, DevicesListError, entries};
use crate::devices_list_fields::{hex, unhex};
use crate::workspace_list::WorkspaceList;
use crate::workspace_summary::{ByteCount, WorkspaceSummary};

const SUMMARIES: &str = "summaries";
const KEY_MODIFIED: &str = "modified";
const KEY_BYTES: &str = "bytes";
const KEY_DOCUMENTS: &str = "documents";

impl DevicesList {
    /// Writes the summary of the workspace `id` when it differs from the one held; returns
    /// whether it wrote (the caller's export rule, `crate::SummaryExport`, then decides when it
    /// goes out).
    ///
    /// # Errors
    /// [`DevicesListError::Encode`], also for a size that does not fit a Loro integer.
    pub fn set_summary(
        &self,
        id: [u8; 16],
        summary: &WorkspaceSummary,
    ) -> Result<bool, DevicesListError> {
        if self.summary(&id).as_ref() == Some(summary) {
            return Ok(false);
        }
        let mut value = HashMap::new();
        if let Some(modified) = summary.modified {
            value.insert(KEY_MODIFIED.to_owned(), LoroValue::from(modified.get()));
        }
        if let Some(bytes) = summary.bytes {
            let bytes = i64::try_from(bytes.0).map_err(|_| DevicesListError::Encode)?;
            value.insert(KEY_BYTES.to_owned(), LoroValue::from(bytes));
        }
        if let Some(documents) = summary.documents {
            value.insert(
                KEY_DOCUMENTS.to_owned(),
                LoroValue::from(i64::from(documents)),
            );
        }
        self.write(SUMMARIES, &hex(&id), value)?;
        Ok(true)
    }

    /// The first summary of the workspace `id` (ux-notes 18.10 answer A1): written from `list`
    /// only when the devices list has none, by a device whose session of that workspace room is
    /// caught up; returns whether it wrote. Two devices doing it at once write the same values.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn write_missing_summary(
        &self,
        id: [u8; 16],
        list: &WorkspaceList,
    ) -> Result<bool, DevicesListError> {
        if self.summary(&id).is_some() {
            return Ok(false);
        }
        self.set_summary(id, &WorkspaceSummary::of(list))
    }

    /// The summary of the workspace `id`, if the list holds one.
    #[must_use]
    pub fn summary(&self, id: &[u8; 16]) -> Option<WorkspaceSummary> {
        self.summaries()
            .into_iter()
            .find(|(of, _)| of == id)
            .map(|(_, summary)| summary)
    }

    /// Every workspace summary, sorted by workspace id; an entry whose key is no workspace id or
    /// whose value is no map is skipped, a field of another shape reads as absent.
    #[must_use]
    pub fn summaries(&self) -> Vec<([u8; 16], WorkspaceSummary)> {
        let mut out: Vec<([u8; 16], WorkspaceSummary)> = entries(&self.doc.get_map(SUMMARIES))
            .into_iter()
            .filter_map(|(key, fields)| Some((unhex(&key)?, summary_of(&fields))))
            .collect();
        out.sort_by_key(|(id, _)| *id);
        out
    }
}

fn summary_of(fields: &HashMap<String, LoroValue>) -> WorkspaceSummary {
    let int = |key: &str| match fields.get(key) {
        Some(LoroValue::I64(value)) => Some(*value),
        _ => None,
    };
    WorkspaceSummary {
        modified: int(KEY_MODIFIED).map(UnixMillis::new),
        bytes: int(KEY_BYTES)
            .and_then(|b| u64::try_from(b).ok())
            .map(ByteCount),
        documents: int(KEY_DOCUMENTS).and_then(|d| u32::try_from(d).ok()),
    }
}
