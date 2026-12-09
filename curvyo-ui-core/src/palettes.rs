//! The maker's palettes on this device: the readable user palettes, the active one, and every
//! edit (`specs/0022-color-management` criteria 13 to 21, 41, 42, ADR 1v1w decisions 6, 7, 9).
//!
//! Pure: store texts come in, the host writes (`LibraryWrite`, the choice file text) come out. There
//! is no built-in palette. Edits are applied to the list at once and never touch a document.

use curvyo_library_core::LibraryWrite;

use crate::palette_record::{
    ChoiceLoad, MAX_PALETTE_ENTRIES, MAX_PALETTE_NAME_CHARS, MAX_STORE_FILES, PaletteEntry,
    PaletteReadError, PaletteRecord, read_choice, write_choice,
};
use crate::palette_store::{MAX_STORE_ENTRIES, read_store, store_id, write_store};

/// The most user palettes shown and kept (criteria 13, 49).
pub const MAX_USER_PALETTES: usize = 100;

/// One palette as the chooser and the grid show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownPalette {
    /// The record id.
    pub id: String,
    /// The name.
    pub name: String,
    /// The entries, in order.
    pub entries: Vec<PaletteEntry>,
}

/// Why a palette edit was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PaletteRefusal {
    /// No palette is active.
    #[error("No palette")]
    NoPalette,
    /// The most user palettes are shown already.
    #[error("Delete a palette first")]
    Cap,
    /// The palette is not in the list.
    #[error("No such palette")]
    Missing,
    /// The palette holds the most entries.
    #[error("The palette is full")]
    Full,
    /// The entry is in the palette (RGBA, maker and code).
    #[error("Already in the palette")]
    Duplicate,
    /// No such entry.
    #[error("No such color")]
    NoEntry,
}

/// Why a typed name was refused (criterion 15, UX notes U8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NameRefusal {
    /// Nothing but spaces.
    #[error("Enter a name.")]
    Empty,
    /// Over 32 characters after trimming.
    #[error("Enter a name of at most 32 characters.")]
    TooLong,
    /// Another palette has it (ignoring case).
    #[error("Enter a name no other palette has.")]
    Taken,
}

/// What an edit asks of the host.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PaletteEdit {
    /// The record writes and removals, in order.
    pub writes: Vec<LibraryWrite>,
    /// The new text of `palette-choice.json` when the active palette changed and the file may be
    /// written.
    pub choice: Option<String>,
}

/// The palettes of a session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaletteLibrary {
    /// Every readable user record, by `created` then id.
    pub(crate) records: Vec<PaletteRecord>,
    /// Damaged and newer records, skipped and untouched on disk.
    unreadable: usize,
    pub(crate) active: Option<String>,
    /// A newer choice file stands: it is never written this run (ADR 54aq decision 7).
    choice_read_only: bool,
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl PaletteLibrary {
    /// The palettes from the listed store files (`(file name, text)`) and the choice file's text
    /// (`None`: no file). `extra_unreadable` is what the migration could not read. Names that are
    /// not `<uuid>.gpl` are ignored, at most 200 files are read in file-name order, an unreadable
    /// one is counted and left alone.
    #[must_use]
    pub fn load(files: &[(String, String)], extra_unreadable: usize, choice: Option<&str>) -> Self {
        let mut records = Vec::new();
        let mut unreadable = extra_unreadable;
        let mut named: Vec<&(String, String)> = files
            .iter()
            .filter(|(name, _)| store_id(name).is_some())
            .collect();
        named.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, text) in named.into_iter().take(MAX_STORE_FILES) {
            match read_store(name, text, MAX_STORE_ENTRIES) {
                Ok(record) => records.push(record),
                Err(PaletteReadError::Damaged | PaletteReadError::Newer) => unreadable += 1,
            }
        }
        records.sort_by(|a, b| (a.created, &a.id).cmp(&(b.created, &b.id)));
        let mut library = Self {
            records,
            unreadable,
            ..Self::default()
        };
        match choice.map(read_choice) {
            Some(ChoiceLoad::Read(id)) => library.active = Some(id),
            Some(ChoiceLoad::Newer) => library.choice_read_only = true,
            Some(ChoiceLoad::Damaged) | None => {}
        }
        library
    }

    pub(crate) fn sort_records(&mut self) {
        self.records
            .sort_by(|a, b| (a.created, &a.id).cmp(&(b.created, &b.id)));
    }

    /// The user palettes shown: the first ones by creation.
    fn shown_user(&self) -> &[PaletteRecord] {
        &self.records[..self.records.len().min(MAX_USER_PALETTES)]
    }

    /// The count of damaged and newer records (criterion 21).
    #[must_use]
    pub const fn unreadable(&self) -> usize {
        self.unreadable
    }

    /// Whether New, Copy and Import are inert: the most user palettes exist.
    #[must_use]
    pub fn at_cap(&self) -> bool {
        self.records.len() >= MAX_USER_PALETTES
    }

    /// The id of the active palette: a shown one, else none.
    #[must_use]
    pub fn active_id(&self) -> Option<&str> {
        let active = self.active.as_deref()?;
        self.shown_user()
            .iter()
            .any(|r| r.id == active)
            .then_some(active)
    }

    /// The shown user palettes.
    #[must_use]
    pub fn shown(&self) -> Vec<ShownPalette> {
        self.shown_user()
            .iter()
            .map(|record| ShownPalette {
                id: record.id.clone(),
                name: record.name.clone(),
                entries: record.entries.clone(),
            })
            .collect()
    }

    /// The palette `id` as shown, if it is.
    #[must_use]
    pub fn palette(&self, id: &str) -> Option<ShownPalette> {
        self.shown().into_iter().find(|p| p.id == id)
    }

    pub(crate) fn choice_text(&self, before: Option<&str>) -> Option<String> {
        (!self.choice_read_only && before != self.active_id())
            .then(|| write_choice(self.active_id()))
    }

    fn user_index(&self, id: &str) -> Result<usize, PaletteRefusal> {
        self.shown_user()
            .iter()
            .position(|r| r.id == id)
            .ok_or(PaletteRefusal::Missing)
    }

    pub(crate) fn write_of(record: &PaletteRecord) -> LibraryWrite {
        LibraryWrite::Write {
            id: record.id.clone(),
            text: write_store(record),
        }
    }

    /// Makes `id` the active palette. `None` for a palette that is not shown.
    pub fn select(&mut self, id: &str) -> Option<PaletteEdit> {
        if !self.shown_user().iter().any(|r| r.id == id) {
            return None;
        }
        let before = self.active_id().map(str::to_owned);
        self.active = Some(id.to_owned());
        Some(PaletteEdit {
            writes: Vec::new(),
            choice: self.choice_text(before.as_deref()),
        })
    }

    pub(crate) fn name_taken(&self, name: &str, except: Option<&str>) -> bool {
        self.records
            .iter()
            .filter(|r| Some(r.id.as_str()) != except)
            .any(|r| same_name(&r.name, name))
    }

    /// An empty palette "Palette N" (the smallest free N), selected.
    ///
    /// # Errors
    /// [`PaletteRefusal::Cap`] with the most user palettes shown.
    pub fn new_palette(&mut self, id: &str, now: u64) -> Result<PaletteEdit, PaletteRefusal> {
        if self.at_cap() {
            return Err(PaletteRefusal::Cap);
        }
        let name = self.free_palette_name();
        Ok(self.add_record(id, name, Vec::new(), now))
    }

    /// A copy of the palette `source` named `<name> copy` (or `<name> copy 2`, ...), selected.
    ///
    /// # Errors
    /// [`PaletteRefusal::Cap`] with the most user palettes shown, [`PaletteRefusal::Missing`] for
    /// a palette that is not shown.
    pub fn copy_palette(
        &mut self,
        source: &str,
        id: &str,
        now: u64,
    ) -> Result<PaletteEdit, PaletteRefusal> {
        if self.at_cap() {
            return Err(PaletteRefusal::Cap);
        }
        let from = self.palette(source).ok_or(PaletteRefusal::Missing)?;
        self.copy_of(&from, id, now).map(|(edit, _)| edit)
    }

    pub(crate) fn add_record(
        &mut self,
        id: &str,
        name: String,
        entries: Vec<PaletteEntry>,
        now: u64,
    ) -> PaletteEdit {
        let before = self.active_id().map(str::to_owned);
        let record = PaletteRecord {
            id: id.to_owned(),
            created: now,
            modified: now,
            name,
            entries,
        };
        let write = Self::write_of(&record);
        self.records.push(record);
        self.records
            .sort_by(|a, b| (a.created, &a.id).cmp(&(b.created, &b.id)));
        self.active = Some(id.to_owned());
        PaletteEdit {
            writes: vec![write],
            choice: self.choice_text(before.as_deref()),
        }
    }

    /// The name `typed` as it would be stored for the palette `id`.
    ///
    /// # Errors
    /// The [`NameRefusal`].
    pub fn checked_name(&self, id: &str, typed: &str) -> Result<String, NameRefusal> {
        let name = typed.trim();
        if name.is_empty() {
            return Err(NameRefusal::Empty);
        }
        if name.chars().count() > MAX_PALETTE_NAME_CHARS {
            return Err(NameRefusal::TooLong);
        }
        if self.name_taken(name, Some(id)) {
            return Err(NameRefusal::Taken);
        }
        Ok(name.to_owned())
    }

    /// Renames the user palette `id`.
    ///
    /// # Errors
    /// [`PaletteRefusal`] for a missing palette; the inner result is the name check.
    pub fn rename(
        &mut self,
        id: &str,
        typed: &str,
        now: u64,
    ) -> Result<Result<PaletteEdit, NameRefusal>, PaletteRefusal> {
        let at = self.user_index(id)?;
        let name = match self.checked_name(id, typed) {
            Ok(name) => name,
            Err(refusal) => return Ok(Err(refusal)),
        };
        if self.records[at].name == name {
            return Ok(Ok(PaletteEdit::default()));
        }
        self.records[at].name = name;
        self.records[at].modified = now;
        Ok(Ok(PaletteEdit {
            writes: vec![Self::write_of(&self.records[at])],
            choice: None,
        }))
    }

    /// Deletes the user palette `id`; the next palette in list order becomes active when it was
    /// (else the previous, else none).
    ///
    /// # Errors
    /// [`PaletteRefusal::Missing`].
    pub fn delete(&mut self, id: &str) -> Result<PaletteEdit, PaletteRefusal> {
        let at = self.user_index(id)?;
        let before = self.active_id().map(str::to_owned);
        self.records.remove(at);
        if self.active.as_deref() == Some(id) {
            let shown = self.shown_user();
            self.active = shown
                .get(at)
                .or_else(|| at.checked_sub(1).and_then(|previous| shown.get(previous)))
                .map(|record| record.id.clone());
        }
        Ok(PaletteEdit {
            writes: vec![LibraryWrite::Remove { id: id.to_owned() }],
            choice: self.choice_text(before.as_deref()),
        })
    }

    /// Why `entry` cannot be added to the palette `id` as its last entry, `None` when it can: one
    /// rule for the button's cause and for the edit.
    #[must_use]
    pub fn add_refusal(&self, id: &str, entry: &PaletteEntry) -> Option<PaletteRefusal> {
        let Some(record) = self.shown_user().iter().find(|r| r.id == id) else {
            return Some(PaletteRefusal::Missing);
        };
        if record.entries.len() >= MAX_PALETTE_ENTRIES {
            Some(PaletteRefusal::Full)
        } else if record.entries.iter().any(|held| held.same_as(entry)) {
            Some(PaletteRefusal::Duplicate)
        } else {
            None
        }
    }

    fn edit_entries(
        &mut self,
        id: &str,
        now: u64,
        change: impl FnOnce(&mut Vec<PaletteEntry>) -> Result<(), PaletteRefusal>,
    ) -> Result<PaletteEdit, PaletteRefusal> {
        let at = self.user_index(id)?;
        let mut entries = self.records[at].entries.clone();
        change(&mut entries)?;
        if entries == self.records[at].entries {
            return Ok(PaletteEdit::default());
        }
        self.records[at].entries = entries;
        self.records[at].modified = now;
        Ok(PaletteEdit {
            writes: vec![Self::write_of(&self.records[at])],
            choice: None,
        })
    }

    /// Appends `entry` as the last entry of the user palette `id`.
    ///
    /// # Errors
    /// [`PaletteRefusal::Full`] or [`PaletteRefusal::Duplicate`].
    pub fn add_entry(
        &mut self,
        id: &str,
        entry: PaletteEntry,
        now: u64,
    ) -> Result<PaletteEdit, PaletteRefusal> {
        if let Some(refusal) = self.add_refusal(id, &entry) {
            return Err(refusal);
        }
        self.edit_entries(id, now, |entries| {
            entries.push(entry);
            Ok(())
        })
    }

    /// Removes the entry at `index` of the user palette `id`.
    ///
    /// # Errors
    /// [`PaletteRefusal::NoEntry`].
    pub fn remove_entry(
        &mut self,
        id: &str,
        index: usize,
        now: u64,
    ) -> Result<PaletteEdit, PaletteRefusal> {
        self.edit_entries(id, now, |entries| {
            if index >= entries.len() {
                return Err(PaletteRefusal::NoEntry);
            }
            entries.remove(index);
            Ok(())
        })
    }

    /// Moves the entry at `from` so that it ends at index `to` (clamped to the last place) in the
    /// user palette `id`; moving to the same place changes nothing.
    ///
    /// # Errors
    /// [`PaletteRefusal::NoEntry`].
    pub fn move_entry(
        &mut self,
        id: &str,
        from: usize,
        to: usize,
        now: u64,
    ) -> Result<PaletteEdit, PaletteRefusal> {
        self.edit_entries(id, now, |entries| {
            if from >= entries.len() {
                return Err(PaletteRefusal::NoEntry);
            }
            let item = entries.remove(from);
            entries.insert(to.min(entries.len()), item);
            Ok(())
        })
    }

    /// Sets or clears (`None`, or text that is empty after trimming) the name of the entry at
    /// `index` of the user palette `id` (criterion 47): at most 40 characters, a control character
    /// becomes a blank, a name equal to the entry's own hex is no name.
    ///
    /// # Errors
    /// [`PaletteRefusal::NoEntry`].
    pub fn set_entry_name(
        &mut self,
        id: &str,
        index: usize,
        typed: Option<&str>,
        now: u64,
    ) -> Result<PaletteEdit, PaletteRefusal> {
        let name = typed.and_then(|text| {
            let single: String = text
                .chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .take(crate::palette_gpl::MAX_ENTRY_NAME_CHARS)
                .collect();
            let single = single.trim().to_owned();
            let own_hex = |entry: &PaletteEntry| crate::palette_gpl::hex6(entry.swatch.color);
            let at = self
                .records
                .iter()
                .find(|r| r.id == id)?
                .entries
                .get(index)?;
            (!single.is_empty() && !single.eq_ignore_ascii_case(&own_hex(at))).then_some(single)
        });
        self.edit_entries(id, now, |entries| {
            let entry = entries.get_mut(index).ok_or(PaletteRefusal::NoEntry)?;
            entry.name = name;
            Ok(())
        })
    }
}
