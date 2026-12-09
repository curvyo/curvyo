//! The `.gpl` import and export of the colour block's palettes in a session
//! (`specs/0022-color-management` criteria 24 to 37, ADR 54aq decision 18).
//!
//! The codec is `curvyo_ui_core::palette_gpl`, the edit `palette_import`; this is the glue to the
//! palette list and the host queue. An import is a palette edit: stored at once, no undo step,
//! never dirty.

use curvyo_ui_core::palette_gpl::{GplReport, gpl_file_name, read_gpl, write_gpl};
use curvyo_ui_core::palettes::PaletteRefusal;

use super::Session;

/// A palette imported from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GplImport {
    /// The new palette's id.
    pub id: String,
    /// How many colours it holds.
    pub count: usize,
    /// What the file lost.
    pub report: GplReport,
}

/// A palette ready to be written to a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GplExport {
    /// The proposed file name.
    pub file_name: String,
    /// The file text.
    pub text: String,
    /// Entries flattened onto white (criterion 55).
    pub flattened: usize,
}

impl Session {
    /// Imports the file `bytes` (named `file_name`) as a new, active user palette.
    ///
    /// # Errors
    /// The sentence the panel shows: the codec's refusal, or "Delete a palette first".
    pub fn import_gpl(
        &mut self,
        bytes: &[u8],
        file_name: &str,
        now_ms: u64,
    ) -> Result<GplImport, String> {
        if self.palettes.library.at_cap() {
            return Err(PaletteRefusal::Cap.to_string());
        }
        let read = read_gpl(bytes, file_name).map_err(|error| error.to_string())?;
        let id = self.new_record_id();
        let edit = self
            .palettes
            .library
            .import_palette(&id, &read, now_ms)
            .map_err(|refusal| refusal.to_string())?;
        self.queue_palette_edit(edit);
        Ok(GplImport {
            id,
            count: read.entries.len(),
            report: read.report,
        })
    }

    /// The `.gpl` file of the palette `id` (a user palette or "Basic").
    ///
    /// # Errors
    /// "The palette is empty", or "No such palette".
    pub fn export_gpl(&self, id: &str) -> Result<GplExport, String> {
        let palette = self
            .shown_palette(id)
            .ok_or_else(|| PaletteRefusal::Missing.to_string())?;
        if palette.entries.is_empty() {
            return Err("The palette is empty".to_owned());
        }
        let file = write_gpl(&palette.name, &palette.entries);
        Ok(GplExport {
            file_name: gpl_file_name(&palette.name),
            text: file.text,
            flattened: file.flattened,
        })
    }
}
