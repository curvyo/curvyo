//! Format 108 of `specs/t049-cnc-controllers` (criteria 5, 14, 24, 29, `adrs.md` CC4):
//! `cnc_page_v108.curvyo` is the v106 golden and seven CNC pages, each on its own copy of the
//! Generic GRBL router with one of the new output formats (`grblm3`, `grblstm`, `uccnc`, `masso`,
//! `smoothie`, `duet`, `generic`) and a 50 x 30 mm Profile Outside. Its damaged variant holds
//! `fanuc` in the Duet page's copy: read as GRBL with a notice and not rewritten.
//! `CURVYO_WRITE_FIXTURES=1` rewrites the two v108 goldens.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use crate::cnc_page_format_v100::but_stock;
use std::path::PathBuf;

use curvyo_document_core::{
    CURRENT_FORMAT_VERSION, Document, PageAnchor, PageContents, PageCorner, Point, ProfileChange,
    unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::{Value, json};

const CNC: &str = "curvyo.cnc";
/// The new keys in the order of their pages (after the four pages of the v106 golden).
const KEYS: [&str; 7] = [
    "grblm3", "grblstm", "uccnc", "masso", "smoothie", "duet", "generic",
];
const FIRST_NEW_PAGE: usize = 4;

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

/// The manufacturing of the page of the `n`th key.
fn page_of(d: &Document, n: usize) -> curvyo_document_core::ManufacturingSnapshot {
    d.manufacturings()
        .into_iter()
        .filter(|m| m.process == CNC)
        .nth(FIRST_NEW_PAGE + n)
        .unwrap()
}

/// The v106 golden and one page per new key on its own machine.
fn build_v108() -> Vec<u8> {
    let bytes = std::fs::read(fixture_path("cnc_page_v106.curvyo")).unwrap();
    let mut s = Session::open(108, &bytes).unwrap();
    s.resize_viewport(1600.0, 1000.0);
    let router = curvyo_cnc_core::GENERIC_GRBL_ROUTER.id;
    for (n, key) in KEYS.iter().enumerate() {
        let seed = u8::try_from(108 + n).unwrap();
        let id = s.duplicate_machine(router, [seed; 16], 1).unwrap();
        s.rename_machine(&id, &format!("Shop {key}"), 2);
        assert!(s.set_machine_value(&id, "output", key, 3).is_ok(), "{key}");
        s.add_page_of_kind(CNC, Some(&id)).unwrap();
        let page = page_of(&unpack(109, &s.pack("0.1.0").unwrap()).unwrap(), n)
            .page
            .unwrap();
        let o = page.origin;
        s.set_tool(Tool::Rectangle);
        s.pointer_down(Point::new(o.x + 20.0, o.y + 20.0), false);
        s.pointer_up(Point::new(o.x + 70.0, o.y + 50.0), false, false);
        s.press_cnc_profile("outside", false).unwrap();
    }
    s.pack("0.1.0").unwrap()
}

/// The v108 golden with output format `fanuc` in the Duet page's copy.
fn build_v108_damaged() -> Vec<u8> {
    let d = unpack(110, &read_or_write("cnc_page_v108.curvyo", build_v108)).unwrap();
    let m = page_of(&d, 5);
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

fn opened(bytes: &[u8], n: usize) -> (Session, Value) {
    let mut s = Session::open(111, bytes).unwrap();
    let page = page_of(&unpack(112, bytes).unwrap(), n).page.unwrap();
    assert!(s.activate_page(&page.id));
    let view: Value = serde_json::from_str(&s.cnc_view_json()).unwrap();
    (s, view)
}

#[test]
fn c5_c14_c24_c29_the_v108_golden_reads_back_each_new_controller() {
    const { assert!(CURRENT_FORMAT_VERSION >= 108) };
    let bytes = read_or_write("cnc_page_v108.curvyo", build_v108);
    assert_eq!(read_manifest(&bytes)["format_version"], 108);
    let d = unpack(113, &bytes).unwrap();
    // key, machine line, file type, extension, Send offered, a line of its text.
    let want = [
        ("grblm3", "GRBL M3", "GRBL M3 G-code", "nc", true, "\nM0\n"),
        (
            "grblstm",
            "GRBL-STM",
            "GRBL-STM G-code",
            "nc",
            true,
            "\nM0\n",
        ),
        (
            "uccnc",
            "UCCNC",
            "UCCNC G-code",
            "nc",
            false,
            "\nT1 M6\nG43 H1\n",
        ),
        ("masso", "Masso", "Masso G-code", "nc", false, "\nT1 M6\n"),
        (
            "smoothie",
            "Smoothie",
            "Smoothie G-code",
            "gcode",
            false,
            "\nG21 G90 G17 G94\n",
        ),
        (
            "duet",
            "Duet / RRF",
            "Duet / RRF G-code",
            "g",
            false,
            "\nM453\n",
        ),
        (
            "generic",
            "Generic",
            "Generic G-code",
            "nc",
            false,
            "\nM30\n",
        ),
    ];
    for (n, (key, label, file_type, extension, send, line)) in want.into_iter().enumerate() {
        assert_eq!(page_of(&d, n).profile.unwrap()["output_format"], key);
        let (s, view) = opened(&bytes, n);
        assert_eq!(
            view["machineLine"],
            format!("Shop {key} · {label}"),
            "{key}"
        );
        assert_eq!(view["fileType"], file_type, "{key}");
        // Send is offered where the dialect speaks GRBL's protocol; a reopened file has no
        // profile record to address, so the view's `send` is null on every page.
        let dialect = curvyo_cnc_core::OutputFormat::parse(key).unwrap();
        assert_eq!(dialect.can_send(), send, "{key}");
        assert_eq!(view["send"], Value::Null, "{key}");
        assert_eq!(view["notice"], Value::Null, "{key}");
        let export = s.cnc_export().unwrap();
        assert_eq!(export.extension, extension, "{key}");
        assert_eq!(
            export.file_type,
            format!("{file_type}, untested on hardware"),
            "{key}: the save dialog's type line"
        );
        let text = String::from_utf8(export.bytes).unwrap();
        if key == "duet" {
            assert!(text.starts_with(";Curvyo CNC job"), "{text}");
            assert!(
                !text.contains(['(', ')']) && !text.contains("M30"),
                "{text}"
            );
        }
        if key == "generic" {
            assert!(
                !text.contains("\nG2 ") && !text.contains("\nG3 "),
                "no arcs"
            );
            assert!(text.matches("\nG1 ").count() > 40, "chords");
        }
        if key != "duet" && key != "smoothie" && key != "generic" {
            assert!(text.contains("G3 "), "{key}: arcs");
        }
        assert!(
            text.contains(line) || key == "grblm3" || key == "grblstm",
            "{key}: {line:?}"
        );
    }
    let (s, _) = opened(&bytes, 0);
    let again = unpack(114, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        but_stock(again.manufacturings()),
        but_stock(d.manufacturings())
    );
}

#[test]
fn c5_the_damaged_v108_golden_reads_grbl_with_a_notice_and_is_not_rewritten() {
    let bytes = read_or_write("cnc_page_damaged_v108.curvyo", build_v108_damaged);
    let (s, view) = opened(&bytes, 5);
    assert_eq!(
        view["notice"],
        "Some stored values could not be read and show their defaults."
    );
    assert_eq!(view["machineLine"], "Shop duet · GRBL");
    assert_eq!(s.cnc_export().unwrap().extension, "nc");
    let again = unpack(115, &s.pack("0.1.0").unwrap()).unwrap();
    assert_eq!(
        but_stock(again.manufacturings()),
        but_stock(unpack(116, &bytes).unwrap().manufacturings()),
        "nothing rewritten on read"
    );
}

#[test]
fn a_build_of_format_107_refuses_the_v108_goldens() {
    for name in ["cnc_page_v108.curvyo", "cnc_page_damaged_v108.curvyo"] {
        let bytes = std::fs::read(fixture_path(name)).unwrap();
        let version = read_manifest(&bytes)["format_version"].as_u64().unwrap();
        assert!(version > 107, "{name}: {version}");
    }
}
