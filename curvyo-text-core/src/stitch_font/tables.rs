//! What a converter needs to write an Ink/Stitch font as an outline font (`specs/0160-embroidery`
//! criterion 172, ADR 0100 decision 2): per glyph its layer name and advance, the kerning pairs
//! and the metadata, in the units the face draws with (one em is the font's `leading`).

use super::{StitchFont, StitchFontError};

/// One glyph of an Ink/Stitch font; glyph id `k` (from 1) is entry `k - 1`.
#[derive(Debug, Clone, PartialEq)]
pub struct StitchGlyphEntry {
    /// The glyph layer's name: one character, several (a ligature) or a suffixed name.
    pub name: String,
    /// Its advance in em.
    pub advance: f64,
}

/// An Ink/Stitch font's tables, read without parsing a glyph; outlines come from the face
/// ([`crate::Face::outline`]) by glyph id.
#[derive(Debug, Clone, PartialEq)]
pub struct StitchFontTables {
    /// `font.json`'s `name`.
    pub name: String,
    /// `font.json`'s `font_license` as written; `None` when absent.
    pub licence: Option<String>,
    /// Whether the folder has a licence file.
    pub has_licence_file: bool,
    /// `font.json`'s `keywords`.
    pub keywords: Vec<String>,
    /// The smallest and largest scale the font is digitised for.
    pub scale_range: (f64, f64),
    /// The design units per em: `font.json`'s `leading`.
    pub units_per_em: f64,
    /// Millimetres per em at the font's own size.
    pub mm_per_em: f64,
    /// `font.json`'s `letter_case` (`"upper"`, `"lower"` or empty).
    pub letter_case: String,
    /// The glyphs in layer order.
    pub glyphs: Vec<StitchGlyphEntry>,
    /// The space's advance in em.
    pub space_advance: f64,
    /// The kerning pairs `(first, second, em)` by glyph id, subtracted from the first's
    /// advance as the layout does; sorted, without zero values.
    pub kerning: Vec<(u32, u32, f64)>,
}

/// Reads the tables of the Ink/Stitch font zipped in `bytes`.
///
/// # Errors
/// [`StitchFontError`] for bytes that hold no readable Ink/Stitch font.
pub fn stitch_font_tables(bytes: &[u8]) -> Result<StitchFontTables, StitchFontError> {
    let font = StitchFont::read(bytes)?;
    let ids = |name: &str| -> Option<u32> {
        let at = font.index.names().position(|n| n == name)?;
        u32::try_from(at + 1).ok()
    };
    let glyphs = (1..=font.glyph_count())
        .filter_map(|k| u32::try_from(k).ok())
        .map(|id| StitchGlyphEntry {
            name: font.glyph_name(id).unwrap_or_default().to_owned(),
            advance: font.advance(id),
        })
        .collect();
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    for key in font.meta.kerning.keys() {
        if let Some((a, b)) = key.split_once(' ')
            && let (Some(a), Some(b)) = (ids(a), ids(b))
        {
            pairs.push((a, b));
        }
        // The older form without a space: every split into two glyph names.
        for (at, _) in key.char_indices().skip(1) {
            if let (Some(a), Some(b)) = (ids(&key[..at]), ids(&key[at..])) {
                pairs.push((a, b));
            }
        }
    }
    pairs.sort_unstable();
    pairs.dedup();
    let kerning = pairs
        .into_iter()
        .map(|(a, b)| (a, b, font.kerning(a, b)))
        .filter(|(_, _, k)| *k != 0.0)
        .collect();
    Ok(StitchFontTables {
        name: font.meta.name.clone(),
        licence: font.meta.licence.clone(),
        has_licence_file: font.licence_file.is_some(),
        keywords: font.meta.keywords.clone(),
        scale_range: font.scale_range(),
        units_per_em: font.units_per_em(),
        mm_per_em: font.mm_per_unit() * font.units_per_em(),
        letter_case: font.meta.letter_case.clone(),
        glyphs,
        space_advance: font.meta.space_advance / font.meta.leading,
        kerning,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// The test font's tables: four glyphs, I's own advance, the "L O" pair and the space.
    #[test]
    fn the_test_font_tables_follow_font_json() {
        let tables = stitch_font_tables(super::super::tests::FIXTURE).unwrap();
        assert_eq!(tables.name, "Curvyo Stitch Test");
        let names: Vec<&str> = tables.glyphs.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["H", "I", "L", "O"]);
        assert!((tables.glyphs[1].advance - 0.3).abs() < 1e-12);
        assert_eq!(tables.kerning, [(3, 4, 0.06)]);
        assert!((tables.space_advance - 0.25).abs() < 1e-12);
        assert_eq!(tables.letter_case, "upper");
        assert!(tables.has_licence_file);
    }
}
