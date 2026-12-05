//! Format 92 of `specs/0161-cnc-output` (slice 7, criterion 93, `adrs.md` CN38):
//! `cnc_page_v92.curvyo` is the v88 page and a second CNC page on "Shop router", an own copy of
//! the Generic GRBL router that writes `LinuxCNC`, with one Profile Outside; its copy stores
//! `output_format` `linuxcnc`. Its damaged variant holds an unknown output format in that copy,
//! read as GRBL with a notice and not rewritten. `CURVYO_WRITE_FIXTURES=1` rewrites the two v92
//! goldens.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{
    CURRENT_FORMAT_VERSION, Document, PageAnchor, PageContents, PageCorner, Point, ProfileChange,
    unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const CNC: &str = "curvyo.cnc";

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

/// The manufacturing of the `LinuxCNC` page (the second CNC page).
fn linuxcnc_page(d: &Document) -> curvyo_document_core::ManufacturingSnapshot {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == CNC)
        .nth(1)
        .unwrap()
}

/// The v88 golden and a page on "Shop router" with a 50 x 30 mm rectangle in a Profile Outside.
fn build_v92() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("cnc_page_v88.curvyo")).unwrap();
    let mut s = Session::open(92, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    let router = curvyo_cnc_core::GENERIC_GRBL_ROUTER.id;
    let id = s.duplicate_machine(router, [92; 16], 1).unwrap();
    s.rename_machine(&id, "Shop router", 2);
    assert!(s.set_machine_value(&id, "output", "linuxcnc", 3).is_ok());
    s.add_page_of_kind(CNC, Some(&id)).unwrap();
    let page = linuxcnc_page(&unpack(90, &s.pack("0.1.0").unwrap()).unwrap())
        .page
        .unwrap();
    let o = page.origin;
    s.set_tool(Tool::Rectangle);
    s.pointer_down(Point::new(o.x + 20.0, o.y + 20.0), false);
    s.pointer_up(Point::new(o.x + 70.0, o.y + 50.0), false, false);
    s.press_cnc_profile("outside", false).unwrap();
    s.pack("0.1.0").unwrap()
}

/// The v92 golden with output format `fanuc` in the `LinuxCNC` page's copy.
fn build_v92_damaged() -> Vec<u8> {
    let d = unpack(92, &read_or_write("cnc_page_v92.curvyo", build_v92)).unwrap();
    let m = linuxcnc_page(&d);
    let mut copy = m.profile.clone().unwrap();
    copy.insert("output_format".into(), json!("fanuc"));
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

fn opened(bytes: &[u8]) -> (Session, Value) {
    let mut s = Session::open(93, bytes).unwrap();
    let page = linuxcnc_page(&unpack(94, bytes).unwrap()).page.unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    (s, view)
}

#[test]
fn c93_the_v92_golden_reads_back_its_linuxcnc_page() {
    const { assert!(CURRENT_FORMAT_VERSION >= 95) };
    let bytes = read_or_write("cnc_page_v92.curvyo", build_v92);
    assert_eq!(read_manifest(&bytes)["format_version"], 92);
    let d = unpack(95, &bytes).unwrap();
    assert_eq!(
        linuxcnc_page(&d).profile.unwrap()["output_format"],
        "linuxcnc"
    );
    let (s, view) = opened(&bytes);
    assert_eq!(view["machineLine"], "Shop router · LinuxCNC");
    assert_eq!(view["fileType"], "LinuxCNC G-code");
    assert_eq!(view["send"], Value::Null, "criterion 92: Export only");
    assert_eq!(view["notice"], Value::Null);
    let export = s.cnc_export().unwrap();
    assert_eq!(export.extension, "ngc");
    let text = String::from_utf8(export.bytes).unwrap();
    assert!(text.contains("\nG64 P0.01\nT1 M6\nG43\n"), "{text}");
    let passes = text.matches("\nG1 Z-").count();
    assert!(passes > 1);
    assert_eq!(
        text.matches("\nG3 ").count(),
        4 * passes,
        "four corners per pass"
    );
    let again = unpack(96, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(again.manufacturings(), d.manufacturings());
}

#[test]
fn c93_the_damaged_v92_golden_reads_grbl_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("cnc_page_damaged_v92.curvyo", build_v92_damaged);
    let (s, view) = opened(&bytes);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(view["machineLine"], "Shop router · GRBL");
    assert_eq!(s.cnc_export().unwrap().extension, "nc");
    let again = unpack(97, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        again.manufacturings(),
        unpack(98, &bytes).unwrap().manufacturings(),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_91_refuses_the_v92_goldens() {
    for name in ["cnc_page_v92.curvyo", "cnc_page_damaged_v92.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 91, "{name}: {version}");
    }
}
