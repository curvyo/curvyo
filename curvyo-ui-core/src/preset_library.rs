//! The maker's generator presets on this device (ADR 0105 decisions 1, 6 and 7,
//! `specs/0151-generator-ui-polish` criteria 19, 20, 23 and 24): the listed record texts and the
//! host writes a save, rename, update or delete makes. A text that does not read is kept as it
//! is and never rewritten.

use std::collections::BTreeMap;

use curvyo_extension_core::StoredParams;
use curvyo_laser_core::{LibraryWrite, record_file_name, record_id};

use crate::preset_record::{
    MAX_PRESET_TEXT_BYTES, MAX_PRESETS, NameRefusal, Preset, PresetReadError, automatic_name,
    checked_name, read_preset, write_preset,
};

/// One listed record: its exact text and what reading it gave.
#[derive(Debug, Clone, PartialEq)]
pub struct PresetEntry {
    /// The record id.
    pub id: String,
    /// The exact text the host listed or the session wrote.
    pub text: String,
    /// The preset, or why it did not read.
    pub read: Result<Preset, PresetReadError>,
}

/// Why a save, rename or update was refused, with the reason the row shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PresetRefusal {
    /// The typed name.
    #[error("{0}")]
    Name(NameRefusal),
    /// The record would be over 64 KiB (a very long code text).
    #[error("The preset is too large to keep.")]
    TooLarge,
    /// 1,000 presets are kept already.
    #[error("1,000 presets are the most that can be kept.")]
    Full,
    /// No such preset, or one that does not read.
    #[error("The preset cannot be changed.")]
    Unavailable,
}

/// The listed presets by id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresetLibrary {
    entries: BTreeMap<String, PresetEntry>,
}

impl PresetLibrary {
    /// The records the host listed, `(file name, text)` pairs; names that are not `<uuid>.json`
    /// are ignored, at most [`MAX_PRESETS`] are taken.
    #[must_use]
    pub fn load(files: &[(String, String)]) -> Self {
        let mut library = Self::default();
        for (name, text) in files {
            if library.entries.len() >= MAX_PRESETS {
                break;
            }
            if let Some(id) = record_id(name) {
                library.put(id, text);
            }
        }
        library
    }

    /// Keeps `text` as the record `id` (a load or an arrival), read or not.
    pub fn put(&mut self, id: &str, text: &str) {
        let read = read_preset(&record_file_name(id), text);
        self.entries.insert(
            id.to_owned(),
            PresetEntry {
                id: id.to_owned(),
                text: text.to_owned(),
                read,
            },
        );
    }

    /// Forgets the record `id` (a removal that arrived); whether it was there.
    pub fn forget(&mut self, id: &str) -> bool {
        self.entries.remove(id).is_some()
    }

    /// The record `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&PresetEntry> {
        self.entries.get(id)
    }

    /// The readable preset `id`.
    #[must_use]
    pub fn preset(&self, id: &str) -> Option<&Preset> {
        self.get(id).and_then(|entry| entry.read.as_ref().ok())
    }

    /// Every record, by id.
    pub fn entries(&self) -> impl Iterator<Item = &PresetEntry> {
        self.entries.values()
    }

    /// How many records are kept.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no record is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The readable presets of `generator`, A to Z by name (case-insensitive), then by the time
    /// saved (UX notes P2.2).
    #[must_use]
    pub fn of_kind(&self, generator: &str) -> Vec<&Preset> {
        let mut presets: Vec<&Preset> = self
            .entries
            .values()
            .filter_map(|entry| entry.read.as_ref().ok())
            .filter(|preset| preset.generator == generator)
            .collect();
        presets.sort_by(|a, b| {
            (a.name.to_lowercase(), a.modified, &a.id).cmp(&(
                b.name.to_lowercase(),
                b.modified,
                &b.id,
            ))
        });
        presets
    }

    fn names_of_kind<'a>(&'a self, generator: &str, except: Option<&str>) -> Vec<&'a str> {
        self.of_kind(generator)
            .into_iter()
            .filter(|preset| Some(preset.id.as_str()) != except)
            .map(|preset| preset.name.as_str())
            .collect()
    }

    /// The automatic name a new preset of `generator` labelled `label` gets.
    #[must_use]
    pub fn automatic_name(&self, generator: &str, label: &str) -> String {
        automatic_name(label, &self.names_of_kind(generator, None))
    }

    /// Saves a new preset `id` of `generator` with `params` (criterion 19): `name` is the typed
    /// name, `None` for the automatic one of `label`.
    ///
    /// # Errors
    /// The [`PresetRefusal`]: a taken or bad name, a record over 64 KiB, the 1,001st preset.
    pub fn save(
        &mut self,
        id: &str,
        generator: &str,
        label: &str,
        name: Option<&str>,
        params: StoredParams,
        modified: u64,
    ) -> Result<LibraryWrite, PresetRefusal> {
        if self.entries.len() >= MAX_PRESETS {
            return Err(PresetRefusal::Full);
        }
        let name = match name {
            Some(typed) => checked_name(typed, self.names_of_kind(generator, None))
                .map_err(PresetRefusal::Name)?,
            None => self.automatic_name(generator, label),
        };
        self.write(Preset {
            id: id.to_owned(),
            generator: generator.to_owned(),
            name,
            modified,
            params,
        })
    }

    /// Renames the preset `id` (criterion 23): only `name` and `modified` change.
    ///
    /// # Errors
    /// The [`PresetRefusal`].
    pub fn rename(
        &mut self,
        id: &str,
        typed: &str,
        modified: u64,
    ) -> Result<LibraryWrite, PresetRefusal> {
        let mut preset = self.preset(id).ok_or(PresetRefusal::Unavailable)?.clone();
        preset.name = checked_name(typed, self.names_of_kind(&preset.generator, Some(id)))
            .map_err(PresetRefusal::Name)?;
        preset.modified = next_modified(preset.modified, modified);
        self.write(preset)
    }

    /// Replaces the values of the preset `id` with `params` (criterion 23).
    ///
    /// # Errors
    /// The [`PresetRefusal`].
    pub fn update(
        &mut self,
        id: &str,
        params: StoredParams,
        modified: u64,
    ) -> Result<LibraryWrite, PresetRefusal> {
        let mut preset = self.preset(id).ok_or(PresetRefusal::Unavailable)?.clone();
        preset.params = params;
        preset.modified = next_modified(preset.modified, modified);
        self.write(preset)
    }

    /// Deletes the record `id`, read or not (criterion 23; no undo).
    pub fn delete(&mut self, id: &str) -> Option<LibraryWrite> {
        self.entries
            .remove(id)
            .map(|_| LibraryWrite::Remove { id: id.to_owned() })
    }

    fn write(&mut self, preset: Preset) -> Result<LibraryWrite, PresetRefusal> {
        let text = write_preset(&preset);
        if text.len() > MAX_PRESET_TEXT_BYTES {
            return Err(PresetRefusal::TooLarge);
        }
        let id = preset.id.clone();
        self.entries.insert(
            id.clone(),
            PresetEntry {
                id: id.clone(),
                text: text.clone(),
                read: Ok(preset),
            },
        );
        Ok(LibraryWrite::Write { id, text })
    }
}

/// A `modified` that rises past `old` even on a clock that went back.
fn next_modified(old: u64, now: u64) -> u64 {
    now.max(old.saturating_add(1))
}
