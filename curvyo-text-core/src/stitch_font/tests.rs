//! The reader against the test font fixture (`specs/0160-embroidery` criteria 161 to 163): a
//! CC0 font in the Ink/Stitch folder format with a satin, a fill, two runs, a kerning pair, a
//! size range, start and end commands and user units that are not millimetres.

#![allow(clippy::unwrap_used)]

use kurbo::{Point, Shape};

use super::*;
use crate::{FaceKind, FaceStore};
use curvyo_document_core::zip_entry::folder_zip;

pub(crate) const FIXTURE: &[u8] =
    include_bytes!("../../tests/fixtures/stitch_font/curvyo_stitch_test.zip");

fn font() -> StitchFont {
    StitchFont::read(FIXTURE).unwrap()
}

#[test]
fn the_add_time_facts_come_from_font_json_and_the_folder() {
    let info = stitch_font_info(FIXTURE).unwrap();
    assert_eq!(info.name, "Curvyo Stitch Test");
    assert_eq!(info.licence.as_deref(), Some("Public Domain"));
    assert!(
        info.licence_file
            .as_deref()
            .is_some_and(|text| text.starts_with("Curvyo Stitch Test (an embroidery test font"))
    );
    assert_eq!((info.min_scale, info.max_scale), (0.75, 1.5));
    assert_eq!(info.glyphs, 4);
}

#[test]
fn bytes_that_are_no_ink_stitch_font_are_refused() {
    assert_eq!(
        stitch_font_info(b"PK\x03\x04 not really"),
        Err(StitchFontError::NotStitchFont)
    );
    assert_eq!(
        stitch_font_info(b"<svg/>"),
        Err(StitchFontError::NotStitchFont)
    );
}

#[test]
fn glyphs_map_by_character_with_the_forced_letter_case() {
    let font = font();
    assert_ne!(font.glyph_of('H'), 0);
    assert_eq!(font.glyph_of('l'), font.glyph_of('L'));
    assert_eq!(font.glyph_of('Z'), 0);
    assert_eq!(font.glyph_name(font.glyph_of('O')), Some("O"));
}

#[test]
fn elements_carry_their_kind_params_and_commands_in_em() {
    let font = font();
    let o = font.glyph(font.glyph_of('O'));
    assert_eq!(o.elements.len(), 1, "connectors are not elements");
    let fill = &o.elements[0];
    assert_eq!(fill.kind, StitchElementKind::Fill);
    assert_eq!(fill.params.get("angle").map(String::as_str), Some("45"));
    let names: Vec<&str> = fill.commands.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["starting_point", "ending_point"]);
    // The baseline guide sits 20 units above the page bottom (y = 80); one em is 100 units.
    let start = fill.commands[0].at;
    assert!(
        (start.x - 0.05).abs() < 1e-9 && start.y.abs() < 1e-9,
        "{start:?}"
    );
    let satin = &font.glyph(font.glyph_of('I')).elements[0];
    assert_eq!(satin.kind, StitchElementKind::Satin);
    let run = &font.glyph(font.glyph_of('L')).elements[0];
    assert_eq!(run.kind, StitchElementKind::Run);
    // The group's translate(5, 0) is applied.
    assert!((run.path.bounding_box().x0 - 0.05).abs() < 1e-9);
}

#[test]
fn advances_kerning_and_units_follow_font_json() {
    let font = font();
    let (i, l, o) = (font.glyph_of('I'), font.glyph_of('L'), font.glyph_of('O'));
    assert!((font.advance(i) - 0.30).abs() < 1e-9, "horiz_adv_x");
    assert!((font.advance(o) - 0.55).abs() < 1e-9, "the right edge");
    assert!((font.advance(0) - 0.25).abs() < 1e-9, "the space");
    assert!((font.kerning(l, o) - 0.06).abs() < 1e-9);
    assert_eq!(font.kerning(o, l), 0.0);
    assert!((font.mm_per_unit() - 25.4 / 96.0).abs() < 1e-6);
}

/// Criterion 162: a satin is the area between its rails, a fill its area with its hole, a run
/// a stroke: every shape closed, none an open run that a fill would close.
#[test]
fn c162_shapes_are_closed_areas_of_each_kind() {
    let font = font();
    let closed_all = |glyph: u32| {
        let path = &font.outline(glyph).path;
        let moves = path
            .elements()
            .iter()
            .filter(|e| matches!(e, kurbo::PathEl::MoveTo(_)))
            .count();
        let closes = path
            .elements()
            .iter()
            .filter(|e| matches!(e, kurbo::PathEl::ClosePath))
            .count();
        moves > 0 && moves == closes
    };
    for c in ['H', 'I', 'L', 'O'] {
        assert!(closed_all(font.glyph_of(c)), "{c}");
    }
    let satin = font.outline(font.glyph_of('I'));
    assert!(
        (satin.path.area().abs() - 0.1 * 0.6).abs() < 1e-6,
        "between the rails"
    );
    let fill = font.outline(font.glyph_of('O'));
    assert!(
        (fill.path.area().abs() - (0.5 * 0.6 - 0.2 * 0.3)).abs() < 1e-6,
        "with its hole"
    );
    let run = font.outline(font.glyph_of('L'));
    assert!(
        run.path.bounding_box().width() < 0.36 + 0.02,
        "a thin stroke"
    );
    assert!(run.path.contains(Point::new(0.05, -0.3)), "on the stroke");
    assert!(
        !run.path.contains(Point::new(0.2, -0.3)),
        "not the closed L"
    );
}

#[test]
fn a_face_of_the_zip_is_a_stitch_face_with_its_cap_height_and_scale() {
    let mut store = FaceStore::new();
    let key = store.add(FIXTURE.to_vec(), 0).unwrap();
    let face = store.get(&key).unwrap();
    assert_eq!(face.kind(), FaceKind::Stitch);
    assert!(face.stitch_glyph(face.glyph_for('I')).is_some());
    // The H runs 60 units tall plus half a 0.4 mm thread on top.
    let cap = face.metrics().cap_height;
    assert!(cap > 0.6 && cap < 0.62, "{cap}");
    let own_mm = cap * 100.0 * 25.4 / 96.0;
    let (scale, range) = face.stitch_scale(own_mm * 2.0).unwrap();
    assert!((scale - 2.0).abs() < 1e-5, "{scale}");
    assert_eq!(range, (0.75, 1.5));
    assert!(store.add(FIXTURE.to_vec(), 1).is_err());
}

/// Hostile input (`specs/0074-text-objects` criterion 32): damaged copies of the fixture give an
/// error or a font, never a panic, and every glyph of a font read draws.
#[test]
fn damaged_zips_never_panic() {
    let mut store = FaceStore::new();
    for at in (0..FIXTURE.len()).step_by(7) {
        for flip in [0x01_u8, 0x80, 0xff] {
            let mut bytes = FIXTURE.to_vec();
            bytes[at] ^= flip;
            let _ = stitch_font_info(&bytes);
            if let Ok(key) = store.add(bytes, 0) {
                let face = store.get(&key).unwrap();
                for c in ['H', 'I', 'L', 'O'] {
                    let _ = face.outline(face.glyph_for(c));
                }
            }
        }
        let _ = stitch_font_info(&FIXTURE[..at]);
    }
}

/// The fixture's folder zipped with `font_license` set to `licence` (`None`: left out) and its
/// licence file kept or left out.
fn variant(licence: Option<&str>, licence_file: bool) -> Vec<u8> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/stitch_font/curvyo_stitch_test");
    let mut files: Vec<(String, Vec<u8>)> = ["font.json", "ltr.svg", "LICENSE"]
        .iter()
        .map(|name| ((*name).to_owned(), std::fs::read(dir.join(name)).unwrap()))
        .collect();
    let json = String::from_utf8(files[0].1.clone()).unwrap();
    let json = match licence {
        Some(text) => json.replace("\"Public Domain\"", &format!("\"{text}\"")),
        None => json.replace("\"font_license\": \"Public Domain\",", ""),
    };
    files[0].1 = json.into_bytes();
    if !licence_file {
        files.retain(|(name, _)| name != "LICENSE");
    }
    folder_zip("Abril", &files).unwrap()
}

fn info_licence(bytes: Vec<u8>) -> Option<String> {
    let mut store = FaceStore::new();
    let key = store.add(bytes, 0).unwrap();
    crate::font_info(store.get(&key).unwrap()).licence
}

/// Criterion 161 (Frage 512 B): the font's info shows its raw licence text, the licence file's
/// text before `font.json`'s `font_license`, and states none when the folder has neither.
#[test]
fn c161_the_info_states_the_raw_licence_and_glyph_count() {
    let mut store = FaceStore::new();
    let key = store.add(FIXTURE.to_vec(), 0).unwrap();
    let info = crate::font_info(store.get(&key).unwrap());
    assert_eq!(info.format, crate::FontFormat::InkStitch);
    assert!(info.licence.unwrap().contains("CC0 1.0 Universal"));
    assert_eq!(info.glyphs, 4);
    assert_eq!(
        info_licence(variant(Some("CC BY-NC 4.0"), false)).as_deref(),
        Some("CC BY-NC 4.0")
    );
    assert_eq!(info_licence(variant(None, false)), None);
    assert!(
        stitch_font_info(&variant(None, true))
            .unwrap()
            .licence
            .is_none()
    );
}

/// The host byte ("version made by") of every central-directory entry of `zip`.
fn zip_host_bytes(zip: &[u8]) -> Vec<u8> {
    zip.windows(4)
        .enumerate()
        .filter(|(_, w)| *w == b"PK\x01\x02")
        .map(|(i, _)| zip[i + 5])
        .collect()
}

/// The zip crate writes host `Dos` on Windows unless told otherwise, so the archive's bytes (and
/// its `stitch_sha256`) would differ from Linux's: the host byte is fixed to Unix (3).
#[test]
fn a_folder_zip_names_unix_as_its_host_on_every_system() {
    let files = vec![
        ("font.json".to_owned(), b"{}".to_vec()),
        ("ltr.svg".to_owned(), b"<svg/>".to_vec()),
    ];
    let zip = folder_zip("demo", &files).unwrap();
    assert_eq!(zip_host_bytes(&zip), vec![3, 3]);
}
