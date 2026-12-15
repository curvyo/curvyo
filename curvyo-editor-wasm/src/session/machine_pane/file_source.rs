//! The Settings tab on a file source (`LinuxCNC`'s INI, a Smoothieware `config`, a Duet's
//! `config.g`; slices 10a to 10c, UX 19): the rows come from the file's keys, Write opens the
//! review in place of the table (a diff of the file, or key, old, new for Smoothieware), and
//! Confirm sends the rows with the hash of the file read. Session state only; the rules are
//! core's (`file_model`, the file catalogues).

use std::collections::BTreeSet;

use curvyo_connector_core::ini::{Hold, unified_diff};
use curvyo_connector_core::{
    Group, KeyChange, KeyKind, SettingKey, SettingWrite, SettingsSource, apply_for, duet_words,
    file_entry_of, file_position, ini_section_words, key_changes, parse_for, plan_for, same,
    write_rows,
};
use serde::Serialize;

use super::enabling::{Link, write_cause};
use super::view::{Control, GroupView, RowView};
use super::{Busy, SettingsModel};
use crate::session::Session;

/// The diff in place of the table (UX 19.4).
#[derive(Debug, Serialize)]
pub struct ReviewView {
    /// The file's name, "mill.ini".
    pub name: String,
    /// The unified diff of the file.
    pub diff: String,
    /// A per-key source (Smoothieware) shows these instead of the diff: key, old, new.
    pub keys: Vec<KeyChange>,
    /// The backup line, shown before the press.
    pub backup: String,
    /// How many settings the diff changes.
    pub count: usize,
    /// Confirm write.
    pub confirm: Control,
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

impl SettingsModel {
    /// The table is a file on the host.
    pub(super) fn is_file(&self) -> bool {
        self.source.is_file()
    }

    /// The rows Write sends, and the diff they make, or why there is none.
    fn change(&self) -> Result<(Vec<SettingWrite>, String), String> {
        let (Some(read), Some(file)) = (&self.read, &self.file) else {
            return Err("Nothing was read".to_owned());
        };
        let rows = plan_for(
            self.source,
            &file.text,
            &write_rows(&read.table, &self.open_edits()).rows,
        )
        .open;
        let new = apply_for(self.source, &file.text, &rows).map_err(|e| e.to_string())?;
        Ok((rows, unified_diff(&file.text, &new, &file.path)))
    }

    /// The `WriteSettings` of a file source: the rows and the hash of the file read.
    pub(super) fn file_request(&self) -> Option<String> {
        let (rows, _) = self.change().ok()?;
        let file = self.file.as_ref()?;
        (!rows.is_empty())
            .then(|| serde_json::json!({ "rows": rows, "file_base": file.hash }).to_string())
    }

    /// The text Save writes: the file with the wanted values in it.
    pub(super) fn file_save_text(&self) -> String {
        let Some(file) = &self.file else {
            return String::new();
        };
        self.change()
            .ok()
            .and_then(|(rows, _)| apply_for(self.source, &file.text, &rows).ok())
            .unwrap_or_else(|| file.text.clone())
    }

    /// The review, when it is open.
    pub(super) fn review_view(&self, link: &Link) -> Option<ReviewView> {
        if !self.review {
            return None;
        }
        let file = self.file.as_ref()?;
        let (rows, diff) = self.change().ok()?;
        let name = file_name(&file.path).to_owned();
        let cause = write_cause(link)
            .or_else(|| (self.busy == Some(Busy::Writing)).then(|| "Writing".to_owned()));
        let backup = match self.source {
            SettingsSource::SmoothieConfig => {
                "Backup first: the whole config, read back, kept on the connector host".to_owned()
            }
            _ => format!("A backup of {name} is kept first, in the connector's backups folder."),
        };
        let keys = if self.source.is_whole_file() {
            Vec::new()
        } else {
            key_changes(self.source, &file.text, &rows)
        };
        Some(ReviewView {
            backup,
            name,
            diff,
            keys,
            count: rows.len(),
            confirm: Control {
                enabled: cause.is_none(),
                busy: self.busy == Some(Busy::Writing),
                cause,
            },
        })
    }

    /// The rows of a file source in the groups of slice 1, then "Other keys".
    pub(super) fn file_groups(&self, owner: bool) -> Vec<GroupView> {
        let mut keys: BTreeSet<SettingKey> = BTreeSet::new();
        if let Some(read) = &self.read {
            keys.extend(read.table.iter().map(|(k, _)| k.clone()));
        }
        keys.extend(self.edits.keys().cloned());
        let order = |key: &SettingKey| {
            let section = match key.kind() {
                KeyKind::Ini { section, .. } => section,
                _ => String::new(),
            };
            (section, file_position(key))
        };
        let mut groups = Vec::new();
        for group in [
            Group::Motion,
            Group::LimitsAndHoming,
            Group::Travel,
            Group::SpindleAndLaser,
            Group::MotorsAndSteps,
            Group::DirectionsAndInputs,
            Group::StatusReport,
            Group::Other,
        ] {
            let mut mine: Vec<&SettingKey> = keys
                .iter()
                .filter(|k| file_entry_of(k).map_or(Group::Other, |e| e.group) == group)
                .collect();
            mine.sort_by_key(|k| (order(k), (*k).clone()));
            let rows: Vec<RowView> = mine.into_iter().map(|k| self.file_row(k, owner)).collect();
            if rows.is_empty() {
                continue;
            }
            groups.push(GroupView {
                name: if group == Group::Other {
                    Group::other_name(self.source)
                } else {
                    group.name()
                },
                changed: rows.iter().filter(|r| r.changed).count(),
                locked: rows.iter().filter(|r| r.locked).count(),
                rows,
            });
        }
        groups
    }

    /// The name in words and the key as the file writes it (the row's secondary text).
    fn file_names(key: &SettingKey) -> (String, String) {
        let entry = file_entry_of(key);
        let words = |fallback: String| entry.map_or(fallback, |e| e.words.to_owned());
        match key.kind() {
            KeyKind::Ini { section, name } => (
                format!(
                    "{}: {}",
                    ini_section_words(&section),
                    words(name.to_lowercase().replace('_', " "))
                ),
                format!("[{section}] {name}"),
            ),
            KeyKind::Smoothie(name) => (words(name.replace(['_', '.'], " ")), name),
            KeyKind::Duet { code, letter } => {
                let code_words = duet_words(&code, letter);
                (words(code_words.clone()), code_words)
            }
            _ => (key.to_string(), key.to_string()),
        }
    }

    fn file_row(&self, key: &SettingKey, owner: bool) -> RowView {
        let entry = file_entry_of(key);
        let read = self.read.as_ref().and_then(|r| r.table.get(key));
        let shown = self.shown(key);
        let lock = self.locks.get(key);
        let changed = self
            .edits
            .get(key)
            .is_some_and(|e| read.is_none_or(|r| !same(r, e)));
        let hold = self
            .file
            .as_ref()
            .and_then(|f| parse_for(self.source, &f.text).hold(key));
        let (name, code) = Self::file_names(key);
        let numeric = shown.is_some_and(|s| s.number().is_some());
        let editable = owner && entry.is_some() && numeric && hold.is_none() && lock.is_none();
        RowView {
            key: key.to_string(),
            name,
            kind: if entry.is_some() && numeric {
                "number"
            } else {
                "text"
            },
            value: shown.map(ToString::to_string).unwrap_or_default(),
            unit: entry.map_or("", |e| e.unit.label()),
            was: (changed && lock.is_none())
                .then(|| read.map(ToString::to_string))
                .flatten(),
            changed,
            invalid: self.refused.as_ref() == Some(key),
            unknown: shown.is_none(),
            editable,
            axes: 3,
            locked: lock.is_some(),
            lock: lock.map(super::locks::glyph_words),
            note: match (lock, hold) {
                (Some(_), _) if changed => Some("not written"),
                (_, Some(Hold::Repeated)) => Some("twice in the file"),
                (_, Some(Hold::Continued)) => Some("over several lines"),
                (_, Some(Hold::Checksum)) => Some("has a checksum"),
                (_, Some(Hold::Conditional)) => Some("inside an if or while"),
                _ if self.restart.contains(key) => Some(self.source.row_note()),
                _ => None,
            },
            code: Some(code),
            detail: self.notes.get(key).cloned(),
        }
    }
}

impl Session {
    /// Write on a file source: opens the diff in place of the table. False for GRBL, for nothing
    /// changed, or when the rows cannot go into the file (the status line says why).
    pub fn machine_settings_review_open(&mut self, id: &str) -> bool {
        let model = self.pane_model(id);
        if !model.is_file() {
            return false;
        }
        match model.change() {
            Ok((rows, _)) if !rows.is_empty() => {
                model.failure = None;
                model.review = true;
                true
            }
            Ok(_) => false,
            Err(why) => {
                model.failure = Some(why);
                false
            }
        }
    }

    /// Back from the diff to the table; nothing was written.
    pub fn machine_settings_review_close(&mut self, id: &str) {
        self.pane_model(id).review = false;
    }
}
