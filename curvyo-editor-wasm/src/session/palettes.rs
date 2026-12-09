//! The colour block's palettes and the host queue of palette and history writes in a session
//! (`specs/0022-color-management` criteria 5 to 8, 10, 14 to 19, 23, 41 to 55, ADR 54aq decisions 6 to 9, ADR 1v1w).
//!
//! The rules live in `curvyo_ui_core::{palettes, colour_history, palette_record}`; this is the glue
//! to the style scope, the document and the host's write queue. Palette edits and the history
//! are outside the document: no undo step, never dirty. "Old" is session state, captured when
//! the style scope changes to a different set of objects.

use std::collections::HashSet;

use curvyo_document_core::{LibraryKind, NodeId};
use curvyo_laser_core::LibraryWrite;
use curvyo_ui_core::colour_history::ColourHistory;
use curvyo_ui_core::colour_swatch::Swatch;
use curvyo_ui_core::library_text as texts;
use curvyo_ui_core::palette_record::PaletteEntry;
use curvyo_ui_core::palette_store::{migrate, store_id};
use curvyo_ui_core::palettes::{PaletteEdit, PaletteLibrary, PaletteRefusal};

use super::Session;
use super::colour_memory::{ColourSide, Column, uniform};

/// What waits for the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Pending {
    Record(LibraryWrite),
    Choice(String),
    History(Swatch),
    /// The migration of the format 1 records is done: write the marker.
    Marker,
}

/// What a pick into the palette did (`specs/0022-color-management` R4, criterion 57).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PalettePick {
    /// The colour was added; `false`: it was in the palette already.
    pub added: bool,
    /// The entry now current: the new one, or the one that already held the colour.
    pub index: usize,
}

/// The extensions whose palettes are listed instead of the compiled-in ones.
#[derive(Clone, Copy, Default)]
pub(super) struct Providers(
    pub(super) Option<&'static [&'static dyn curvyo_extension_core::Extension]>,
);

impl std::fmt::Debug for Providers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Providers({})", self.0.map_or(0, <[_]>::len))
    }
}

/// The colour block's state of a session.
#[derive(Debug, Default)]
pub(in crate::session) struct PaletteState {
    pub(super) library: PaletteLibrary,
    pub(super) history: ColourHistory,
    pub(super) outbox: Vec<Pending>,
    /// Format 1 records the migration of this run could not read; the mark keeps them for the run.
    pub(super) legacy_unreadable: usize,
    /// What the last pick into the palette did, until the host takes it.
    pub(super) pick: Option<PalettePick>,
    /// The project history entries recorded since the last write, newest first; merged into the
    /// register of the document when it is written (ADR pbzb amendment).
    pub(super) pending_history: Vec<String>,
    /// The palette copies this session wants in the file at the next save (ADR pbzb decision 3).
    pub(super) copy_updates: std::collections::BTreeMap<String, String>,
    /// The listed palette that is not in the library the maker looks at (criteria 70, 73).
    pub(super) viewed: Option<String>,
    /// The extensions whose palettes are listed instead of the compiled-in ones (tests).
    pub(super) providers: Providers,
    /// How many entries the last Copy or Add to my palettes left beyond 512 (criterion 74).
    pub(super) copy_beyond: usize,
    /// The thread links in effect when the old colours were captured, by object, per paint.
    pub(super) old_links: [std::collections::HashMap<NodeId, curvyo_document_core::ThreadLink>; 2],
    /// The objects the old colours were captured for.
    pub(super) old_scope: HashSet<NodeId>,
    /// The old colours of the stroke and the fill.
    pub(super) old: [Column; 2],
}

impl Session {
    pub(super) fn queue_palette_edit(&mut self, edit: PaletteEdit) {
        let state = &mut self.palettes;
        state
            .outbox
            .extend(edit.writes.into_iter().map(Pending::Record));
        state.outbox.extend(edit.choice.map(Pending::Choice));
        state.viewed = None;
    }

    /// Reads the host's palettes: the store files `(<id>.gpl, text)`, the format 1 records
    /// `(<id>.json, text)`, whether the migration marker exists and the choice file's text (`None`
    /// for no file). Without the marker every readable format 1 record becomes a store file once
    /// (ADR 1v1w decision 8); the lists are read again whenever a tab is shown (ADR 54aq decision 9).
    pub fn load_palettes(
        &mut self,
        files: &[(String, String)],
        legacy: &[(String, String)],
        migrated: bool,
        choice: Option<&str>,
    ) {
        let mut all = files.to_vec();
        if !migrated {
            let existing: HashSet<String> = files
                .iter()
                .filter_map(|(name, _)| store_id(name).map(str::to_owned))
                .collect();
            let migration = migrate(legacy, &existing);
            self.palettes.legacy_unreadable = migration.unreadable;
            for write in migration.writes {
                if let LibraryWrite::Write { id, text } = &write {
                    all.push((format!("{id}.gpl"), text.clone()));
                }
                self.palettes.outbox.push(Pending::Record(write));
            }
            self.palettes.outbox.push(Pending::Marker);
        }
        self.palettes.library = PaletteLibrary::load(&all, self.palettes.legacy_unreadable, choice);
    }

    /// Reads the host's colour history text (`None` for no file).
    pub fn load_colour_history(&mut self, stored: Option<&str>) {
        self.palettes.history.reload(stored);
    }

    /// The text to write after the host read `stored` (read, put first, write): the stored list
    /// with every entry not yet saved and `swatch` first; `None` for a newer file.
    #[must_use]
    pub fn merge_colour_history(&self, stored: Option<&str>, swatch: Swatch) -> Option<String> {
        self.palettes.history.merged_text(stored, swatch)
    }

    /// The host wrote what [`Session::merge_colour_history`] made: no entry is unsaved any more.
    pub fn colour_history_saved(&mut self) {
        self.palettes.history.mark_saved();
    }

    /// The store texts of every user palette, for the first sync.
    pub(super) fn palettes_texts(&self) -> Vec<(String, String)> {
        self.palettes.library.texts()
    }

    pub(super) fn palettes_text(&self, id: &str) -> Option<String> {
        self.palettes.library.text(id)
    }

    pub(super) fn palettes_name(&self, id: &str) -> Option<String> {
        self.palettes.library.name_of(id)
    }

    /// The store text of the palette `id` (tests and the group's list).
    #[must_use]
    pub fn palette_store_text(&self, id: &str) -> Option<String> {
        self.palettes.library.text(id)
    }

    /// The names of every user palette, in list order (tests).
    #[must_use]
    pub fn palette_store_names(&self) -> Vec<String> {
        self.palettes
            .library
            .texts()
            .iter()
            .filter_map(|(id, _)| self.palettes.library.name_of(id))
            .collect()
    }

    /// The winner of a merge becomes the palette `id`, with the exact text that travelled.
    pub(super) fn palette_arrived_text(&mut self, id: &str, text: &str) {
        if self.palettes.library.put_text(id, text) {
            self.library.applied = true;
            self.palettes
                .outbox
                .push(Pending::Record(LibraryWrite::Write {
                    id: id.to_owned(),
                    text: text.to_owned(),
                }));
        }
    }

    /// The losing version of a palette becomes a palette beside it (criterion 65, ADR 09q8 decision
    /// 4); a notice names it.
    pub(super) fn palette_conflict(&mut self, id: &str, loser: &str) {
        self.library.applied = true;
        let fresh = self.new_record_id();
        let now = (self.history_clock())().as_secs().saturating_mul(1000);
        let notice = match self
            .palettes
            .library
            .add_conflict_copy(id, &fresh, loser, now)
        {
            Some((edit, original)) => {
                self.queue_palette_edit(edit);
                texts::palette_conflict_notice(&original)
            }
            None => texts::CONFLICT_UNNAMED_NOTICE.to_owned(),
        };
        self.library.notices.push_back(notice);
    }

    /// A palette deleted on another device (criterion 67, ADR 09q8 decision 5): removed here only
    /// when the local text is the entry's last text, else it was edited here since, stays and is
    /// written back to the stream, so it returns on every device.
    pub(super) fn palette_removed(
        &mut self,
        group: &mut crate::device_group_glue::DeviceGroupGlue,
        id: &str,
        previous: Option<&str>,
    ) {
        let Some(local) = self.palettes.library.text(id) else {
            return;
        };
        // Removed only when the local text is the entry's last text; with no known last text the
        // palette stays (ADR 09q8 decision 5).
        if previous != Some(local.as_str()) {
            group.library_set(LibraryKind::Palette, id, &local);
            return;
        }
        let name = self.palettes.library.name_of(id);
        if let Some(edit) = self.palettes.library.remove_synced(id) {
            self.queue_palette_edit(edit);
            self.library.applied = true;
            self.library.notices.push_back(match name {
                Some(name) => texts::deleted_notice(&name),
                None => texts::DELETED_UNNAMED_NOTICE.to_owned(),
            });
        }
    }

    /// The host writes made since the last call.
    pub fn take_palette_outbox(&mut self) -> Vec<PaletteWrite> {
        std::mem::take(&mut self.palettes.outbox)
            .into_iter()
            .map(|pending| match pending {
                Pending::Record(LibraryWrite::Write { id, text }) => {
                    // Tapped for the device group's list (ADR 09q8 decision 2).
                    self.library.tap_write(LibraryKind::Palette, &id, &text);
                    PaletteWrite::Write { id, text }
                }
                Pending::Record(LibraryWrite::Remove { id }) => {
                    self.library.tap_remove(LibraryKind::Palette, &id);
                    PaletteWrite::Remove { id }
                }
                Pending::Choice(text) => PaletteWrite::Choice { text },
                Pending::History(swatch) => PaletteWrite::History { swatch },
                Pending::Marker => PaletteWrite::Marker,
            })
            .collect()
    }

    // ------------------------------------------------------------------ palettes

    /// Makes `id` the active palette (criterion 13), stored at once.
    pub fn select_palette(&mut self, id: &str) -> bool {
        if !self.palettes.library.has(id) {
            return self.view_extra(id);
        }
        match self.palettes.library.select(id) {
            Some(edit) => {
                self.queue_palette_edit(edit);
                true
            }
            None => false,
        }
    }

    /// New palette (criterion 15): the id of the new palette, or the refusal.
    ///
    /// # Errors
    /// [`PaletteRefusal::Cap`].
    pub fn new_palette(&mut self, now_ms: u64) -> Result<String, PaletteRefusal> {
        let id = self.new_record_id();
        let edit = self.palettes.library.new_palette(&id, now_ms)?;
        self.queue_palette_edit(edit);
        Ok(id)
    }

    /// Copy palette (criterion 12): the id of the copy, or the refusal.
    ///
    /// # Errors
    /// [`PaletteRefusal`].
    pub fn copy_palette(&mut self, source: &str, now_ms: u64) -> Result<String, PaletteRefusal> {
        let from = self.shown_palette(source).ok_or(PaletteRefusal::Missing)?;
        let id = self.new_record_id();
        let (edit, beyond) = self.palettes.library.copy_of(&from, &id, now_ms)?;
        self.palettes.copy_beyond = beyond;
        self.queue_palette_edit(edit);
        Ok(id)
    }

    /// Rename palette (criterion 15): `Ok(None)` renamed, `Ok(Some(message))` the inline message
    /// of the refused name.
    ///
    /// # Errors
    /// [`PaletteRefusal`] for "Basic" or a palette that is not there.
    pub fn rename_palette(
        &mut self,
        id: &str,
        typed: &str,
        now_ms: u64,
    ) -> Result<Option<String>, PaletteRefusal> {
        match self.palettes.library.rename(id, typed, now_ms)? {
            Ok(edit) => {
                self.queue_palette_edit(edit);
                Ok(None)
            }
            Err(refusal) => Ok(Some(refusal.to_string())),
        }
    }

    /// Delete palette (criterion 16), after the host's two presses.
    ///
    /// # Errors
    /// [`PaletteRefusal`].
    pub fn delete_palette(&mut self, id: &str) -> Result<(), PaletteRefusal> {
        let edit = self.palettes.library.delete(id)?;
        self.queue_palette_edit(edit);
        Ok(())
    }

    /// Add current color (criterion 17): appends the colour of `side` to the active palette.
    ///
    /// # Errors
    /// [`PaletteRefusal`]; a mixed or missing colour is [`PaletteRefusal::NoEntry`].
    pub fn add_current_colour(
        &mut self,
        side: ColourSide,
        now_ms: u64,
    ) -> Result<(), PaletteRefusal> {
        let column = self.colour_column(side);
        let swatch = uniform(&column).ok_or(PaletteRefusal::NoEntry)?;
        if self.viewed_extra().is_some() {
            return Err(PaletteRefusal::Missing);
        }
        let active = self
            .palettes
            .library
            .active_id()
            .ok_or(PaletteRefusal::NoPalette)?
            .to_owned();
        let edit = self
            .palettes
            .library
            .add_entry(&active, PaletteEntry::plain(swatch), now_ms)?;
        self.queue_palette_edit(edit);
        Ok(())
    }

    /// Remove entry (criterion 18), after the host's two presses.
    ///
    /// # Errors
    /// [`PaletteRefusal`].
    pub fn remove_palette_entry(
        &mut self,
        id: &str,
        index: usize,
        now_ms: u64,
    ) -> Result<(), PaletteRefusal> {
        let edit = self.palettes.library.remove_entry(id, index, now_ms)?;
        self.queue_palette_edit(edit);
        Ok(())
    }

    /// Moves an entry (criterion 18): one drop or one Alt+arrow.
    ///
    /// # Errors
    /// [`PaletteRefusal`].
    pub fn move_palette_entry(
        &mut self,
        id: &str,
        from: usize,
        to: usize,
        now_ms: u64,
    ) -> Result<(), PaletteRefusal> {
        let edit = self.palettes.library.move_entry(id, from, to, now_ms)?;
        self.queue_palette_edit(edit);
        Ok(())
    }

    /// Sets or clears the name of an entry (criterion 47).
    ///
    /// # Errors
    /// [`PaletteRefusal`].
    pub fn set_palette_entry_name(
        &mut self,
        id: &str,
        index: usize,
        typed: Option<&str>,
        now_ms: u64,
    ) -> Result<(), PaletteRefusal> {
        let edit = self
            .palettes
            .library
            .set_entry_name(id, index, typed, now_ms)?;
        self.queue_palette_edit(edit);
        Ok(())
    }

    /// Pick color into palette (criterion 57): `swatch`, alpha included, becomes the last entry of
    /// the active palette; a colour already in it adds nothing. No object, history or undo stack
    /// changes. `true` when an entry was added.
    pub(super) fn pick_into_palette(&mut self, swatch: Swatch) -> bool {
        if self.viewed_extra().is_some() {
            return false;
        }
        let Some(active) = self.palettes.library.active_id().map(str::to_owned) else {
            return false;
        };
        let entry = PaletteEntry::plain(swatch);
        let now = (self.history_clock())().as_secs().saturating_mul(1000);
        match self.palettes.library.add_refusal(&active, &entry) {
            Some(PaletteRefusal::Duplicate) => {
                let index = self
                    .palettes
                    .library
                    .palette(&active)
                    .and_then(|p| p.entries.iter().position(|held| held.same_as(&entry)))
                    .unwrap_or(0);
                self.palettes.pick = Some(PalettePick {
                    added: false,
                    index,
                });
                self.set_pick_announcement("Already in the palette".to_owned());
                false
            }
            Some(_) => false,
            None => {
                let Ok(edit) = self.palettes.library.add_entry(&active, entry, now) else {
                    return false;
                };
                self.queue_palette_edit(edit);
                let (index, name) = self
                    .palettes
                    .library
                    .palette(&active)
                    .map(|p| (p.entries.len().saturating_sub(1), p.name))
                    .unwrap_or_default();
                self.palettes.pick = Some(PalettePick { added: true, index });
                self.set_pick_announcement(format!("Added {} to {name}.", swatch.hex()));
                true
            }
        }
    }

    /// What the last pick into the palette did, once.
    pub fn take_palette_pick(&mut self) -> Option<PalettePick> {
        self.palettes.pick.take()
    }

    /// The history, newest first (tests and the view).
    #[must_use]
    pub fn colour_history(&self) -> Vec<Swatch> {
        self.palettes.history.entries().to_vec()
    }
}

/// One thing the host does for the colour block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteWrite {
    /// Replace the palette record `id` with `text`.
    Write {
        /// The record id.
        id: String,
        /// The record text.
        text: String,
    },
    /// Remove the palette record `id`.
    Remove {
        /// The record id.
        id: String,
    },
    /// Replace `palette-choice.json` with `text`.
    Choice {
        /// The file text.
        text: String,
    },
    /// Write the migration marker (`palettes/store.json`), after the store files.
    Marker,
    /// Read `colour-history.json`, put `swatch` first, write it back
    /// ([`Session::merge_colour_history`]).
    History {
        /// The entry.
        swatch: Swatch,
    },
}
