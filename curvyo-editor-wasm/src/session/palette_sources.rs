//! The palettes that are not in the library: the copies a project keeps of the palettes it used
//! and the palettes extensions provide (`specs/0022-color-management` criteria 68 to 75, ADR pbzb,
//! ADR r5pn). They are listed after the user palettes, read-only, usable for applying colours,
//! Copy and Export; **Add to my palettes** puts a project copy into the library.

use std::collections::BTreeMap;

use curvyo_document_core::ThreadLink;
use curvyo_extension_core::Extension;
use curvyo_ui_core::palette_provided::{ProvidedList, provided_from, provided_palettes};
use curvyo_ui_core::palette_record::{PaletteReadError, PaletteRecord};
use curvyo_ui_core::palette_store::{read_copy, write_store};
use curvyo_ui_core::palettes::{PaletteRefusal, ShownPalette};

use super::Session;
use super::colour_memory::ColourSide;

/// Where a palette that is not in the library comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Origin {
    /// The project's copy of a palette this computer lacks.
    Project,
    /// An enabled extension, by its name.
    Provided(&'static str),
}

/// One listed palette that is not in the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Extra {
    pub record: PaletteRecord,
    pub origin: Origin,
}

impl Extra {
    /// Why an edit of this palette is inert.
    pub(super) fn cause(&self) -> String {
        match self.origin {
            Origin::Project => "Only in this project".to_owned(),
            Origin::Provided(name) => format!("Provided by {name}"),
        }
    }

    fn shown(&self) -> ShownPalette {
        ShownPalette {
            id: self.record.id.clone(),
            name: self.record.name.clone(),
            entries: self.record.entries.clone(),
        }
    }
}

impl Session {
    /// Lists the palettes of `providers` instead of the compiled-in extensions' (a test double
    /// for the extension contract, criterion 76).
    pub fn set_palette_providers(&mut self, providers: &'static [&'static dyn Extension]) {
        self.palettes.providers = super::palettes::Providers(Some(providers));
    }

    fn provided_list(&self) -> Vec<ProvidedList> {
        match self.palettes.providers.0 {
            Some(list) => provided_from(list, &self.manufacturing.extensions),
            None => provided_palettes(&self.manufacturing.extensions),
        }
    }

    /// The copies the document holds as `(id, store text)`: what a save has written so far.
    #[must_use]
    pub fn document_palette_copies(&self) -> Vec<(String, String)> {
        self.document.project_palette_copies()
    }

    /// The project's copies by id: the file's, with what this session wants to write over them.
    fn project_copy_map(&self) -> BTreeMap<String, String> {
        let mut copies: BTreeMap<String, String> =
            self.document.project_palette_copies().into_iter().collect();
        copies.extend(self.palettes.copy_updates.clone());
        copies
    }

    /// The listed palettes that are not in the library, and how many project copies could not be
    /// read: the provided palettes of the enabled extensions first, then the project copies the
    /// library and the provided palettes do not have under their id (criterion 71).
    pub(super) fn extra_palettes(&self) -> (Vec<Extra>, usize) {
        let mut extras: Vec<Extra> = self
            .provided_list()
            .into_iter()
            .map(|listed| Extra {
                record: listed.record,
                origin: Origin::Provided(listed.extension_name),
            })
            .collect();
        let mut unreadable = 0;
        for (id, text) in self.project_copy_map() {
            if self.palettes.library.has(&id) || extras.iter().any(|e| e.record.id == id) {
                continue;
            }
            match read_copy(&id, &text) {
                Ok(record) => extras.push(Extra {
                    record,
                    origin: Origin::Project,
                }),
                Err(PaletteReadError::Damaged | PaletteReadError::Newer) => unreadable += 1,
            }
        }
        (extras, unreadable)
    }

    /// The palette `id` as the grid shows it: a user palette, a provided one or a project copy.
    pub(super) fn shown_palette(&self, id: &str) -> Option<ShownPalette> {
        self.palettes.library.palette(id).or_else(|| {
            self.extra_palettes()
                .0
                .into_iter()
                .find(|extra| extra.record.id == id)
                .map(|extra| extra.shown())
        })
    }

    /// The palette the maker looks at when it is not a user palette: the one chosen with
    /// [`Session::select_palette`], while it is still listed.
    pub(super) fn viewed_extra(&self) -> Option<Extra> {
        let id = self.palettes.viewed.as_deref()?;
        self.extra_palettes()
            .0
            .into_iter()
            .find(|extra| extra.record.id == id)
    }

    /// Chooses the listed palette `id` that is not in the library; nothing is stored.
    pub(super) fn view_extra(&mut self, id: &str) -> bool {
        let known = self.extra_palettes().0.iter().any(|e| e.record.id == id);
        if known {
            self.palettes.viewed = Some(id.to_owned());
        }
        known
    }

    /// The store text and `modified` of the palette `id` as the library or an extension holds it
    /// now; `None` when neither does.
    fn current_source(&self, id: &str) -> Option<(String, u64)> {
        if let Some(text) = self.palettes.library.text(id) {
            let modified = self.palettes.library.modified_of(id).unwrap_or(0);
            return Some((text, modified));
        }
        self.provided_list()
            .into_iter()
            .find(|listed| listed.record.id == id)
            .map(|listed| (write_store(&listed.record), 0))
    }

    /// Whether the project's copy `held` of `id` is older than `source` (ADR pbzb decision 3): a
    /// missing copy is, a damaged or newer one is left alone, a user palette is when its `modified`
    /// is newer, a provided one when its text differs.
    fn copy_is_stale(id: &str, held: Option<&String>, source: &(String, u64)) -> bool {
        let Some(held) = held else {
            return true;
        };
        match read_copy(id, held) {
            Ok(copy) => source.1 > copy.modified || (source.1 == 0 && *held != source.0),
            Err(_) => false,
        }
    }

    /// Applies entry `index` of the palette `palette_id` (criterion 10): an entry with a maker and
    /// a code writes its thread link with the colour (criterion 77). The project then uses that
    /// palette (criterion 68) and keeps a copy of it.
    pub fn apply_palette_entry(
        &mut self,
        side: ColourSide,
        palette_id: &str,
        index: usize,
    ) -> bool {
        let Some(entry) = self
            .shown_palette(palette_id)
            .and_then(|palette| palette.entries.into_iter().nth(index))
        else {
            return false;
        };
        let link = entry.maker.zip(entry.code).map(|(maker, code)| ThreadLink {
            maker,
            code,
            name: entry.name,
            palette: palette_id.to_owned(),
            rgb: entry.swatch.color,
        });
        let wrote = self.apply_swatch_linked(side, entry.swatch, link.as_ref());
        if wrote {
            self.note_palette_used(palette_id);
        }
        wrote
    }

    /// The project uses the palette `id`: its current text is to be written into the file unless
    /// the project holds that already.
    pub(super) fn note_palette_used(&mut self, id: &str) {
        let Some(source) = self.current_source(id) else {
            return;
        };
        let held = self.project_copy_map();
        if Self::copy_is_stale(id, held.get(id), &source) {
            self.palettes.copy_updates.insert(id.to_owned(), source.0);
        }
    }

    /// The copies to write now, judged against the register as the document holds it at this
    /// moment: a noted copy only where the file has none or an older one, and every stored copy
    /// the library or an extension now holds in a newer version (criterion 69, ADR pbzb amendment).
    pub(super) fn palette_copies_to_write(&self) -> BTreeMap<String, String> {
        let stored: BTreeMap<String, String> =
            self.document.project_palette_copies().into_iter().collect();
        let mut wanted = BTreeMap::new();
        for (id, text) in &self.palettes.copy_updates {
            // The text to write is the source's now, the noted one only while the source is gone.
            let source = self.current_source(id).unwrap_or_else(|| {
                (
                    text.clone(),
                    read_copy(id, text).map_or(0, |record| record.modified),
                )
            });
            if Self::copy_is_stale(id, stored.get(id), &source) {
                wanted.insert(id.clone(), source.0);
            }
        }
        for (id, text) in &stored {
            if let Some(source) = self.current_source(id)
                && Self::copy_is_stale(id, Some(text), &source)
            {
                wanted.insert(id.clone(), source.0);
            }
        }
        wanted
    }

    /// Add to my palettes (criterion 70): a project copy becomes a user palette with its id; a
    /// provided palette becomes a new one with a fresh id, as Copy does (ADR pbzb decision 3).
    /// Returns the new palette's id; [`Session::take_copy_beyond`] tells how many entries lay
    /// beyond 512.
    ///
    /// # Errors
    /// [`PaletteRefusal::Missing`], [`PaletteRefusal::Cap`], [`PaletteRefusal::Duplicate`].
    pub fn add_to_my_palettes(&mut self, id: &str, now_ms: u64) -> Result<String, PaletteRefusal> {
        let extra = self
            .extra_palettes()
            .0
            .into_iter()
            .find(|extra| extra.record.id == id)
            .ok_or(PaletteRefusal::Missing)?;
        let (new_id, (edit, beyond)) = match extra.origin {
            Origin::Project => (
                extra.record.id.clone(),
                self.palettes.library.add_foreign(&extra.shown(), now_ms)?,
            ),
            Origin::Provided(_) => {
                let fresh = self.new_record_id();
                let done = self
                    .palettes
                    .library
                    .copy_of(&extra.shown(), &fresh, now_ms)?;
                (fresh, done)
            }
        };
        self.palettes.copy_beyond = beyond;
        self.queue_palette_edit(edit);
        Ok(new_id)
    }

    /// How many entries the last Copy palette or Add to my palettes left beyond 512, once.
    pub fn take_copy_beyond(&mut self) -> usize {
        std::mem::take(&mut self.palettes.copy_beyond)
    }
}

impl Session {
    /// The threads the document uses, or only the selected objects when `selection_only`
    /// (criterion 81): per distinct (maker, code) the name and the number of objects, and the
    /// solid colours without a thread.
    #[must_use]
    pub fn thread_uses(&self, selection_only: bool) -> curvyo_document_core::ThreadUses {
        if selection_only {
            self.document.thread_uses(Some(self.selection.ids()))
        } else {
            self.document.thread_uses(None)
        }
    }
}
