//! The import edit of a palette read from a `.gpl` file (`specs/0022-color-management`
//! criteria 24, 26, 27, 30, ADR 54aq decision 15): the new record, its name rule, the cap.

use crate::palette_gpl::GplPalette;
use crate::palette_record::{MAX_PALETTE_NAME_CHARS, MAX_PALETTE_RECORDS};
use crate::palettes::{PaletteEdit, PaletteLibrary, PaletteRefusal};

impl PaletteLibrary {
    /// "Palette N" with the smallest free N (criterion 15), shared by New palette and the import.
    #[must_use]
    pub(crate) fn free_palette_name(&self) -> String {
        (1..=MAX_PALETTE_RECORDS + 1)
            .map(|n| format!("Palette {n}"))
            .find(|name| !self.name_taken(name, None))
            .unwrap_or_default()
    }

    /// The name an imported palette gets (criterion 27): `typed` trimmed and cut to 32 characters,
    /// "Palette N" when nothing is left, made unique ignoring case by " 2", " 3", ... (cut so the
    /// result stays within 32 characters).
    #[must_use]
    pub fn import_name(&self, typed: &str) -> String {
        let base: String = typed
            .trim()
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(MAX_PALETTE_NAME_CHARS)
            .collect();
        let base = base.trim().to_owned();
        if base.is_empty() {
            return self.free_palette_name();
        }
        if !self.name_taken(&base, None) {
            return base;
        }
        (2..=MAX_PALETTE_RECORDS + 2)
            .map(|n| {
                let suffix = format!(" {n}");
                let room = MAX_PALETTE_NAME_CHARS - suffix.chars().count();
                let cut: String = base.chars().take(room).collect();
                format!("{}{suffix}", cut.trim_end())
            })
            .find(|name| !self.name_taken(name, None))
            .unwrap_or_default()
    }

    /// Makes the palette `read` a new user palette `id`, active and stored at once (criterion 26).
    ///
    /// # Errors
    /// [`PaletteRefusal::Cap`] with two user palettes shown.
    pub fn import_palette(
        &mut self,
        id: &str,
        read: &GplPalette,
        now: u64,
    ) -> Result<PaletteEdit, PaletteRefusal> {
        if self.at_cap() {
            return Err(PaletteRefusal::Cap);
        }
        let name = self.import_name(&read.name);
        Ok(self.add_record(id, name, read.entries.clone(), now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette_gpl::read_gpl_text;

    const A: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
    const B: &str = "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c";
    const C: &str = "5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875";

    fn read(name_line: &str) -> GplPalette {
        read_gpl_text(&format!("GIMP Palette\n{name_line}\n1 2 3\n"), "file.gpl").unwrap()
    }

    #[test]
    fn the_name_is_trimmed_cut_and_unique_ignoring_case() {
        let mut library = PaletteLibrary::default();
        library
            .import_palette(A, &read("Name:   Workshop  "), 1)
            .unwrap();
        assert_eq!(library.palette(A).unwrap().name, "Workshop");
        assert_eq!(library.import_name("WORKSHOP"), "WORKSHOP 2");
        assert_eq!(library.import_name("workshop"), "workshop 2");
        let long = "x".repeat(40);
        assert_eq!(library.import_name(&long), "x".repeat(32));
        library
            .import_palette(B, &read(&format!("Name: {long}")), 2)
            .unwrap();
        assert_eq!(library.import_name(&long), format!("{} 2", "x".repeat(30)));
        assert_eq!(library.import_name("   "), "Palette 1");
    }

    #[test]
    fn the_import_is_active_stored_and_refused_at_the_cap() {
        let mut library = PaletteLibrary::default();
        let edit = library.import_palette(A, &read("Name: One"), 5).unwrap();
        assert_eq!(library.active_id(), Some(A));
        assert_eq!(edit.writes.len(), 1);
        assert_eq!(library.palette(A).unwrap().entries.len(), 1);
        for n in 2..=100u32 {
            let id = format!("00000000-0000-4000-8000-{n:012}");
            library
                .import_palette(&id, &read(&format!("Name: P{n}")), u64::from(n))
                .unwrap();
        }
        assert_eq!(
            library.import_palette(C, &read("Name: Three"), 7),
            Err(PaletteRefusal::Cap)
        );
    }
}
