//! The outline font's naming and global tables (`specs/0160-embroidery` `adrs.md` EM64): `name`
//! with the credit, author, marker and licence, `OS/2` version 4 with `fsType` 0, `post`
//! version 3.

use write_fonts::OffsetMarker;
use write_fonts::tables::glyf::Bbox;
use write_fonts::tables::name::{Name, NameRecord};
use write_fonts::tables::os2::{Os2, SelectionFlags};
use write_fonts::tables::post::Post;
use write_fonts::types::{FWord, Fixed, NameId, Tag, Version16Dot16};

use crate::ttf::{FontSpec, Names};

/// Windows, Unicode BMP, English (United States).
const WINDOWS: (u16, u16, u16) = (3, 1, 0x0409);

/// A PostScript name from `family`: its ASCII letters and digits, at most 63.
fn postscript_name(family: &str) -> String {
    let name: String = family
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(55)
        .collect();
    if name.is_empty() {
        "CurvyoStitch-Regular".to_owned()
    } else {
        format!("{name}-Regular")
    }
}

/// The `name` table of `names`; empty texts are left out.
pub fn name(names: &Names) -> Name {
    let records = [
        (0, names.credit.clone()),
        (1, names.family.clone()),
        (2, "Regular".to_owned()),
        (3, format!("Curvyo: {}", names.family)),
        (4, names.family.clone()),
        (5, "Version 1.000".to_owned()),
        (6, postscript_name(&names.family)),
        (9, names.author.clone()),
        (10, names.description.clone()),
        (13, names.licence.clone()),
        (14, names.licence_url.clone()),
    ];
    let mut name_record: Vec<NameRecord> = records
        .into_iter()
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(id, text)| {
            NameRecord::new(
                WINDOWS.0,
                WINDOWS.1,
                WINDOWS.2,
                NameId::new(id),
                OffsetMarker::new(text),
            )
        })
        .collect();
    name_record.sort();
    Name::new(name_record)
}

/// The mapped code points' smallest and largest, clamped to the BMP as OS/2 asks.
fn char_range(spec: &FontSpec) -> (u16, u16) {
    let bmp = |c: char| u16::try_from(u32::from(c)).unwrap_or(u16::MAX);
    let first = spec.cmap.iter().map(|(c, _)| bmp(*c)).min().unwrap_or(0);
    let last = spec.cmap.iter().map(|(c, _)| bmp(*c)).max().unwrap_or(0);
    (first, last)
}

/// `OS/2` version 4: installable (`fsType` 0), the typographic metrics in use.
pub fn os2(spec: &FontSpec, bbox: Bbox) -> Os2 {
    let advances: Vec<i32> = spec
        .glyphs
        .iter()
        .map(|g| i32::from(g.advance))
        .filter(|a| *a > 0)
        .collect();
    let average = advances
        .iter()
        .sum::<i32>()
        .checked_div(i32::try_from(advances.len()).unwrap_or(1))
        .unwrap_or(0);
    let (ascender, descender, line_gap) = spec.line;
    let (first, last) = char_range(spec);
    let em = i32::from(spec.units_per_em);
    let part = |n: i32| i16::try_from(em * n / 100).unwrap_or(0);
    let longest = spec
        .ligatures
        .iter()
        .map(|(c, _)| c.len())
        .max()
        .unwrap_or(0);
    let context = longest.max(if spec.kerning.is_empty() { 1 } else { 2 });
    Os2 {
        x_avg_char_width: i16::try_from(average).unwrap_or(0),
        us_weight_class: 400,
        us_width_class: 5,
        fs_type: 0,
        y_subscript_x_size: part(65),
        y_subscript_y_size: part(60),
        y_subscript_y_offset: part(7),
        y_superscript_x_size: part(65),
        y_superscript_y_size: part(60),
        y_superscript_y_offset: part(35),
        y_strikeout_size: part(5),
        y_strikeout_position: part(25),
        ach_vend_id: Tag::new(b"NONE"),
        fs_selection: SelectionFlags::REGULAR | SelectionFlags::USE_TYPO_METRICS,
        us_first_char_index: first,
        us_last_char_index: last,
        s_typo_ascender: ascender,
        s_typo_descender: descender,
        s_typo_line_gap: line_gap,
        us_win_ascent: u16::try_from(bbox.y_max.max(ascender)).unwrap_or(0),
        us_win_descent: u16::try_from(-(bbox.y_min.min(descender))).unwrap_or(0),
        ul_code_page_range_1: Some(1),
        ul_code_page_range_2: Some(0),
        sx_height: Some(spec.heights.1),
        s_cap_height: Some(spec.heights.0),
        us_default_char: Some(0),
        us_break_char: Some(32),
        us_max_context: Some(u16::try_from(context).unwrap_or(u16::MAX)),
        ..Os2::default()
    }
}

/// `post` version 3: no glyph names.
pub fn post() -> Post {
    Post {
        version: Version16Dot16::VERSION_3_0,
        italic_angle: Fixed::ZERO,
        underline_position: FWord::new(-100),
        underline_thickness: FWord::new(50),
        ..Post::default()
    }
}
