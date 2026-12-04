//! `specs/0160-embroidery` criteria 178 and 181 (`adrs.md` EM66, EM67): a text in an installed
//! stitch font catalogue font draws from its `.ttf` and sews from its stitch zip on an embroidery
//! page, with the same stitches as the font added from its folder; a text in a same-named font of
//! the maker's own sews by the operation's kind; and the stitch data is read only when an
//! embroidery operation first sews the text.
#![allow(clippy::unwrap_used, missing_docs)]

use curvyo_document_core::{Affine, FontKind, FontRef, Length, Point, TextLayoutValues};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_text_core::FaceHash;
use curvyo_ui_core::{FontBlock, TextInput};

const SANS: &str = "source-sans-3/SourceSans3-Regular.otf";
const TTF_ID: &str = "curvyo_stitch_test.ttf";
const ZIP_ID: &str = "curvyo_stitch_test.stitch.zip";
const OLDER_ID: &str = "curvyo_stitch_test_older.ttf";

/// The `.ttf` an earlier Install kept: the same converter output with another file hash (its
/// `head` checksum adjustment differs), so it still carries the converter's marker.
fn older_ttf() -> Vec<u8> {
    let mut bytes = expected("curvyo_stitch_test.ttf");
    let tables = usize::from(u16::from_be_bytes([bytes[4], bytes[5]]));
    let head = (0..tables)
        .map(|n| 12 + n * 16)
        .find(|at| &bytes[*at..*at + 4] == b"head")
        .unwrap();
    let offset = u32::from_be_bytes(bytes[head + 8..head + 12].try_into().unwrap()) as usize;
    bytes[offset + 8] ^= 0x55;
    bytes
}

fn expected(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/../curvyo-stitchfonts-ctl/tests/fixtures/catalogue/expected/fonts/curvyo_stitch_test/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn click(s: &mut Session, at: Point) {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
}

/// Hands in every file the session asked for; returns the host ids it asked for.
fn load(s: &mut Session) -> Vec<String> {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts");
    let mut asked = Vec::new();
    for file in s.wanted_font_files() {
        let bytes = match file.as_str() {
            TTF_ID => expected("curvyo_stitch_test.ttf"),
            OLDER_ID => older_ttf(),
            ZIP_ID => expected("curvyo_stitch_test.stitch.zip"),
            other => std::fs::read(dir.join(other)).unwrap(),
        };
        assert!(s.add_font_file(&file, &bytes));
        asked.push(file);
    }
    asked
}

fn face(id: &str, kind: FontKind) -> (String, String, String, u32, FontKind) {
    (
        id.into(),
        "Curvyo Stitch Test".into(),
        "Regular".into(),
        0,
        kind,
    )
}

/// A session with an embroidery page and the text "HILO" at 20 mm in `font`, selected, sewn in a
/// Tatami operation; `listed` are the fonts of the Curvyo block, `catalogue` pairs the `.ttf`
/// with the zip as the font library does for an installed font. Also the host ids it asked for.
fn sewn(listed: &[(&str, FontKind)], font: &FontRef, catalogue: bool) -> (Session, Vec<String>) {
    sewn_from(listed, font, catalogue, false)
}

/// [`sewn`]; with `embedded` the document is first saved by a session that lists the older
/// `.ttf`, so the text's face reaches the second session only as an embedded face of the file.
fn sewn_from(
    listed: &[(&str, FontKind)],
    font: &FontRef,
    catalogue: bool,
    embedded: bool,
) -> (Session, Vec<String>) {
    let mut base = Session::new(178);
    base.resize_viewport(1600.0, 1000.0);
    base.add_page_of_kind("curvyo.embroidery", None).unwrap();
    let d = curvyo_document_core::unpack(179, &base.pack("t").unwrap()).unwrap();
    let origin = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == "curvyo.embroidery")
        .and_then(|m| m.page)
        .unwrap()
        .origin;
    let at = Point::new(origin.x + 20.0, origin.y + 125.0);
    d.create_text(
        "HILO",
        font,
        Length::from_mm(20.0),
        Affine::translation(curvyo_document_core::Vec2::new(at.x, at.y)),
        &TextLayoutValues::default(),
    )
    .unwrap();
    let mut packed = curvyo_document_core::pack(&d, "t").unwrap();
    if embedded {
        let mut saver = Session::open(181, &packed).unwrap();
        saver.set_font_list_with_kinds(
            FontBlock::Curvyo,
            vec![face(OLDER_ID, FontKind::Outline)],
            Vec::new(),
        );
        let _ = load(&mut saver);
        packed = saver.pack("t").unwrap();
    }
    let mut s = Session::open(180, &packed).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    s.set_font_list(
        FontBlock::Included,
        vec![(SANS.into(), "Source Sans 3".into(), "Regular".into(), 0)],
        Vec::new(),
    );
    s.set_font_list_with_kinds(
        FontBlock::Curvyo,
        listed.iter().map(|(id, kind)| face(id, *kind)).collect(),
        Vec::new(),
    );
    if catalogue {
        s.set_catalogue_stitch(vec![(
            FaceHash::of(&expected("curvyo_stitch_test.ttf")).to_hex(),
            "Curvyo Stitch Test".into(),
            "Regular".into(),
            ZIP_ID.into(),
        )]);
    }
    let mut asked = load(&mut s);
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == "curvyo.embroidery")
        .and_then(|m| m.page)
        .unwrap();
    assert!(s.activate_page(&page.id));
    asked.extend(load(&mut s));
    s.set_tool(Tool::Select);
    let hit = Point::new(at.x + 39.2, at.y - 9.9);
    click(&mut s, hit);
    assert_eq!(s.selected_object_count(), 1);
    assert!(s.press_embroidery_kind("tatami", true).is_some());
    // The operation's first sewing asks for the stitch zip.
    let _ = s.embroidery_view_json();
    asked.extend(load(&mut s));
    let _ = s.embroidery_view_json();
    (s, asked)
}

fn font_of(kind: FontKind, file: &[u8]) -> FontRef {
    FontRef {
        family: "Curvyo Stitch Test".into(),
        style: "Regular".into(),
        face_hash: FaceHash::of(file).to_hex(),
        face_index: 0,
        kind,
    }
}

fn ttf_font() -> FontRef {
    font_of(FontKind::Outline, &expected("curvyo_stitch_test.ttf"))
}

fn zip_font() -> FontRef {
    font_of(FontKind::Stitch, &expected("curvyo_stitch_test.stitch.zip"))
}

fn job(s: &Session) -> Vec<u8> {
    s.embroidery_export()
        .unwrap_or_else(|| panic!("{}", s.embroidery_view_json()))
        .bytes
}

/// Criterion 178: the catalogue font sews from its stitch data, so its job file equals that of the
/// same font added from its folder (kind stitch); the stitch zip is asked for only once an
/// embroidery operation sews the text.
#[test]
fn c178_an_installed_catalogue_font_sews_from_its_stitch_zip() {
    let (outline, asked) = sewn(
        &[(TTF_ID, FontKind::Outline), (ZIP_ID, FontKind::Stitch)],
        &ttf_font(),
        true,
    );
    let (added, _) = sewn(&[(ZIP_ID, FontKind::Stitch)], &zip_font(), false);
    let reference = job(&added);
    assert_eq!(job(&outline), reference);
    assert!(asked.iter().any(|f| f == ZIP_ID), "{asked:?}");
}

/// Criterion 178: before an embroidery operation sews it, the text needs only the `.ttf`.
#[test]
fn c178_the_stitch_zip_is_not_read_before_an_operation_sews_the_text() {
    let mut s = Session::new(178);
    s.resize_viewport(1600.0, 1000.0);
    s.set_font_list_with_kinds(
        FontBlock::Curvyo,
        vec![
            face(TTF_ID, FontKind::Outline),
            face(ZIP_ID, FontKind::Stitch),
        ],
        Vec::new(),
    );
    s.set_catalogue_stitch(vec![(
        FaceHash::of(&expected("curvyo_stitch_test.ttf")).to_hex(),
        "Curvyo Stitch Test".into(),
        "Regular".into(),
        ZIP_ID.into(),
    )]);
    let _ = load(&mut s);
    s.set_tool(Tool::Text);
    click(&mut s, Point::new(50.0, 50.0));
    for ch in "HOLI".chars() {
        s.text_input(TextInput::Insert(ch.to_string()));
    }
    let _ = load(&mut s);
    s.pick_font_face(TTF_ID, 0);
    let _ = load(&mut s);
    let _ = s.frame_draw_list();
    assert!(
        s.wanted_font_files().iter().all(|f| f != ZIP_ID),
        "a drawn text reads no stitch data"
    );
}

/// EM67: a text in the maker's own font of the same name, with no pairing, sews by the
/// operation's kind: no stitch data is used for it (the job differs from the stitch font's).
#[test]
fn em67_a_same_named_font_without_a_pairing_sews_by_the_operations_kind() {
    let (own, _) = sewn(
        &[(TTF_ID, FontKind::Outline), (ZIP_ID, FontKind::Stitch)],
        &ttf_font(),
        false,
    );
    let (added, _) = sewn(&[(ZIP_ID, FontKind::Stitch)], &zip_font(), false);
    let reference = job(&added);
    assert_ne!(job(&own), reference);
}

/// EM67 step (2): a document that embedded an older `.ttf` (no listed entry has its hash) sews
/// with the zip of the installed font of the same family and style, because the bytes it draws
/// carry the converter's marker; the job equals the folder-added font's.
#[test]
fn em67_step_two_an_embedded_older_ttf_sews_with_the_installed_zip() {
    let older = font_of(FontKind::Outline, &older_ttf());
    let (embedded, asked) = sewn_from(
        &[(TTF_ID, FontKind::Outline), (ZIP_ID, FontKind::Stitch)],
        &older,
        true,
        true,
    );
    let (added, _) = sewn(&[(ZIP_ID, FontKind::Stitch)], &zip_font(), false);
    assert_eq!(job(&embedded), job(&added));
    assert!(asked.iter().any(|f| f == ZIP_ID), "{asked:?}");
}

/// Criterion 176 (UX notes 28.5): an installed catalogue font is one family in every list: its
/// zip is not listed beside its `.ttf`, and the `.ttf` family is an Embroidery (stitch) family.
#[test]
fn c176_the_catalogue_zip_is_not_a_family_of_its_own() {
    let mut s = Session::new(176);
    s.set_font_list_with_kinds(
        FontBlock::Curvyo,
        vec![
            face(TTF_ID, FontKind::Outline),
            face(ZIP_ID, FontKind::Stitch),
        ],
        Vec::new(),
    );
    let kinds = |s: &Session| -> Vec<(String, bool)> {
        let json: serde_json::Value = serde_json::from_str(&s.fonts_tab_json()).unwrap();
        json["faces"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                (
                    f["id"].as_str().unwrap().to_owned(),
                    f["stitch"].as_bool().unwrap(),
                )
            })
            .collect()
    };
    assert_eq!(kinds(&s).len(), 2, "an added zip is its own family");
    s.set_catalogue_stitch(vec![(
        FaceHash::of(&expected("curvyo_stitch_test.ttf")).to_hex(),
        "Curvyo Stitch Test".into(),
        "Regular".into(),
        ZIP_ID.into(),
    )]);
    assert_eq!(kinds(&s), vec![(TTF_ID.to_owned(), true)]);
}
