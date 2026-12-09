//! What a session keeps for the project's colours between saves and merges into the file when it
//! writes (`specs/0022-color-management` criteria 59 to 63, 68 to 72, ADR pbzb and its amendment of
//! 2026-12-09): the history entries recorded since the last write and the palettes noted as used.

use curvyo_ui_core::colour_swatch::Swatch;

use super::Session;

impl Session {
    /// The project's history, newest first: the entries recorded here since the last write in front
    /// of the register as the document holds it now, repeats dropped, cut at 24, so the entries
    /// other members saved show too.
    #[must_use]
    pub fn project_colour_history(&self) -> Vec<String> {
        let mut list = self.palettes.pending_history.clone();
        for stored in self.document.project_colour_history() {
            if !list.contains(&stored) {
                list.push(stored);
            }
        }
        list.truncate(curvyo_document_core::MAX_PROJECT_HISTORY);
        list
    }

    /// Puts `swatch` first among the entries to write (criteria 59, 60): an equal entry moves. The
    /// document is not touched until a save, so no commit, op or undo step comes of it.
    pub(super) fn record_project_history(&mut self, swatch: Swatch) {
        let hex = swatch.hex();
        let pending = &mut self.palettes.pending_history;
        pending.retain(|held| *held != hex);
        pending.insert(0, hex);
        pending.truncate(curvyo_document_core::MAX_PROJECT_HISTORY);
    }

    /// Merges what was recorded and noted since the last write into the registers of the document,
    /// in reserved commits and only where something changes, then forgets it: before the document
    /// is packed. A copy is written only over an older one (ADR pbzb amendment, decision 2).
    pub(super) fn write_project_colours(&mut self) {
        if !self.palettes.pending_history.is_empty() {
            let merged = self.project_colour_history();
            self.document.set_project_colour_history(&merged);
            self.palettes.pending_history.clear();
        }
        let wanted = self.palette_copies_to_write();
        self.document.set_project_palette_copies(&wanted);
        self.palettes.copy_updates.clear();
    }
}
