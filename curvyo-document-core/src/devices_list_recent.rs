//! The cloud's Recent in the devices list (`specs/yccg-cloud` c3, ADR 17n3 decision 5 and its
//! notes of 2026-12-22): the map `recent` from a document id (32 hex characters) to one register
//! `{w, at, n, f}` (workspace id as 32 hex, Unix ms of the opening, the document's name and its
//! folder names as the opener's workspace list held them), and the root registers
//! `recent_cleared` (Unix ms of the last Clear list) and `recent_on` (absent means on).
//!
//! A map of the devices list and not a group stream of its own: an older device's group snapshot
//! would prune a stream it does not know. A reader that predates it ignores the map and the two
//! registers, so `format_version` stays 1. Under Frage enr4 A a removed entry's earlier values
//! stay in the list's Loro history.

use crate::plain_map::plain_map;
use std::collections::HashMap;

use loro::{LoroValue, ValueOrContainer};

use crate::came_from::UnixMillis;
use crate::devices_list::{DevicesList, DevicesListError, ROOT, entries};
use crate::devices_list_fields::{hex, string_field, unhex};

/// How many entries the writer keeps (ADR 17n3 decision 5); the rest are deleted.
pub const RECENT_KEPT: usize = 50;
/// Repeated openings of the newest entry are written at most once per this many ms (criterion
/// 49 b, ux-notes 21.7 A2, **Proposal**).
pub const RECENT_REPEAT_MS: i64 = 60_000;

const RECENT: &str = "recent";
const KEY_CLEARED: &str = "recent_cleared";
const KEY_ON: &str = "recent_on";
const KEY_WORKSPACE: &str = "w";
const KEY_AT: &str = "at";
const KEY_NAME: &str = "n";
const KEY_FOLDERS: &str = "f";

/// One opening of a cloud document, as Recent keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentEntry {
    /// The document's id.
    pub document: [u8; 16],
    /// The workspace it belongs to.
    pub workspace: [u8; 16],
    /// When it was opened, by the opening device's clock.
    pub at: UnixMillis,
    /// The document's shown name, without extension, as the opener's list held it.
    pub name: String,
    /// Its folders from the top down, as the opener's list held them.
    pub folders: Vec<String>,
}

impl DevicesList {
    /// Whether the group keeps a recent list ("Keep a recent list"); absent means on.
    #[must_use]
    pub fn recent_on(&self) -> bool {
        !matches!(
            self.doc.get_map(ROOT).get(KEY_ON),
            Some(ValueOrContainer::Value(LoroValue::Bool(false)))
        )
    }

    /// When Clear list (or Off) last ran; entries opened at or before it are not shown.
    #[must_use]
    pub fn recent_cleared(&self) -> Option<UnixMillis> {
        match self.doc.get_map(ROOT).get(KEY_CLEARED) {
            Some(ValueOrContainer::Value(LoroValue::I64(at))) => Some(UnixMillis::new(at)),
            _ => None,
        }
    }

    /// The shown entries, newest first: none while off, none opened at or before the last
    /// clear; an entry of another shape is skipped.
    #[must_use]
    pub fn recent(&self) -> Vec<RecentEntry> {
        if !self.recent_on() {
            return Vec::new();
        }
        let cleared = self.recent_cleared();
        let mut out: Vec<RecentEntry> = self
            .held_recent()
            .into_iter()
            .filter(|entry| cleared.is_none_or(|c| entry.at > c))
            .collect();
        sort_newest_first(&mut out);
        out
    }

    /// How many keys the map holds, shown or not (a tester's check that Off left none).
    #[must_use]
    pub fn recent_entries_held(&self) -> usize {
        self.doc.get_map(RECENT).len()
    }

    /// Records an opening (criterion 49 a, b): nothing while off, nothing when `opening` is the
    /// document of the newest entry opened less than [`RECENT_REPEAT_MS`] before; otherwise the
    /// entry is written and every entry beyond the newest [`RECENT_KEPT`] (and every one hidden
    /// by a clear) is deleted, in one commit. Returns whether it wrote.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn record_opening(&self, opening: &RecentEntry) -> Result<bool, DevicesListError> {
        if !self.recent_on() {
            return Ok(false);
        }
        if let Some(newest) = self.recent().first()
            && newest.document == opening.document
            && newest.workspace == opening.workspace
            && (0..RECENT_REPEAT_MS).contains(&(opening.at.get() - newest.at.get()))
        {
            return Ok(false);
        }
        let map = self.doc.get_map(RECENT);
        map.insert(&hex(&opening.document), entry_value(opening))
            .map_err(|_| DevicesListError::Encode)?;
        let cleared = self.recent_cleared();
        let mut held = self.held_recent();
        sort_newest_first(&mut held);
        let hidden = |(index, entry): &(usize, &RecentEntry)| {
            *index >= RECENT_KEPT || cleared.is_some_and(|c| entry.at <= c)
        };
        for (_, entry) in held.iter().enumerate().filter(hidden) {
            map.delete(&hex(&entry.document))
                .map_err(|_| DevicesListError::Encode)?;
        }
        self.doc.commit();
        Ok(true)
    }

    /// Remove (criterion 50 a): deletes the entry of `document`; whether there was one.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn remove_recent(&self, document: [u8; 16]) -> Result<bool, DevicesListError> {
        let map = self.doc.get_map(RECENT);
        let key = hex(&document);
        if map.get(&key).is_none() {
            return Ok(false);
        }
        map.delete(&key).map_err(|_| DevicesListError::Encode)?;
        self.doc.commit();
        Ok(true)
    }

    /// Clear list (criterion 50 b): `recent_cleared` becomes `now` and every entry is deleted, in
    /// one commit. Whether anything changed.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn clear_recent(&self, now: UnixMillis) -> Result<bool, DevicesListError> {
        if self.recent_entries_held() == 0 && self.recent_cleared().is_some_and(|c| c >= now) {
            return Ok(false);
        }
        self.doc
            .get_map(ROOT)
            .insert(KEY_CLEARED, now.get())
            .map_err(|_| DevicesListError::Encode)?;
        self.delete_every_entry()?;
        self.doc.commit();
        Ok(true)
    }

    /// "Keep a recent list" (criterion 50 c): off also clears at `now`; on again starts empty.
    /// Whether the switch changed.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn set_recent_on(&self, on: bool, now: UnixMillis) -> Result<bool, DevicesListError> {
        if self.recent_on() == on {
            return Ok(false);
        }
        self.doc
            .get_map(ROOT)
            .insert(KEY_ON, on)
            .map_err(|_| DevicesListError::Encode)?;
        if on {
            self.doc.commit();
        } else {
            self.clear_recent(now)?;
        }
        Ok(true)
    }

    /// The race with a device that had not seen Off (criterion 50 c): while off, every entry
    /// the map still holds is deleted. Whether it deleted any.
    ///
    /// # Errors
    /// [`DevicesListError::Encode`].
    pub fn drop_recent_while_off(&self) -> Result<bool, DevicesListError> {
        if self.recent_on() || self.recent_entries_held() == 0 {
            return Ok(false);
        }
        self.delete_every_entry()?;
        self.doc.commit();
        Ok(true)
    }

    fn delete_every_entry(&self) -> Result<(), DevicesListError> {
        let map = self.doc.get_map(RECENT);
        let mut keys = Vec::new();
        map.for_each(|key, _| keys.push(key.to_owned()));
        for key in keys {
            map.delete(&key).map_err(|_| DevicesListError::Encode)?;
        }
        Ok(())
    }

    /// Every entry of the map that reads, shown or not.
    fn held_recent(&self) -> Vec<RecentEntry> {
        entries(&self.doc.get_map(RECENT))
            .into_iter()
            .filter_map(|(key, fields)| entry_of(&key, &fields))
            .collect()
    }
}

/// Newest first; equal times by document id, so every device orders alike.
fn sort_newest_first(entries: &mut [RecentEntry]) {
    entries.sort_by(|a, b| b.at.cmp(&a.at).then(a.document.cmp(&b.document)));
}

fn entry_value(entry: &RecentEntry) -> LoroValue {
    let mut value = HashMap::new();
    value.insert(
        KEY_WORKSPACE.to_owned(),
        LoroValue::from(hex(&entry.workspace)),
    );
    value.insert(KEY_AT.to_owned(), LoroValue::from(entry.at.get()));
    value.insert(KEY_NAME.to_owned(), LoroValue::from(entry.name.as_str()));
    let folders: Vec<LoroValue> = entry
        .folders
        .iter()
        .map(|f| LoroValue::from(f.as_str()))
        .collect();
    value.insert(KEY_FOLDERS.to_owned(), LoroValue::from(folders));
    plain_map(value)
}

fn entry_of(key: &str, fields: &HashMap<String, LoroValue>) -> Option<RecentEntry> {
    let at = match fields.get(KEY_AT) {
        Some(LoroValue::I64(at)) => UnixMillis::new(*at),
        _ => return None,
    };
    let folders = match fields.get(KEY_FOLDERS) {
        Some(LoroValue::List(items)) => items
            .iter()
            .map(|item| match item {
                LoroValue::String(text) => Some(text.to_string()),
                _ => None,
            })
            .collect::<Option<Vec<String>>>()?,
        None => Vec::new(),
        _ => return None,
    };
    Some(RecentEntry {
        document: unhex(key)?,
        workspace: unhex(&string_field(fields, KEY_WORKSPACE)?)?,
        at,
        name: string_field(fields, KEY_NAME)?,
        folders,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_of_another_shape_hides_only_itself() {
        let list = DevicesList::new(1);
        let good = RecentEntry {
            document: [1; 16],
            workspace: [2; 16],
            at: UnixMillis::new(5),
            name: "Lid".to_owned(),
            folders: Vec::new(),
        };
        list.record_opening(&good).unwrap();
        let map = list.doc.get_map(RECENT);
        map.insert("not-hex", LoroValue::from(1_i64)).unwrap();
        let mut odd = HashMap::new();
        odd.insert(KEY_AT.to_owned(), LoroValue::from("late"));
        map.insert(&hex(&[3; 16]), LoroValue::from(odd)).unwrap();
        list.doc.commit();
        assert_eq!(list.recent(), vec![good]);
    }
}
