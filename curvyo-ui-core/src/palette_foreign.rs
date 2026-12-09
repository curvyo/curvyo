//! Palettes that are not in the library made into user palettes: Copy of a provided or project
//! palette and **Add to my palettes** (`specs/0022-color-management` criteria 70, 74).

use crate::palette_record::{
    MAX_PALETTE_ENTRIES, MAX_PALETTE_NAME_CHARS, MAX_PALETTE_RECORDS, PaletteEntry,
};
use crate::palettes::{PaletteEdit, PaletteLibrary, PaletteRefusal, ShownPalette};

impl PaletteLibrary {
    /// A copy of `from` named `<name> copy` (or `<name> copy 2`, ...), selected, with the first 512
    /// entries; the second value is how many entries lay beyond (ADR 1v1w decision 2).
    ///
    /// # Errors
    /// [`PaletteRefusal::Cap`] with the most user palettes shown.
    pub fn copy_of(
        &mut self,
        from: &ShownPalette,
        id: &str,
        now: u64,
    ) -> Result<(PaletteEdit, usize), PaletteRefusal> {
        if self.at_cap() {
            return Err(PaletteRefusal::Cap);
        }
        let name = (1..=MAX_PALETTE_RECORDS + 1)
            .map(|n| {
                let suffix = if n == 1 {
                    " copy".to_owned()
                } else {
                    format!(" copy {n}")
                };
                // A long name is cut so the copy fits the 32 characters (Proposal).
                let room = MAX_PALETTE_NAME_CHARS - suffix.chars().count();
                let base: String = from.name.chars().take(room).collect();
                format!("{}{suffix}", base.trim_end())
            })
            .find(|name| !self.name_taken(name, None))
            .unwrap_or_default();
        Ok(self.add_cut(id, name, &from.entries, now))
    }

    /// Makes the project copy `from` a user palette with its own id and name (made unique), so
    /// the library holds it and syncs it (criterion 70).
    ///
    /// # Errors
    /// [`PaletteRefusal::Cap`] with the most user palettes shown, [`PaletteRefusal::Duplicate`]
    /// when the library holds `id` already.
    pub fn add_foreign(
        &mut self,
        from: &ShownPalette,
        now: u64,
    ) -> Result<(PaletteEdit, usize), PaletteRefusal> {
        if self.records.iter().any(|record| record.id == from.id) {
            return Err(PaletteRefusal::Duplicate);
        }
        if self.at_cap() {
            return Err(PaletteRefusal::Cap);
        }
        let name = self.import_name(&from.name);
        Ok(self.add_cut(&from.id, name, &from.entries, now))
    }

    fn add_cut(
        &mut self,
        id: &str,
        name: String,
        entries: &[PaletteEntry],
        now: u64,
    ) -> (PaletteEdit, usize) {
        let kept = entries.len().min(MAX_PALETTE_ENTRIES);
        let edit = self.add_record(id, name, entries[..kept].to_vec(), now);
        (edit, entries.len() - kept)
    }

    /// Whether the library holds the palette `id`.
    #[must_use]
    pub fn has(&self, id: &str) -> bool {
        self.records.iter().any(|record| record.id == id)
    }

    /// The `modified` of the library palette `id`, `None` when the library lacks it.
    #[must_use]
    pub fn modified_of(&self, id: &str) -> Option<u64> {
        self.records
            .iter()
            .find(|record| record.id == id)
            .map(|record| record.modified)
    }
}
