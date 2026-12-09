//! The palette list's side of the library sync (`specs/0022-color-management` R6, criteria 64 to
//! 67, ADR 09q8): the store texts the stream carries, an arriving winner, a removal, and the
//! conflict copy. Pure, like the list.

use curvyo_library_core::LibraryWrite;

use crate::palette_record::{MAX_PALETTE_NAME_CHARS, PaletteRecord};
use crate::palette_store::{MAX_STORE_ENTRIES, read_store, store_file_name, write_store};
use crate::palettes::{PaletteEdit, PaletteLibrary};

/// The suffix of a conflict copy's name.
const CONFLICT_SUFFIX: &str = " (conflict)";

impl PaletteLibrary {
    /// Every readable user palette as `(id, store text)`, for the first sync.
    #[must_use]
    pub fn texts(&self) -> Vec<(String, String)> {
        self.records
            .iter()
            .map(|record| (record.id.clone(), write_store(record)))
            .collect()
    }

    /// The store text of the palette `id`, shown or not.
    #[must_use]
    pub fn text(&self, id: &str) -> Option<String> {
        self.records
            .iter()
            .find(|record| record.id == id)
            .map(write_store)
    }

    /// The name of the palette `id`.
    #[must_use]
    pub fn name_of(&self, id: &str) -> Option<String> {
        self.records
            .iter()
            .find(|record| record.id == id)
            .map(|record| record.name.clone())
    }

    /// Makes the arrived store `text` the palette `id`: replaces the record or adds it, without
    /// touching the active palette. `false` when the text does not read (it is then left alone).
    pub fn put_text(&mut self, id: &str, text: &str) -> bool {
        let Ok(record) = read_store(&store_file_name(id), text, MAX_STORE_ENTRIES) else {
            return false;
        };
        self.records.retain(|held| held.id != id);
        self.records.push(record);
        self.sort_records();
        true
    }

    /// Removes the palette `id` after it was deleted elsewhere (criterion 67): the next palette
    /// becomes active when it was (else the previous, else none). `None` when it is not here.
    pub fn remove_synced(&mut self, id: &str) -> Option<PaletteEdit> {
        let at = self.records.iter().position(|record| record.id == id)?;
        let before = self.active_id().map(str::to_owned);
        self.records.remove(at);
        if self.active.as_deref() == Some(id) {
            self.active = self
                .records
                .get(at)
                .or_else(|| {
                    at.checked_sub(1)
                        .and_then(|previous| self.records.get(previous))
                })
                .map(|record| record.id.clone());
        }
        Some(PaletteEdit {
            writes: vec![LibraryWrite::Remove { id: id.to_owned() }],
            choice: self.choice_text(before.as_deref()),
        })
    }

    /// The name of a conflict copy of a palette called `name` (criterion 65): "`<name> (conflict)`"
    /// with the name cut so the whole stays within 32 characters, then made unique ignoring case
    /// with " 2", " 3", ...
    #[must_use]
    pub fn conflict_name(&self, name: &str) -> String {
        let room = |suffix: &str| MAX_PALETTE_NAME_CHARS - suffix.chars().count();
        let base = |suffix: &str| -> String {
            let cut: String = name.trim().chars().take(room(suffix)).collect();
            format!("{}{suffix}", cut.trim_end())
        };
        let first = base(CONFLICT_SUFFIX);
        if !self.name_taken(&first, None) {
            return first;
        }
        (2..=crate::palette_record::MAX_PALETTE_RECORDS + 2)
            .map(|n| base(&format!("{CONFLICT_SUFFIX} {n}")))
            .find(|candidate| !self.name_taken(candidate, None))
            .unwrap_or(first)
    }

    /// Keeps the losing `loser` text of a palette as a visible palette beside it (criterion 65): a
    /// new palette `fresh` with the loser's entries and order, named by [`Self::conflict_name`],
    /// created and modified `now`. The active palette does not change and the limit of palettes
    /// does not apply (a colour is never lost). The edit to store and the loser's own name, or
    /// `None` when the text does not read.
    pub fn add_conflict_copy(
        &mut self,
        original: &str,
        fresh: &str,
        loser: &str,
        now: u64,
    ) -> Option<(PaletteEdit, String)> {
        let read = read_store(&store_file_name(original), loser, MAX_STORE_ENTRIES).ok()?;
        let record = PaletteRecord {
            id: fresh.to_owned(),
            created: now,
            modified: now,
            name: self.conflict_name(&read.name),
            entries: read.entries,
        };
        let write = Self::write_of(&record);
        self.records.push(record);
        self.sort_records();
        Some((
            PaletteEdit {
                writes: vec![write],
                choice: None,
            },
            read.name,
        ))
    }
}
