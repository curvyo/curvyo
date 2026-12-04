//! A stitch font's glyphs, characters, ligatures and metrics as an outline font's
//! [`FontSpec`] (`specs/0160-embroidery` criterion 172, `adrs.md` EM64): one em is the font's
//! `leading`, scaled to at least 1000 units; glyph ids are the stitch font's.

use curvyo_text_core::{Face, StitchFontTables};

use crate::outline::{OutlineError, glyph_contours};
use crate::ttf::{FontSpec, GlyphSpec, Names};

/// The most units per em (EM64).
const MAX_UNITS_PER_EM: f64 = 16_384.0;

/// The font spec and what `licences.md` reports of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mapped {
    /// The outline font to write.
    pub spec: FontSpec,
    /// Glyphs that got no character and no ligature (positional forms, suffixed names).
    pub unmapped: usize,
    /// The largest rounding of an advance or kerning value, in font units.
    pub max_rounding: f64,
}

/// `unitsPerEm`: `leading × s` with `s` the smallest whole number giving at least 1000 units.
#[must_use]
pub fn units_per_em(leading: f64) -> u16 {
    let s = (1000.0 / leading).ceil().max(1.0);
    // invariant: clamped to 16..=16 384 before the cast.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let units = (leading * s).round().clamp(16.0, MAX_UNITS_PER_EM) as u16;
    units
}

/// `value` em rounded to font units of `units`, and the rounding.
fn rounded(value: f64, units: u16) -> (i32, f64) {
    let exact = value * f64::from(units);
    let round = exact.round();
    // invariant: font metrics stay far inside the i32 range; saturating otherwise.
    #[allow(clippy::cast_possible_truncation)]
    let whole = round.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
    (whole, (exact - round).abs())
}

/// The other case of `c` that the font's forced `letter_case` draws with `c`'s glyph.
fn other_case(c: char, letter_case: &str) -> Option<char> {
    let other: Vec<char> = match letter_case {
        "upper" => c.to_lowercase().collect(),
        "lower" => c.to_uppercase().collect(),
        _ => return None,
    };
    match (other.first().copied(), other.get(1)) {
        (Some(o), None) if o != c => Some(o),
        _ => None,
    }
}

/// Characters to glyphs, ligatures (components and glyph) and the count of unmapped glyphs.
type Mapping = (Vec<(char, u16)>, Vec<(Vec<u16>, u16)>, usize);

/// The `cmap` and ligatures of `tables`' glyph names; the space is glyph `space`.
fn mapping(tables: &StitchFontTables, space: u16) -> Mapping {
    let mut cmap: Vec<(char, u16)> = Vec::new();
    let ids = (1u16..).zip(&tables.glyphs);
    for (id, glyph) in ids.clone() {
        let mut chars = glyph.name.chars();
        if let (Some(c), None) = (chars.next(), chars.next())
            && !cmap.iter().any(|(m, _)| *m == c)
        {
            cmap.push((c, id));
        }
    }
    let own: Vec<(char, u16)> = cmap.clone();
    for (c, id) in own {
        if let Some(o) = other_case(c, &tables.letter_case)
            && !cmap.iter().any(|(m, _)| *m == o)
        {
            cmap.push((o, id));
        }
    }
    if !cmap.iter().any(|(c, _)| *c == ' ') {
        cmap.push((' ', space));
    }
    let glyph_of = |c: char| cmap.iter().find(|(m, _)| *m == c).map(|(_, g)| *g);
    let mut ligatures = Vec::new();
    let mut unmapped = 0;
    for (id, glyph) in ids {
        let count = glyph.name.chars().count();
        if count == 1 {
            continue;
        }
        let parts: Option<Vec<u16>> = glyph.name.chars().map(glyph_of).collect();
        match parts {
            Some(parts) if count > 1 && !glyph.name.contains('.') => ligatures.push((parts, id)),
            _ => unmapped += 1,
        }
    }
    cmap.sort_unstable();
    (cmap, ligatures, unmapped)
}

/// The outline font spec of the stitch font `face` with `tables`, named by `names`, dated
/// `time`.
///
/// # Errors
/// [`OutlineError::TooComplex`] when a glyph cannot be written.
pub fn font_spec(
    face: &Face,
    tables: &StitchFontTables,
    names: Names,
    time: i64,
) -> Result<Mapped, OutlineError> {
    let units = units_per_em(tables.units_per_em);
    let n = u16::try_from(tables.glyphs.len()).map_err(|_| OutlineError::TooComplex)?;
    let space = n.checked_add(1).ok_or(OutlineError::TooComplex)?;
    let mut max_rounding: f64 = 0.0;
    let mut advance = |em: f64| {
        let (whole, off) = rounded(em, units);
        max_rounding = max_rounding.max(off);
        u16::try_from(whole.max(0)).unwrap_or(u16::MAX)
    };
    let space_advance = advance(tables.space_advance);
    let mut glyphs = vec![GlyphSpec {
        contours: Vec::new(),
        advance: space_advance,
    }];
    for (id, glyph) in (1u32..).zip(&tables.glyphs) {
        glyphs.push(GlyphSpec {
            contours: glyph_contours(&face.outline(id).path, units)?,
            advance: advance(glyph.advance),
        });
    }
    glyphs.push(GlyphSpec {
        contours: Vec::new(),
        advance: space_advance,
    });
    let mut kerning = Vec::new();
    for &(a, b, em) in &tables.kerning {
        let (whole, off) = rounded(-em, units);
        max_rounding = max_rounding.max(off);
        let value = i16::try_from(whole).map_err(|_| OutlineError::TooComplex)?;
        let id = |g: u32| u16::try_from(g).map_err(|_| OutlineError::TooComplex);
        kerning.push((id(a)?, id(b)?, value));
    }
    let (cmap, ligatures, unmapped) = mapping(tables, space);
    let metrics = face.metrics();
    let unit = |em: f64| i16::try_from(rounded(em, units).0).unwrap_or(0);
    let x_height = face
        .outline(face.glyph_for('x'))
        .top()
        .filter(|_| face.glyph_for('x') != 0)
        .unwrap_or(0.0);
    Ok(Mapped {
        spec: FontSpec {
            units_per_em: units,
            glyphs,
            cmap,
            kerning,
            ligatures,
            line: (
                unit(metrics.ascender),
                unit(metrics.descender),
                unit(metrics.line_gap),
            ),
            heights: (unit(metrics.cap_height), unit(x_height)),
            names,
            time,
        },
        unmapped,
        max_rounding,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_per_em_is_a_whole_multiple_of_the_leading_from_1000() {
        assert_eq!(units_per_em(100.0), 1000);
        assert_eq!(units_per_em(300.0), 1200);
        assert_eq!(units_per_em(1100.0), 1100);
        assert_eq!(units_per_em(7.0), 1001);
    }
}
