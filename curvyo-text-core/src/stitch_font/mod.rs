//! Ink/Stitch embroidery fonts read from a zip of the font's folder (`specs/0160-embroidery`
//! criteria 161 to 163, `adrs.md` EM56). At add only `font.json`, the licence file's presence
//! and the glyph index are read; each glyph of the left-to-right SVG is parsed on first use.
//!
//! Own code over Ink/Stitch's published folder format; no upstream code. The licence knowledge
//! is `curvyo-library-core`'s: this module hands out the raw `font_license` text and the licence
//! file's text (EM61, Frage 512 B).

mod archive;
mod glyph;
mod index;
mod meta;
mod shapes;
mod tables;
mod transform;

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

pub use archive::stitch_folder_zip;
pub use glyph::{StitchCommand, StitchElement, StitchElementKind, StitchGlyph};
pub use tables::{StitchFontTables, StitchGlyphEntry, stitch_font_tables};

use crate::outline::GlyphOutline;
use index::GlyphIndex;
use meta::Meta;

/// What Add font needs of an Ink/Stitch font, read without parsing a glyph.
#[derive(Debug, Clone, PartialEq)]
pub struct StitchFontInfo {
    /// `font.json`'s `name`: the family.
    pub name: String,
    /// `font.json`'s `font_license`, free text as upstream writes it; `None` when absent.
    pub licence: Option<String>,
    /// The folder's licence file's text, `None` when it has none.
    pub licence_file: Option<String>,
    /// The smallest scale the font is digitised for (1.0 = its own size).
    pub min_scale: f64,
    /// The largest scale.
    pub max_scale: f64,
    /// How many glyph layers the left-to-right SVG holds.
    pub glyphs: usize,
}

/// Why bytes are not an Ink/Stitch font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StitchFontError {
    /// Not a zip, or no `font.json` at its top or in one folder.
    #[error("the file is not an Ink/Stitch font")]
    NotStitchFont,
    /// `font.json` or the glyph SVG cannot be read, or the SVG holds no glyph.
    #[error("the Ink/Stitch font is damaged")]
    Damaged,
}

/// Whether `bytes` are a zip archive (the local file header's signature).
pub(crate) fn looks_like_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04")
}

/// Reads the add-time facts of the Ink/Stitch font zipped in `bytes`: an index scan of its SVG,
/// no glyph parsed (criterion 169's add budget).
///
/// # Errors
/// [`StitchFontError`] for bytes that hold no readable Ink/Stitch font.
pub fn stitch_font_info(bytes: &[u8]) -> Result<StitchFontInfo, StitchFontError> {
    let font = StitchFont::read(bytes)?;
    Ok(StitchFontInfo {
        name: font.meta.name.clone(),
        licence: font.meta.licence.clone(),
        licence_file: font.licence_file.clone(),
        min_scale: font.meta.min_scale,
        max_scale: font.meta.max_scale,
        glyphs: font.index.len(),
    })
}

/// One read Ink/Stitch font: its metadata, the glyph index into its SVG text and the glyphs
/// parsed so far. Glyph 0 is the missing glyph; the others follow the SVG's layer order.
pub(crate) struct StitchFont {
    meta: Meta,
    licence_file: Option<String>,
    index: GlyphIndex,
    by_char: BTreeMap<char, u32>,
    parsed: Vec<OnceLock<Arc<StitchGlyph>>>,
    outlines: Vec<OnceLock<Arc<GlyphOutline>>>,
}

impl std::fmt::Debug for StitchFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StitchFont")
            .field("name", &self.meta.name)
            .field("glyphs", &self.index.len())
            .finish_non_exhaustive()
    }
}

impl StitchFont {
    /// Reads the zip in `bytes`: metadata, licence presence and the glyph index.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, StitchFontError> {
        let folder = archive::read_folder(bytes)?;
        let meta = Meta::parse(&folder.font_json).ok_or(StitchFontError::Damaged)?;
        let index = GlyphIndex::scan(folder.svg).ok_or(StitchFontError::Damaged)?;
        if index.is_empty() || meta.leading <= 0.0 || meta.leading.is_nan() {
            return Err(StitchFontError::Damaged);
        }
        let mut by_char = BTreeMap::new();
        for (at, name) in index.names().enumerate() {
            let mut chars = name.chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                let id = u32::try_from(at + 1).map_err(|_| StitchFontError::Damaged)?;
                by_char.entry(c).or_insert(id);
            }
        }
        let count = index.len() + 1;
        Ok(Self {
            meta,
            licence_file: folder.licence_file,
            index,
            by_char,
            parsed: (0..count).map(|_| OnceLock::new()).collect(),
            outlines: (0..count).map(|_| OnceLock::new()).collect(),
        })
    }

    /// The design units per em: the font's leading, so one line is one em.
    pub(crate) const fn units_per_em(&self) -> f64 {
        self.meta.leading
    }

    /// Millimetres per design unit at the font's own size.
    pub(crate) fn mm_per_unit(&self) -> f64 {
        self.index.mm_per_unit()
    }

    /// The smallest and largest scale the font is digitised for.
    pub(crate) const fn scale_range(&self) -> (f64, f64) {
        (self.meta.min_scale, self.meta.max_scale)
    }

    /// The glyph `c` is drawn with, after the font's forced letter case; 0 when it has none.
    pub(crate) fn glyph_of(&self, c: char) -> u32 {
        let cased = match self.meta.letter_case.as_str() {
            "upper" => c.to_uppercase().next().unwrap_or(c),
            "lower" => c.to_lowercase().next().unwrap_or(c),
            _ => c,
        };
        self.by_char.get(&cased).copied().unwrap_or(0)
    }

    /// The characters with a glyph of their own, in code point order.
    pub(crate) fn chars(&self) -> impl Iterator<Item = char> + '_ {
        self.by_char.keys().copied()
    }

    /// The glyph layer's name of `glyph`.
    pub(crate) fn glyph_name(&self, glyph: u32) -> Option<&str> {
        let at = usize::try_from(glyph).ok()?.checked_sub(1)?;
        self.index.names().nth(at)
    }

    /// The licence as the font states it (`specs/0160-embroidery` criterion 161, Frage 512 B):
    /// its licence file's text, else `font.json`'s `font_license`; `None` when it states none.
    pub(crate) fn licence(&self) -> Option<&str> {
        self.licence_file
            .as_deref()
            .filter(|text| !text.trim().is_empty())
            .or(self.meta.licence.as_deref())
    }

    /// How many glyph layers the font has.
    pub(crate) fn glyph_count(&self) -> usize {
        self.index.len()
    }

    /// Glyph `glyph`'s elements in em units, parsed on first use; empty for glyph 0 or a glyph
    /// that cannot be read.
    pub(crate) fn glyph(&self, glyph: u32) -> Arc<StitchGlyph> {
        let Some(slot) = usize::try_from(glyph)
            .ok()
            .and_then(|at| self.parsed.get(at))
        else {
            return Arc::default();
        };
        slot.get_or_init(|| {
            let read = glyph
                .checked_sub(1)
                .and_then(|at| usize::try_from(at).ok())
                .and_then(|at| self.index.parse_glyph(at, self.meta.leading));
            Arc::new(read.unwrap_or_default())
        })
        .clone()
    }

    /// Glyph `glyph`'s drawn shapes in em units (criterion 162), built on first use.
    pub(crate) fn outline(&self, glyph: u32) -> Arc<GlyphOutline> {
        let Some(slot) = usize::try_from(glyph)
            .ok()
            .and_then(|at| self.outlines.get(at))
        else {
            return Arc::default();
        };
        slot.get_or_init(|| {
            let run_width = shapes::RUN_WIDTH_MM / (self.mm_per_unit() * self.meta.leading);
            Arc::new(shapes::glyph_shapes(&self.glyph(glyph), run_width))
        })
        .clone()
    }

    /// The advance of `glyph` in em units: `font.json`'s `horiz_adv_x` for its name, else its
    /// default, else the glyph's right edge; a missing glyph or a space advances by
    /// `horiz_adv_x_space`.
    pub(crate) fn advance(&self, glyph: u32) -> f64 {
        let units = match self.glyph_name(glyph) {
            Some(name) => self
                .meta
                .advances
                .get(name)
                .copied()
                .or(self.meta.default_advance)
                .unwrap_or_else(|| self.glyph(glyph).right_edge * self.meta.leading),
            None => self.meta.space_advance,
        };
        units / self.meta.leading
    }

    /// The kerning between `first` and `second` in em units, subtracted from the advance:
    /// `font.json`'s pair `"<first> <second>"`, else the older `"<first><second>"`.
    pub(crate) fn kerning(&self, first: u32, second: u32) -> f64 {
        let (Some(a), Some(b)) = (self.glyph_name(first), self.glyph_name(second)) else {
            return 0.0;
        };
        let pairs = &self.meta.kerning;
        let units = pairs
            .get(&format!("{a} {b}"))
            .or_else(|| pairs.get(&format!("{a}{b}")))
            .copied()
            .unwrap_or(0.0);
        units / self.meta.leading
    }
}

#[cfg(test)]
mod tests;
