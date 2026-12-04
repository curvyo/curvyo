//! The outline font's bytes (`specs/0160-embroidery` criterion 172, `adrs.md` EM64): `glyf`
//! outlines, metrics and mapping written with `write-fonts`; the naming, OS/2 and layout tables
//! are `ttf_tables`'s and `ttf_layout`'s.

use kurbo::BezPath;
use write_fonts::FontBuilder;
use write_fonts::tables::glyf::{Bbox, GlyfLocaBuilder, Glyph, SimpleGlyph};
use write_fonts::tables::head::Head;
use write_fonts::tables::hhea::Hhea;
use write_fonts::tables::hmtx::{Hmtx, LongMetric};
use write_fonts::tables::loca::LocaFormat;
use write_fonts::tables::maxp::Maxp;
use write_fonts::types::{FWord, Fixed, LongDateTime, UfWord};

use crate::outline::Contour;
use crate::ttf_layout::{cmap, gpos, gsub};
use crate::ttf_tables::{name, os2, post};

/// Seconds from 1904-01-01 (the `head` epoch) to 1970-01-01.
const EPOCH_1904: i64 = 2_082_844_800;

/// One glyph to write.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphSpec {
    /// Its contours in font units, y up.
    pub contours: Vec<Contour>,
    /// Its advance in font units.
    pub advance: u16,
}

/// The texts of the `name` table.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Names {
    /// ID 1: the family.
    pub family: String,
    /// ID 0: the credit (copyright line), empty for none.
    pub credit: String,
    /// ID 9: the author, empty for none.
    pub author: String,
    /// ID 10: the converter's marker and the source font's name.
    pub description: String,
    /// ID 13: the licence's name.
    pub licence: String,
    /// ID 14: the licence's address, empty for none.
    pub licence_url: String,
}

/// Everything the font file holds. Glyph 0 is `.notdef`; ids follow `glyphs`.
#[derive(Debug, Clone, PartialEq)]
pub struct FontSpec {
    /// Units per em.
    pub units_per_em: u16,
    /// The glyphs, `.notdef` first.
    pub glyphs: Vec<GlyphSpec>,
    /// Character to glyph id.
    pub cmap: Vec<(char, u16)>,
    /// Kerning `(first, second, x advance change)`, in font units.
    pub kerning: Vec<(u16, u16, i16)>,
    /// Ligatures: the component glyphs and the ligature glyph.
    pub ligatures: Vec<(Vec<u16>, u16)>,
    /// Ascender, descender (negative) and line gap, in font units.
    pub line: (i16, i16, i16),
    /// The cap height and x height, in font units.
    pub heights: (i16, i16),
    /// The `name` texts.
    pub names: Names,
    /// The upstream folder's commit time, Unix seconds: `head`'s dates.
    pub time: i64,
}

/// Why the font cannot be written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TtfError {
    /// A glyph or table broke a rule of the format.
    #[error("the outline font cannot be written: {0}")]
    Write(String),
}

fn write_error(error: impl std::fmt::Display) -> TtfError {
    TtfError::Write(error.to_string())
}

/// `contours` as a closed path of lines.
fn contour_path(contours: &[Contour]) -> BezPath {
    let mut path = BezPath::new();
    for contour in contours {
        for (k, &(x, y)) in contour.iter().enumerate() {
            let p = (f64::from(x), f64::from(y));
            if k == 0 {
                path.move_to(p);
            } else {
                path.line_to(p);
            }
        }
        path.close_path();
    }
    path
}

/// The `glyf` glyphs of `spec`.
fn glyphs(spec: &FontSpec) -> Result<Vec<Glyph>, TtfError> {
    spec.glyphs
        .iter()
        .map(|g| {
            if g.contours.is_empty() {
                Ok(Glyph::Empty)
            } else {
                SimpleGlyph::from_bezpath(&contour_path(&g.contours))
                    .map(Glyph::Simple)
                    .map_err(|e| TtfError::Write(format!("{e:?}")))
            }
        })
        .collect()
}

/// `maxp` version 1.0 for TrueType outlines without hinting.
fn maxp(glyphs: &[Glyph]) -> Result<Maxp, TtfError> {
    let simple = || {
        glyphs.iter().filter_map(|g| match g {
            Glyph::Simple(s) => Some(s),
            _ => None,
        })
    };
    let points = simple()
        .map(|s| {
            s.contours
                .iter()
                .map(write_fonts::tables::glyf::Contour::len)
                .sum::<usize>()
        })
        .max()
        .unwrap_or(0);
    let contours = simple().map(|s| s.contours.len()).max().unwrap_or(0);
    let count = |n: usize| u16::try_from(n).map_err(write_error);
    let mut maxp = Maxp::new(count(glyphs.len())?);
    maxp.max_points = Some(count(points)?);
    maxp.max_contours = Some(count(contours)?);
    maxp.max_composite_points = Some(0);
    maxp.max_composite_contours = Some(0);
    maxp.max_zones = Some(1);
    for field in [
        &mut maxp.max_twilight_points,
        &mut maxp.max_storage,
        &mut maxp.max_function_defs,
        &mut maxp.max_instruction_defs,
        &mut maxp.max_stack_elements,
        &mut maxp.max_size_of_instructions,
        &mut maxp.max_component_elements,
        &mut maxp.max_component_depth,
    ] {
        *field = Some(0);
    }
    Ok(maxp)
}

/// The font's box: the union of the glyph boxes.
fn font_box(glyphs: &[Glyph]) -> Bbox {
    glyphs
        .iter()
        .filter_map(Glyph::bbox)
        .reduce(Bbox::union)
        .unwrap_or_default()
}

fn head(spec: &FontSpec, bbox: Bbox, loca: LocaFormat) -> Head {
    let date = LongDateTime::new(spec.time + EPOCH_1904);
    Head {
        font_revision: Fixed::ONE,
        magic_number: 0x5F0F_3CF5,
        // Baseline at y = 0, left side bearing point at x = 0, integer ppem scaling.
        flags: write_fonts::tables::head::Flags::from_bits_truncate(0b1011),
        units_per_em: spec.units_per_em,
        created: date,
        modified: date,
        x_min: bbox.x_min,
        y_min: bbox.y_min,
        x_max: bbox.x_max,
        y_max: bbox.y_max,
        lowest_rec_ppem: 8,
        font_direction_hint: 2,
        index_to_loc_format: match loca {
            LocaFormat::Short => 0,
            LocaFormat::Long => 1,
        },
        ..Head::default()
    }
}

/// `hmtx` and `hhea` from the advances and boxes.
fn metrics(spec: &FontSpec, glyphs: &[Glyph]) -> Result<(Hmtx, Hhea), TtfError> {
    let mut long = Vec::with_capacity(glyphs.len());
    let (mut min_left, mut min_right, mut max_extent) = (i16::MAX, i16::MAX, i16::MIN);
    for (glyph, written) in glyphs.iter().zip(&spec.glyphs) {
        let left = glyph.bbox().map_or(0, |b| b.x_min);
        if let Some(b) = glyph.bbox() {
            let right = i32::from(written.advance) - i32::from(b.x_max);
            min_left = min_left.min(b.x_min);
            min_right = min_right.min(i16::try_from(right).map_err(write_error)?);
            max_extent = max_extent.max(b.x_max);
        }
        long.push(LongMetric::new(written.advance, left));
    }
    let none_drawn = |v: i16| if v == i16::MAX || v == i16::MIN { 0 } else { v };
    let hhea = Hhea {
        ascender: FWord::new(spec.line.0),
        descender: FWord::new(spec.line.1),
        line_gap: FWord::new(spec.line.2),
        advance_width_max: UfWord::new(spec.glyphs.iter().map(|g| g.advance).max().unwrap_or(0)),
        min_left_side_bearing: FWord::new(none_drawn(min_left)),
        min_right_side_bearing: FWord::new(none_drawn(min_right)),
        x_max_extent: FWord::new(none_drawn(max_extent)),
        caret_slope_rise: 1,
        number_of_h_metrics: u16::try_from(long.len()).map_err(write_error)?,
        ..Hhea::default()
    };
    Ok((Hmtx::new(long, Vec::new()), hhea))
}

/// Writes the font of `spec`.
///
/// # Errors
/// [`TtfError`] when a glyph or table cannot be written.
pub fn write_ttf(spec: &FontSpec) -> Result<Vec<u8>, TtfError> {
    let glyphs = glyphs(spec)?;
    let mut builder = GlyfLocaBuilder::new();
    for glyph in &glyphs {
        builder.add_glyph(glyph).map_err(write_error)?;
    }
    let (glyf, loca, loca_format) = builder.build();
    let bbox = font_box(&glyphs);
    let (hmtx, hhea) = metrics(spec, &glyphs)?;
    let maxp = maxp(&glyphs)?;
    let cmap = cmap(&spec.cmap)?;
    let head = head(spec, bbox, loca_format);
    let os2 = os2(spec, bbox);
    let name = name(&spec.names);
    let post = post();
    let mut font = FontBuilder::new();
    font.add_table(&head).map_err(write_error)?;
    font.add_table(&hhea).map_err(write_error)?;
    font.add_table(&maxp).map_err(write_error)?;
    font.add_table(&os2).map_err(write_error)?;
    font.add_table(&hmtx).map_err(write_error)?;
    font.add_table(&cmap).map_err(write_error)?;
    font.add_table(&loca).map_err(write_error)?;
    font.add_table(&glyf).map_err(write_error)?;
    font.add_table(&name).map_err(write_error)?;
    font.add_table(&post).map_err(write_error)?;
    if let Some(gpos) = gpos(&spec.kerning) {
        font.add_table(&gpos).map_err(write_error)?;
    }
    if let Some(gsub) = gsub(&spec.ligatures) {
        font.add_table(&gsub).map_err(write_error)?;
    }
    Ok(font.build())
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_text_core::{FaceStore, STITCH_OUTLINE_MARKER, font_info};

    fn spec() -> FontSpec {
        let square = vec![vec![(0, 0), (0, 700), (500, 700), (500, 0)]];
        FontSpec {
            units_per_em: 1000,
            glyphs: vec![
                GlyphSpec {
                    contours: Vec::new(),
                    advance: 250,
                },
                GlyphSpec {
                    contours: square.clone(),
                    advance: 600,
                },
                GlyphSpec {
                    contours: square,
                    advance: 600,
                },
            ],
            cmap: vec![('H', 1), ('I', 2)],
            kerning: vec![(1, 2, -60)],
            ligatures: vec![(vec![1, 2], 2)],
            line: (800, -200, 0),
            heights: (700, 500),
            names: Names {
                family: "Spike".to_owned(),
                credit: "By someone".to_owned(),
                author: "Someone".to_owned(),
                description: format!("{STITCH_OUTLINE_MARKER} Spike"),
                licence: "SIL Open Font License 1.1".to_owned(),
                licence_url: "https://openfontlicense.org".to_owned(),
            },
            time: 1_700_000_000,
        }
    }

    /// EM64: the written font loads through the text engine with its outlines, licence, credit,
    /// `fsType` 0 and the converter's marker; two writes are byte-identical.
    #[test]
    fn a_written_font_reads_back_through_the_text_engine() {
        let bytes = write_ttf(&spec()).unwrap();
        assert_eq!(bytes, write_ttf(&spec()).unwrap());
        let mut store = FaceStore::new();
        let key = store.add(bytes, 0).unwrap();
        let face = store.get(&key).unwrap();
        let info = font_info(face);
        assert_eq!(info.licence.as_deref(), Some("SIL Open Font License 1.1"));
        assert_eq!(info.copyright.as_deref(), Some("By someone"));
        assert_eq!(info.designer.as_deref(), Some("Someone"));
        assert_eq!(info.fs_type, Some(0));
        assert_eq!(info.glyphs, 3);
        assert!(info.curvyo_stitch_outline);
        assert_eq!(face.glyph_for('H'), 1);
        let outline = face.outline(1);
        let bbox = kurbo::Shape::bounding_box(&outline.path);
        assert!(
            (bbox.y0 + 0.7).abs() < 1e-9 && (bbox.x1 - 0.5).abs() < 1e-9,
            "{bbox:?}"
        );
        assert!((face.metrics().cap_height - 0.7).abs() < 1e-9);
    }
}
