//! Format 99 of `specs/0160-embroidery` (slice 14, criteria 162, 163, 168, `adrs.md` EM60):
//! `embroidery_page_v99.curvyo` is the format 97 golden with, on its VP3 page, "HILO" in the
//! Ink/Stitch-format test font (added as a maker adds it, Frage 513 B) in a Tatami operation; the
//! text is stored as any text with `kind = "stitch"`, and no glyph data and no asset of the
//! font's zip go into the file. Its damaged variant names a font that is not in the library: the
//! text keeps its kind, is drawn in the fallback face with its mark and sews by the operation's
//! kind. `CURVYO_WRITE_FIXTURES=1` rewrites the two v99 goldens (run with
//! `--test all embroidery_page_format_v99` only).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{
    Affine, CURRENT_FORMAT_VERSION, Document, FontKind, FontRef, Length, MISSING_FACE_HASH,
    ObjectSnapshot, Point, TextLayoutValues, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::FontBlock;
use serde_json::Value;

const EMBROIDERY: &str = "curvyo.embroidery";
const SANS: &str = "source-sans-3/SourceSans3-Regular.otf";
const STITCH_ID: &str = "curvyo_stitch_test.zip";
const STITCH: &[u8] =
    include_bytes!("../../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test.zip");

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn fonts_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts")
}

fn read_or_write(name: &str, build: impl Fn() -> Vec<u8>) -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(fixture_path(name), build()).unwrap();
    }
    std::fs::read(fixture_path(name)).unwrap()
}

fn members(bytes: &[u8]) -> Vec<String> {
    let zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    zip.file_names()
        .map(|name| name.unwrap().into_owned())
        .collect()
}

fn read_manifest(bytes: &[u8]) -> Value {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap()
}

fn vp3_page(d: &Document) -> curvyo_document_core::ManufacturingSnapshot {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == EMBROIDERY)
        .nth(2)
        .unwrap()
}

fn stitch_font() -> FontRef {
    FontRef {
        family: "Curvyo Stitch Test".into(),
        style: "Regular".into(),
        face_hash: curvyo_text_core::FaceHash::of(STITCH).to_hex(),
        face_index: 0,
        kind: FontKind::Stitch,
    }
}

/// A session on `bytes` with Source Sans 3 and, with `stitch`, the test font listed in the
/// Curvyo block and loaded, on the VP3 page.
fn session_on(bytes: &[u8], seed: u64, stitch: bool) -> Session {
    let mut s = Session::open(seed, bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_font_list(
        FontBlock::Included,
        vec![(SANS.into(), "Source Sans 3".into(), "Regular".into(), 0)],
        Vec::new(),
    );
    if stitch {
        s.set_font_list_with_kinds(
            FontBlock::Curvyo,
            vec![(
                STITCH_ID.into(),
                "Curvyo Stitch Test".into(),
                "Regular".into(),
                0,
                FontKind::Stitch,
            )],
            Vec::new(),
        );
    }
    load(&mut s);
    let page = vp3_page(&unpack(seed + 1, bytes).unwrap()).page.unwrap();
    assert!(s.activate_page(&page.id));
    load(&mut s);
    s
}

fn load(s: &mut Session) {
    for file in s.wanted_font_files() {
        let bytes = if file == STITCH_ID {
            STITCH.to_vec()
        } else {
            std::fs::read(fonts_dir().join(&file)).unwrap()
        };
        assert!(s.add_font_file(&file, &bytes));
    }
}

/// Where the text "HILO" at 20 mm stands, and a point on its O's left bar.
fn text_at(d: &Document) -> (Point, Point) {
    let o = vp3_page(d).page.unwrap().origin;
    let at = Point::new(o.x + 110.0, o.y + 70.0);
    (at, Point::new(at.x + 39.2, at.y - 9.9))
}

fn select(s: &mut Session, hit: Point) {
    s.set_tool(Tool::Select);
    s.pointer_hover(hit, false, false);
    s.pointer_down(hit, false);
    s.pointer_up(hit, false, false);
}

/// The v97 golden with "HILO" in the test font at 20 mm in a Tatami operation.
fn build_v99() -> Vec<u8> {
    let d = unpack(
        99,
        &std::fs::read(fixture_path("embroidery_page_v97.curvyo")).unwrap(),
    )
    .unwrap();
    let (at, hit) = text_at(&d);
    d.create_text(
        "HILO",
        &stitch_font(),
        Length::from_mm(20.0),
        Affine::translation(curvyo_document_core::Vec2::new(at.x, at.y)),
        &TextLayoutValues::default(),
    )
    .unwrap();
    let mut s = session_on(&pack(&d, "0.1.0").unwrap(), 990, true);
    select(&mut s, hit);
    assert_eq!(s.selected_object_count(), 1);
    s.press_embroidery_kind("tatami", true).unwrap();
    s.pack("0.1.0").unwrap()
}

/// The v99 golden with the stitch text's font not in the library.
fn build_v99_damaged() -> Vec<u8> {
    let d = unpack(98, &read_or_write("embroidery_page_v99.curvyo", build_v99)).unwrap();
    let text = text_of(&d);
    let missing = FontRef {
        family: "Not In The Library".into(),
        face_hash: MISSING_FACE_HASH.into(),
        ..stitch_font()
    };
    d.set_text_fonts(&[(text, missing)]).unwrap();
    pack(&d, "0.1.0").unwrap()
}

fn text_of(d: &Document) -> curvyo_document_core::NodeId {
    d.read_objects()
        .objects
        .iter()
        .find_map(|o| match o {
            ObjectSnapshot::Text(t) if t.string == "HILO" => Some(t.id),
            _ => None,
        })
        .unwrap()
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.embroidery_view_json()).unwrap()
}

fn tatami_row(view: &Value) -> Value {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|r| r["kind"] == "tatami")
        .unwrap()
        .clone()
}

/// Criteria 162, 163, 168: the stitch text reads back with its kind, the file holds no asset
/// under the zip's hash, and with the font present the operation sews the font's own stitches.
#[test]
fn c168_the_v99_golden_reads_back_its_stitch_text_without_the_font() {
    const { assert!(CURRENT_FORMAT_VERSION >= 100) };
    let bytes = read_or_write("embroidery_page_v99.curvyo", build_v99);
    assert_eq!(read_manifest(&bytes)["format_version"], 99);
    let hash = curvyo_text_core::FaceHash::of(STITCH).to_hex();
    assert!(
        !members(&bytes).iter().any(|m| m.contains(&hash)),
        "no asset of the font's zip"
    );
    let d = unpack(111, &bytes).unwrap();
    let ObjectSnapshot::Text(text) = d.object(text_of(&d)).unwrap() else {
        unreachable!()
    };
    assert_eq!(text.font, stitch_font());
    let mut s = session_on(&bytes, 112, true);
    let v = view(&s);
    assert_eq!(v["notice"], Value::Null);
    assert_eq!(tatami_row(&v)["line3"], "Font's own stitches");
    assert_eq!(s.missing_font_marks().len(), 0);
    // Criterion 163's warn check: 30 mm is about 187 % of the font's own size.
    select(&mut s, text_at(&d).1);
    s.set_text_size(30.0);
    let v = view(&s);
    let warn: Vec<&Value> = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["text"] == "Text outside the font's sizes (75 to 150 %).")
        .collect();
    assert_eq!(warn.len(), 1, "{}", v["checks"]);
    assert_eq!(warn[0]["severity"], "warn");
}

/// Criterion 168, EM60 (c): a stitch text whose font is not in the library is drawn in the
/// fallback face with its mark, sews by its operation's kind and keeps its kind.
#[test]
fn c168_the_damaged_v99_golden_falls_back_and_keeps_its_kind() {
    let bytes = read_or_write("embroidery_page_damaged_v99.curvyo", build_v99_damaged);
    let s = session_on(&bytes, 113, true);
    let v = view(&s);
    assert_ne!(tatami_row(&v)["line3"], "Font's own stitches");
    assert_ne!(s.missing_font_marks().len(), 0);
    let again = unpack(114, &s.pack("0.1.0").unwrap()).unwrap();
    let ObjectSnapshot::Text(text) = again.object(text_of(&again)).unwrap() else {
        unreachable!()
    };
    assert_eq!(text.font.kind, FontKind::Stitch);
}

#[test]
fn a_build_of_format_98_refuses_the_v99_goldens() {
    for name in [
        "embroidery_page_v99.curvyo",
        "embroidery_page_damaged_v99.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 98, "{name}: {version}");
    }
}
