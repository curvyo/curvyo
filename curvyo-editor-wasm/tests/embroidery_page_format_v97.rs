//! Format 97 of `specs/0160-embroidery` (slice 14, criterion 168, `adrs.md` EM56, EM57):
//! `embroidery_page_v97.curvyo` is the format 96 golden with, on its VP3 page, a text in Source
//! Sans 3 (a TrueType face shipped with the app) in a Satin column whose Max width is 6 mm; the
//! text is stored as any text (its face embedded as ADR 0047 embeds any used face). Its damaged variant holds a Max width of 0 and
//! a font that is not in the library: read as 8 mm with the notice, the text in the fallback face
//! of `0075`, and not rewritten. `CURVYO_WRITE_FIXTURES=1` rewrites the two v97 goldens (run with
//! `--test all embroidery_page_format_v97` only).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{
    Affine, CURRENT_FORMAT_VERSION, Document, FontKind, FontRef, Length, MISSING_FACE_HASH,
    ObjectSnapshot, Point, SettingsStep, SettingsWrite, TextLayoutValues, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::FontBlock;
use serde_json::{Value, json};

const EMBROIDERY: &str = "curvyo.embroidery";
const SANS: &str = "source-sans-3/SourceSans3-Regular.otf";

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

fn read_manifest(bytes: &[u8]) -> Value {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap()
}

/// The manufacturing of the VP3 page (the third embroidery page).
fn vp3_page(d: &Document) -> curvyo_document_core::ManufacturingSnapshot {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == EMBROIDERY)
        .nth(2)
        .unwrap()
}

/// A session on `bytes` with Source Sans 3 listed and loaded, on the VP3 page.
fn session_on(bytes: &[u8], seed: u64) -> Session {
    let mut s = Session::open(seed, bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_font_list(
        FontBlock::Included,
        vec![(SANS.into(), "Source Sans 3".into(), "Regular".into(), 0)],
        Vec::new(),
    );
    load(&mut s);
    let page = vp3_page(&unpack(seed + 1, bytes).unwrap()).page.unwrap();
    assert!(s.activate_page(&page.id));
    load(&mut s);
    s
}

fn load(s: &mut Session) {
    for file in s.wanted_font_files() {
        let bytes = std::fs::read(fonts_dir().join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes));
    }
}

/// The v96 golden with a text "Ab" at 20 mm in a Satin column of Max width 6 mm.
fn build_v97() -> Vec<u8> {
    let d = unpack(
        97,
        &std::fs::read(fixture_path("embroidery_page_v96.curvyo")).unwrap(),
    )
    .unwrap();
    let o = vp3_page(&d).page.unwrap().origin;
    let bytes = std::fs::read(fonts_dir().join(SANS)).unwrap();
    let font = FontRef {
        family: "Source Sans 3".into(),
        style: "Regular".into(),
        face_hash: curvyo_text_core::FaceHash::of(&bytes).to_hex(),
        face_index: 0,
        kind: FontKind::Outline,
    };
    let at = Point::new(o.x + 110.0, o.y + 40.0);
    d.create_text(
        "Ab",
        &font,
        Length::from_mm(20.0),
        Affine::translation(curvyo_document_core::Vec2::new(at.x, at.y)),
        &TextLayoutValues::default(),
    )
    .unwrap();
    let mut s = session_on(&pack(&d, "0.1.0").unwrap(), 970);
    s.set_tool(Tool::Select);
    let hit = Point::new(at.x + 3.0, at.y - 7.0);
    s.pointer_hover(hit, false, false);
    s.pointer_down(hit, false);
    s.pointer_up(hit, false, false);
    let column = s.press_embroidery_kind("satin_column", false).unwrap();
    assert_eq!(
        s.edit_embroidery_setting(column, "max_width_mm", "6"),
        Ok(true)
    );
    s.pack("0.1.0").unwrap()
}

/// The v97 golden with a Max width of 0 and the text's font not in the library.
fn build_v97_damaged() -> Vec<u8> {
    let d = unpack(98, &read_or_write("embroidery_page_v97.curvyo", build_v97)).unwrap();
    let ops = d.operations(vp3_page(&d).id).unwrap();
    let op = ops
        .iter()
        .find(|op| op.kind.as_deref() == Some("satin_column"))
        .unwrap();
    let mut settings = op.settings.clone().unwrap().as_object().unwrap().clone();
    settings.insert("max_width_mm".into(), json!(0));
    d.write_operation_settings(
        SettingsStep::EditSettings,
        &[SettingsWrite {
            operation: op.id,
            value: Some(settings),
        }],
    )
    .unwrap();
    let text = text_of(&d);
    let missing = FontRef {
        family: "Not In The Library".into(),
        style: "Regular".into(),
        face_hash: MISSING_FACE_HASH.into(),
        face_index: 0,
        kind: FontKind::Outline,
    };
    d.set_text_fonts(&[(text, missing)]).unwrap();
    pack(&d, "0.1.0").unwrap()
}

fn text_of(d: &Document) -> curvyo_document_core::NodeId {
    d.read_objects()
        .objects
        .iter()
        .find_map(|o| match o {
            ObjectSnapshot::Text(t) if t.string == "Ab" => Some(t.id),
            _ => None,
        })
        .unwrap()
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.embroidery_view_json()).unwrap()
}

fn row<'a>(view: &'a Value, kind: &str) -> &'a Value {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == kind)
        .unwrap()
}

#[test]
fn c168_the_v97_golden_reads_back_its_lettering() {
    const { assert!(CURRENT_FORMAT_VERSION >= 100) };
    let bytes = read_or_write("embroidery_page_v97.curvyo", build_v97);
    assert_eq!(read_manifest(&bytes)["format_version"], 97);
    let d = unpack(101, &bytes).unwrap();
    let ops = d.operations(vp3_page(&d).id).unwrap();
    let column = ops
        .iter()
        .find(|op| op.kind.as_deref() == Some("satin_column"))
        .unwrap();
    assert_eq!(column.settings.as_ref().unwrap()["max_width_mm"], 6.0);
    let s = session_on(&bytes, 102);
    let v = view(&s);
    assert_eq!(v["notice"], Value::Null);
    let r = row(&v, "satin_column");
    assert_eq!(r["holdsOutlineText"], true);
    assert_eq!(r["numbers"]["max_width_mm"], 6.0);
    assert_eq!(s.missing_font_marks().len(), 0);
}

#[test]
fn c168_the_damaged_v97_golden_reads_defaults_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("embroidery_page_damaged_v97.curvyo", build_v97_damaged);
    let s = session_on(&bytes, 103);
    let v = view(&s);
    assert_eq!(
        v["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(row(&v, "satin_column")["numbers"]["max_width_mm"], 8.0);
    assert!(
        !s.missing_font_marks().is_empty(),
        "the text is drawn in the fallback face with its mark"
    );
    let again = unpack(104, &s.pack("0.1.0").unwrap()).unwrap();
    let d = unpack(105, &bytes).unwrap();
    assert_eq!(
        again.operations(vp3_page(&again).id),
        d.operations(vp3_page(&d).id),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_96_refuses_the_v97_goldens() {
    for name in [
        "embroidery_page_v97.curvyo",
        "embroidery_page_damaged_v97.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 96, "{name}: {version}");
    }
}
