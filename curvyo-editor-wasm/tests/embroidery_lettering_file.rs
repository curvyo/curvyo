//! Slice 17 of `specs/0160-embroidery` (criteria 187 to 192, `adrs.md` EM73, EM75) in the
//! session and in the file: `embroidery_lettering_v1.curvyo` is the v99 golden with a Lettering
//! operation holding "HILO" in the Ink/Stitch-format test font and "OIL" in Source Sans 3; the
//! file stores the kind `lettering` and its one option `trim` under the feature
//! `embroidery.lettering` (ADR dqvc, readonly); its damaged variant has an unknown `trim`, which
//! reads as Between words with the notice. `CURVYO_WRITE_FIXTURES=1` rewrites the two goldens
//! (run with `-E 'test(embroidery_lettering_file)'` only).

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{
    Affine, Document, FontKind, FontRef, Length, Point, SaveError, TextLayoutValues, pack, unpack,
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

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.embroidery_view_json()).unwrap()
}

fn row_of(view: &Value, kind: &str) -> Value {
    view["operations"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|r| r["kind"] == kind)
        .unwrap()
        .clone()
}

/// Where the text "OIL" stands on the VP3 page and a point on its O.
fn sans_at(d: &Document) -> (Point, Point) {
    let o = vp3_page(d).page.unwrap().origin;
    let at = Point::new(o.x + 110.0, o.y + 120.0);
    (at, Point::new(at.x + 1.0, at.y - 7.0))
}

fn sans_font() -> FontRef {
    FontRef {
        family: "Source Sans 3".into(),
        style: "Regular".into(),
        face_hash: curvyo_text_core::FaceHash::of(&std::fs::read(fonts_dir().join(SANS)).unwrap())
            .to_hex(),
        face_index: 0,
        kind: FontKind::Outline,
    }
}

fn lettering_of(d: &Document) -> curvyo_document_core::OperationSnapshot {
    d.operations(vp3_page(d).id)
        .unwrap()
        .into_iter()
        .find(|op| op.kind.as_deref() == Some("lettering"))
        .unwrap()
}

/// The v99 golden with "OIL" in Source Sans 3 and a Lettering holding it and "HILO".
fn build_lettering() -> Vec<u8> {
    let d = unpack(
        111,
        &std::fs::read(fixture_path("embroidery_page_v99.curvyo")).unwrap(),
    )
    .unwrap();
    let (at, on_o) = sans_at(&d);
    d.create_text(
        "OIL",
        &sans_font(),
        Length::from_mm(15.0),
        Affine::translation(curvyo_document_core::Vec2::new(at.x, at.y)),
        &TextLayoutValues::default(),
    )
    .unwrap();
    let mut s = session_on(&pack(&d, "0.1.0").unwrap(), 1110, true);
    select(&mut s, text_at(&d).1);
    assert_eq!(s.selected_object_count(), 1);
    s.press_embroidery_kind("lettering", true).unwrap();
    select(&mut s, on_o);
    assert_eq!(s.selected_object_count(), 1);
    s.press_embroidery_kind("lettering", false).unwrap();
    s.pack("0.1.0").unwrap()
}

/// The Lettering golden with its Lettering's `trim` unknown.
fn build_lettering_damaged() -> Vec<u8> {
    let d = unpack(
        112,
        &read_or_write("embroidery_lettering_v1.curvyo", build_lettering),
    )
    .unwrap();
    let op = lettering_of(&d);
    let mut settings = op.settings.unwrap().as_object().unwrap().clone();
    settings.insert("trim".into(), Value::from("sometimes"));
    d.write_operation_settings(
        curvyo_document_core::SettingsStep::EditSettings,
        &[curvyo_document_core::SettingsWrite {
            operation: op.id,
            value: Some(settings),
        }],
    )
    .unwrap();
    pack(&d, "0.1.0").unwrap()
}

/// Criterion 192: the kind `lettering` and its one option `trim`, always written; the file
/// opens with no notice and its row reads the Trim.
#[test]
fn c192_the_lettering_golden_stores_lettering_and_its_trim() {
    let bytes = read_or_write("embroidery_lettering_v1.curvyo", build_lettering);
    assert_eq!(
        read_manifest(&bytes)["features"],
        serde_json::json!({ "embroidery.lettering": { "v": 1, "level": "readonly", "since": "0.1.0" } })
    );
    let d = unpack(113, &bytes).unwrap();
    let op = lettering_of(&d);
    assert_eq!(op.name, "Lettering 1");
    assert_eq!(op.members.len(), 2, "HILO and OIL");
    let settings = op.settings.unwrap();
    assert_eq!(settings["trim"], "between_words");
    assert!(
        settings.get("size_percent").is_none(),
        "Size is the text's own"
    );
    let s = session_on(&bytes, 114, true);
    let v = view(&s);
    assert_eq!(v["notice"], Value::Null);
    assert_eq!(
        row_of(&v, "lettering")["line3"],
        "Mixed · trim between words"
    );
}

/// Criterion 192: an unknown `trim` reads as Between words with the notice.
#[test]
fn c192_the_damaged_golden_reads_an_unknown_trim_as_between_words() {
    let bytes = read_or_write(
        "embroidery_lettering_damaged_v1.curvyo",
        build_lettering_damaged,
    );
    let s = session_on(&bytes, 115, true);
    let v = view(&s);
    assert_ne!(v["notice"], Value::Null);
    assert_eq!(
        row_of(&v, "lettering")["line3"],
        "Mixed · trim between words"
    );
}

/// Criteria 189, 190: a stitch-font text in no operation is "not sewn yet" with Add Lettering;
/// the press puts it into "Lettering 1" in one step, the line goes, and the Operations view draws
/// its stitches in the thread colour inside the text's box.
#[test]
fn c189_c190_add_lettering_sews_the_unsewn_text_and_the_view_draws_its_stitches() {
    let d = unpack(
        116,
        &std::fs::read(fixture_path("embroidery_page_v97.curvyo")).unwrap(),
    )
    .unwrap();
    let (at, _) = text_at(&d);
    d.create_text(
        "OIL",
        &stitch_font(),
        Length::from_mm(20.0),
        Affine::translation(curvyo_document_core::Vec2::new(at.x, at.y)),
        &TextLayoutValues::default(),
    )
    .unwrap();
    let mut s = session_on(&pack(&d, "0.1.0").unwrap(), 117, true);
    let line = |s: &Session| -> Option<Value> {
        view(s)["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["text"] == "1 text is not sewn yet.")
            .cloned()
    };
    let check = line(&s).expect("the state line");
    assert_eq!(check["severity"], "warn");
    assert_eq!(check["action"], "add_lettering");
    assert!(s.add_lettering());
    assert!(line(&s).is_none(), "sewn now");
    let d = unpack(118, &s.pack("0.1.0").unwrap()).unwrap();
    let op = lettering_of(&d);
    assert_eq!(op.name, "Lettering 1");
    assert!(s.set_embroidery_thread(op.id, "#1F4E9C"));
    let _ = s.undo();
    assert!(
        lettering_of(&unpack(119, &s.pack("0.1.0").unwrap()).unwrap())
            .settings
            .is_some()
    );
    let _ = s.redo();
    let page = vp3_page(&d).page.unwrap();
    assert!(s.activate_page(&page.id));
    let list = s.frame_draw_list();
    let (x0, x1, y0, y1) = (at.x - 1.0, at.x + 50.0, at.y - 25.0, at.y + 1.0);
    let thread = list.triangles.iter().filter(|v| {
        (v.color.r, v.color.g, v.color.b) == (0x1F, 0x4E, 0x9C)
            && (x0..x1).contains(&v.position.x)
            && (y0..y1).contains(&v.position.y)
    });
    assert!(
        thread.count() > 100,
        "thread-coloured stitches in the letters' box"
    );
}

/// Criterion 191: a character the font lacks is named once in a warn line; never a block.
#[test]
fn c191_a_character_the_font_lacks_is_named_once() {
    let d = unpack(
        120,
        &std::fs::read(fixture_path("embroidery_page_v97.curvyo")).unwrap(),
    )
    .unwrap();
    let (at, hit) = text_at(&d);
    d.create_text(
        "HOLA LA",
        &stitch_font(),
        Length::from_mm(20.0),
        Affine::translation(curvyo_document_core::Vec2::new(at.x, at.y)),
        &TextLayoutValues::default(),
    )
    .unwrap();
    let mut s = session_on(&pack(&d, "0.1.0").unwrap(), 121, true);
    select(&mut s, hit);
    s.press_embroidery_kind("lettering", true).unwrap();
    let v = view(&s);
    let lines: Vec<&Value> = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["text"] == "Lettering 1: 'A' is not in Curvyo Stitch Test.")
        .collect();
    assert_eq!(lines.len(), 1, "{}", v["checks"]);
    assert_eq!(lines[0]["severity"], "warn");
}

/// The golden as a build that does not know `embroidery.lettering` reads it: the manifest's entry
/// one version above this build's.
#[expect(clippy::disallowed_methods, reason = "vtqk: test input")]
fn as_older_build_sees_it(bytes: &[u8]) -> Vec<u8> {
    use std::io::{Read, Write};
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).unwrap();
        let name = file.name().unwrap().to_string();
        let mut content = Vec::new();
        file.read_to_end(&mut content).unwrap();
        if name == "manifest.json" {
            let mut manifest: Value = serde_json::from_slice(&content).unwrap();
            manifest["features"]["embroidery.lettering"]["v"] = Value::from(2);
            content = serde_json::to_vec(&manifest).unwrap();
        }
        out.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&content).unwrap();
    }
    out.finish().unwrap().into_inner()
}

/// The older reading (`specs/0160-embroidery/adrs.md` EM75): a build that does not know the
/// feature opens the golden read-only with its operations, and the file without its Lettering
/// lists no feature.
#[test]
fn em75_lettering_older_reading() {
    let bytes = std::fs::read(fixture_path("embroidery_lettering_v1.curvyo")).unwrap();
    let older = unpack(122, &as_older_build_sees_it(&bytes)).unwrap();
    assert_eq!(
        older.read_only_notice().unwrap().feature,
        "embroidery.lettering"
    );
    assert_eq!(lettering_of(&older).members.len(), 2, "shown as stored");
    assert_eq!(
        pack(&older, "0.1.0"),
        Err(SaveError::ReadOnlyNewer {
            feature: "embroidery.lettering".into()
        })
    );
    let d = unpack(123, &bytes).unwrap();
    d.delete_operation(lettering_of(&d).id).unwrap();
    assert_eq!(
        read_manifest(&pack(&d, "0.1.0").unwrap())["features"],
        Value::Null
    );
}
