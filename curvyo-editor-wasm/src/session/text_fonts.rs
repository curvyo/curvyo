//! Resolves a text's font reference to a face of the session (`specs/0074-text-objects` criteria
//! 16, 29, 30, 33; ADR 0001 §5): the listed faces with the engine's store of those handed in, the
//! ones still wanted, and the layout in the resolved face.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use curvyo_document_core::{FontKind, FontRef, TextOutline, TextSnapshot};
use curvyo_text_core::{FaceKey, FaceKind, FaceStore};
use curvyo_ui_core::{FaceMatch, FontBlock, ListedFace, lay_out, match_face};

/// The face a text whose face is missing is drawn in (criterion 29), and the first face of a new
/// text (criterion 14): the included sans, Regular.
pub(crate) const FALLBACK_FAMILY: &str = "Source Sans 3";
/// See [`FALLBACK_FAMILY`].
pub(crate) const FALLBACK_STYLE: &str = "Regular";
/// The face a single-line text whose face is missing is drawn in, stroke only
/// (`specs/0076-single-line-fonts` criterion 22).
pub(crate) const SINGLE_LINE_FALLBACK_FAMILY: &str = "EMS Readability";

/// One face as the host lists it: `(host id, family, style, index in the file, kind)`.
pub(crate) type ListedEntry = (String, String, String, u32, FontKind);

/// The document's kind of an engine face.
pub(crate) const fn font_kind(kind: FaceKind) -> FontKind {
    match kind {
        FaceKind::Outline => FontKind::Outline,
        FaceKind::SingleLine => FontKind::SingleLine,
        FaceKind::Stitch => FontKind::Stitch,
    }
}

/// An installed catalogue font's stitch zip as the font library records it
/// (`specs/0160-embroidery` EM66): the `.ttf`'s file hash, its family and style, and the host id
/// of the zip's listed Ink/Stitch face.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CatalogueStitch {
    pub(crate) ttf_hash: String,
    pub(crate) family: String,
    pub(crate) style: String,
    pub(crate) stitch_host_id: String,
}

/// The fonts of the session.
#[derive(Debug, Default)]
pub(crate) struct TextFonts {
    /// The installed catalogue fonts' stitch zips.
    catalogue: Vec<CatalogueStitch>,
    store: FaceStore,
    faces: Vec<ListedFace>,
    /// Folder files that are not readable fonts, for the block header (criterion 19).
    skipped: Vec<String>,
    /// Whether the host has delivered the system list (the header shows "Reading…" until then).
    system_read: bool,
    /// Bumped whenever the faces or the store change: the object cache lays out again.
    generation: u64,
    /// The listed faces a layout asked for that are not loaded, by their index in `faces`.
    wanted: RefCell<Vec<usize>>,
    /// The bytes of every font file handed in, by the hash of the file, for embedding the fonts a
    /// document uses (ADR 0047); shared with the parsed faces, never copied.
    files: BTreeMap<String, Arc<Vec<u8>>>,
}

impl TextFonts {
    /// What changes the layout of a text: compared by the object cache.
    pub(crate) const fn generation(&self) -> u64 {
        self.generation
    }

    /// Replaces the installed catalogue fonts' stitch zips.
    pub(crate) fn set_catalogue(&mut self, pairs: Vec<CatalogueStitch>) {
        if self.catalogue != pairs {
            self.catalogue = pairs;
            self.generation += 1;
        }
    }

    /// Whether host file `host_id` is the stitch zip of an installed catalogue font: it is the
    /// font's second file and is not listed as a family of its own (UX notes 28.5).
    pub(crate) fn is_catalogue_zip(&self, host_id: &str) -> bool {
        self.catalogue
            .iter()
            .any(|pair| pair.stitch_host_id == host_id)
    }

    /// Whether `face` is the outline face of an installed catalogue font: the Curvyo block's
    /// outline face of the zip's family and style carries the built-in Embroidery tag.
    pub(crate) fn is_catalogue_outline(&self, face: &ListedFace) -> bool {
        face.block == curvyo_ui_core::FontBlock::Curvyo
            && face.kind == FontKind::Outline
            && self.catalogue.iter().any(|pair| {
                curvyo_ui_core::family_key(&pair.family) == curvyo_ui_core::family_key(&face.family)
                    && pair.style.eq_ignore_ascii_case(&face.style)
            })
    }

    /// The Ink/Stitch face an outline text in `font` (drawn in `outline`) sews with
    /// (`specs/0160-embroidery` EM67): (1) the zip recorded for the `.ttf`'s file hash, else
    /// (2) only for a `.ttf` the converter made (its marker), the zip of the installed font of
    /// the same family and style, which serves a document that embedded an older `.ttf`. A
    /// maker's own font of the same name has neither, so it is never sewn with stitch data. The
    /// zip is asked for here, the first time an embroidery operation sews the text.
    pub(crate) fn catalogue_stitch_face(
        &self,
        font: &FontRef,
        outline: &curvyo_text_core::Face,
    ) -> Option<&curvyo_text_core::Face> {
        if font.kind != FontKind::Outline {
            return None;
        }
        let pair = self
            .catalogue
            .iter()
            .find(|pair| pair.ttf_hash == font.face_hash)
            .or_else(|| {
                curvyo_text_core::font_info(outline)
                    .curvyo_stitch_outline
                    .then(|| {
                        self.catalogue.iter().find(|pair| {
                            curvyo_ui_core::family_key(&pair.family)
                                == curvyo_ui_core::family_key(&font.family)
                                && pair.style.eq_ignore_ascii_case(&font.style)
                        })
                    })
                    .flatten()
            })?;
        let index = self.position(&pair.stitch_host_id, 0)?;
        let Some(key) = self.faces.get(index)?.key else {
            self.want(index);
            return None;
        };
        self.face(&key).filter(|f| f.kind() == FaceKind::Stitch)
    }

    /// The engine's loaded faces.
    pub(crate) const fn store(&self) -> &FaceStore {
        &self.store
    }

    /// The listed faces.
    pub(crate) fn faces(&self) -> &[ListedFace] {
        &self.faces
    }

    pub(crate) fn skipped(&self) -> &[String] {
        &self.skipped
    }

    pub(crate) const fn system_read(&self) -> bool {
        self.system_read
    }

    /// Replaces the faces of `block` (a fresh listing of the folder or the system), keeping the
    /// keys of faces already loaded.
    pub(crate) fn set_block(
        &mut self,
        block: FontBlock,
        listed: Vec<ListedEntry>,
        skipped: Vec<String>,
    ) {
        let old: Vec<ListedFace> = self
            .faces
            .iter()
            .filter(|f| f.block == block)
            .cloned()
            .collect();
        let same = old.len() == listed.len()
            && old
                .iter()
                .zip(&listed)
                .all(|(face, (host_id, family, style, index, kind))| {
                    face.host_id == *host_id
                        && face.family == *family
                        && face.style == *style
                        && face.index == *index
                        && face.kind == *kind
                });
        // A listing that changes nothing changes no index and lays nothing out again.
        if same && (block != FontBlock::Curvyo || self.skipped == skipped) {
            if block == FontBlock::System {
                self.system_read = true;
            }
            return;
        }
        self.faces.retain(|face| face.block != block);
        for (host_id, family, style, index, kind) in listed {
            let key = old
                .iter()
                .find(|f| f.host_id == host_id && f.index == index)
                .and_then(|f| f.key);
            self.faces.push(ListedFace {
                block,
                family,
                style,
                host_id,
                index,
                key,
                kind,
            });
        }
        // The blocks stay in their order (Curvyo, Included, This computer), so a fresh listing of
        // one block moves no face of another.
        self.faces.sort_by_key(|face| face.block);
        if block == FontBlock::Curvyo {
            self.skipped = skipped;
        }
        if block == FontBlock::System {
            self.system_read = true;
        }
        self.wanted.borrow_mut().clear();
        self.generation += 1;
    }

    /// Hands in the bytes of a listed file: every listed face of that file is parsed and keyed.
    /// Returns false when no face of it could be read (it then stays unloaded; a hostile file
    /// never panics, criterion 32).
    pub(crate) fn add_file(&mut self, host_id: &str, bytes: &[u8]) -> bool {
        let mut any = false;
        let shared = Arc::new(bytes.to_vec());
        for face in self.faces.iter_mut().filter(|f| f.host_id == host_id) {
            if let Ok(key) = self.store.add_shared(Arc::clone(&shared), face.index) {
                self.files
                    .entry(key.hash.to_hex())
                    .or_insert_with(|| Arc::clone(&shared));
                face.key = Some(key);
                // The engine knows the kind from the bytes; a listing that guessed wrong is
                // corrected, so matching compares the real kinds.
                if let Some(read) = self.store.get(&key) {
                    face.kind = font_kind(read.kind());
                }
                any = true;
            }
        }
        self.wanted.borrow_mut().clear();
        self.generation += 1;
        any
    }

    /// Whether a face of the same family, style and kind is listed in the Curvyo folder, the
    /// included fonts or on this computer (ADR 0047 decision 5).
    pub(crate) fn is_installed(&self, face: &ListedFace) -> bool {
        let key = curvyo_ui_core::family_key(&face.family);
        self.faces.iter().any(|other| {
            other.block != FontBlock::Document
                && other.kind == face.kind
                && curvyo_ui_core::family_key(&other.family) == key
                && other.style.eq_ignore_ascii_case(&face.style)
        })
    }

    /// The bytes of the font file with the hash `hash` (64 hex digits), when it was handed in.
    pub(crate) fn file_bytes(&self, hash: &str) -> Option<Arc<Vec<u8>>> {
        self.files.get(hash).cloned()
    }

    /// Whether a face of the document block of host id `host_id` is not parsed yet.
    pub(crate) fn needs_file(&self, host_id: &str) -> bool {
        self.faces
            .iter()
            .any(|face| face.host_id == host_id && face.key.is_none())
    }

    /// The host ids of the files a layout asked for and that are not loaded, each once.
    pub(crate) fn wanted_files(&self) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        for &index in self.wanted.borrow().iter() {
            if let Some(face) = self.faces.get(index)
                && face.key.is_none()
                && !files.contains(&face.host_id)
            {
                files.push(face.host_id.clone());
            }
        }
        files
    }

    fn want(&self, index: usize) {
        let mut wanted = self.wanted.borrow_mut();
        if !wanted.contains(&index) {
            wanted.push(index);
        }
    }

    /// How `font` resolves now (criteria 29, 30); asks for the face's bytes when it is listed but
    /// not loaded.
    pub(crate) fn resolve(&self, font: &FontRef) -> FaceMatch {
        let found = match_face(font, &self.faces);
        if let FaceMatch::NeedsLoad(index) = found {
            self.want(index);
        }
        found
    }

    /// The included sans Regular (also for a text in an Ink/Stitch font), or EMS Readability for a
    /// single-line text, as a font reference once it is loaded.
    pub(crate) fn fallback(&self, kind: FontKind) -> Option<(FaceKey, FontRef)> {
        let family = match kind {
            // No stitch font ships (Frage 513 B): a missing one is drawn in the included sans
            // and sews by the operation's kind (`specs/0160-embroidery` EM60 (c)).
            FontKind::Outline | FontKind::Stitch => FALLBACK_FAMILY,
            FontKind::SingleLine => SINGLE_LINE_FALLBACK_FAMILY,
        };
        let index = self.faces.iter().position(|face| {
            face.block == FontBlock::Included
                && face.family == family
                && face.style == FALLBACK_STYLE
        })?;
        let font = self.font_of(index);
        if font.is_none() {
            self.want(index);
        }
        Some((self.faces[index].key?, font?))
    }

    /// The listed face of file `host_id` at `face_index` in it: a pick names the face, not a
    /// position that a fresh listing can move.
    pub(crate) fn position(&self, host_id: &str, face_index: u32) -> Option<usize> {
        self.faces
            .iter()
            .position(|face| face.host_id == host_id && face.index == face_index)
    }

    /// The font reference of the listed face `index`, once loaded (a pick in the Fonts tab).
    pub(crate) fn font_of(&self, index: usize) -> Option<FontRef> {
        let face = self.faces.get(index)?;
        let key = face.key?;
        Some(FontRef {
            family: face.family.clone(),
            style: face.style.clone(),
            face_hash: key.hash.to_hex(),
            face_index: key.index,
            kind: face.kind,
        })
    }

    /// Asks for the bytes of the listed face `index` (a pick of a face not loaded yet).
    pub(crate) fn request(&self, index: usize) {
        if self.faces.get(index).is_some_and(|face| face.key.is_none()) {
            self.want(index);
        }
    }

    /// The face's engine data for `key`.
    pub(crate) fn face(&self, key: &FaceKey) -> Option<&curvyo_text_core::Face> {
        self.store.get(key).map(AsRef::as_ref)
    }

    /// `text` laid out: in its face, or, when that is missing, in the included sans (EMS
    /// Readability for a single-line text) and marked as a substitute; `None` while a face it
    /// needs is loading.
    pub(crate) fn lay_out(&self, text: &TextSnapshot) -> Option<TextOutline> {
        match self.resolve(&text.font) {
            FaceMatch::Face(key) => lay_out(text, self.face(&key)?, false),
            FaceMatch::NeedsLoad(_) => None,
            FaceMatch::Missing => {
                let (key, _) = self.fallback(text.font.kind)?;
                lay_out(text, self.face(&key)?, true)
            }
        }
    }

    /// Whether `font` resolves to no listed face (the text is drawn with the substitute and
    /// marked, criterion 29).
    pub(crate) fn is_missing(&self, font: &FontRef) -> bool {
        match_face(font, &self.faces) == FaceMatch::Missing
    }
}
