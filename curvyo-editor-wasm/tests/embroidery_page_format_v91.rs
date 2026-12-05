//! Format 91 of `specs/0160-embroidery` (slice 10, criterion 126, `adrs.md` EM37):
//! `embroidery_page_v91.curvyo` is the v89 page and a second embroidery page on an own copy of
//! the W6 EU7 that writes PES, with one Running stitch; its copy stores `output_format` `pes`.
//! Its damaged variant holds an unknown output format in that copy, read as DST with a notice
//! and not rewritten. `CURVYO_WRITE_FIXTURES=1` rewrites the two v91 goldens.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{
    CURRENT_FORMAT_VERSION, Document, NodeId, PageAnchor, PageContents, PageCorner, Point,
    ProfileChange, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const EMBROIDERY: &str = "curvyo.embroidery";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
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

/// The manufacturing of the PES page (the second embroidery page).
fn pes_page(d: &Document) -> curvyo_document_core::ManufacturingSnapshot {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == EMBROIDERY)
        .nth(1)
        .unwrap()
}

/// The v89 golden and a page on "My PES" with a 20 mm square sewn as Running stitch.
fn build_v91() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("embroidery_page_v89.curvyo")).unwrap();
    let mut s = Session::open(91, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    let eu7 = curvyo_embroidery_core::W6_EU7.id;
    let id = s.duplicate_machine(eu7, [91; 16], 1).unwrap();
    s.rename_machine(&id, "My PES", 2);
    assert!(s.set_machine_value(&id, "output", "pes", 3).is_ok());
    s.add_page_of_kind(EMBROIDERY, Some(&id)).unwrap();
    let page = pes_page(&unpack(90, &s.pack("0.1.0").unwrap()).unwrap())
        .page
        .unwrap();
    let (o, size) = (page.origin, page.size);
    let c = Point::new(
        o.x + size.width.as_mm() / 2.0,
        o.y + size.height.as_mm() / 2.0,
    );
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(c.x - 10.0, c.y - 10.0), false);
    s.pointer_up(Point::new(c.x + 10.0, c.y + 10.0), false, false);
    s.press_embroidery_kind("running", false).unwrap();
    s.pack("0.1.0").unwrap()
}

/// The v91 golden with output format `zzz` in the PES page's copy.
fn build_v91_damaged() -> Vec<u8> {
    let d = unpack(92, &read_or_write("embroidery_page_v91.curvyo", build_v91)).unwrap();
    let m = pes_page(&d);
    let mut copy = m.profile.clone().unwrap();
    copy.insert("output_format".into(), json!("zzz"));
    d.set_manufacturing_profile(
        m.id,
        &copy,
        m.page.as_ref().unwrap().size,
        PageAnchor::Corner(PageCorner::default()),
        ProfileChange::Reset,
        &PageContents::default(),
    )
    .unwrap();
    curvyo_document_core::pack(&d, "0.1.0").unwrap()
}

fn opened(bytes: &[u8]) -> (Session, Value, NodeId) {
    let mut s = Session::open(93, bytes).unwrap();
    let m = pes_page(&unpack(94, bytes).unwrap());
    let page = m.page.unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.embroidery_view_json()).unwrap();
    (s, view, m.id)
}

#[test]
fn c126_the_v91_golden_reads_back_its_pes_page() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("embroidery_page_v91.curvyo", build_v91);
    assert_eq!(read_manifest(&bytes)["format_version"], 91);
    let d = unpack(95, &bytes).unwrap();
    assert_eq!(pes_page(&d).profile.unwrap()["output_format"], "pes");
    let (s, view, _) = opened(&bytes);
    assert_eq!(view["machineLine"], "My PES · PES");
    assert_eq!(view["notice"], Value::Null);
    let export = s.embroidery_export().unwrap();
    assert_eq!(export.extension, "pes");
    assert_eq!(&export.bytes[..8], b"#PES0001");
    let again = unpack(96, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(again.manufacturings(), d.manufacturings());
}

#[test]
fn c126_the_damaged_v91_golden_reads_dst_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("embroidery_page_damaged_v91.curvyo", build_v91_damaged);
    let (s, view, _) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(view["machineLine"], "My PES · DST");
    let again = unpack(97, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(98, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_90_refuses_the_v91_goldens() {
    for name in [
        "embroidery_page_v91.curvyo",
        "embroidery_page_damaged_v91.curvyo",
    ] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 90, "{name}: {version}");
    }
}
