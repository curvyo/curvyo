//! Format 107 of `specs/fr9h-bed-ruler-label-clipping` (criteria 9 to 12): the golden
//! `fixtures_grid_padding_v107.curvyo` is a 400 x 300 mm laser page with an engraved grid whose
//! padding is top 10, left 20 and bottom 7.5 (the right side is 0 and stores no key). It reads back
//! those four values and saves back unchanged; a grid of format 39 (no padding keys) opens with
//! all four 0 and a save adds none. `CURVYO_WRITE_FIXTURES=1` rewrites the golden.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::path::PathBuf;

use curvyo_document_core::{
    CURRENT_FORMAT_VERSION, Document, DocumentSize, FixtureAdd, NewFixture, NewOutputPage, pack,
    unpack,
};
use curvyo_editor_wasm::Session;
use serde_json::{Value, json};

const GRID: &str = "curvyo.laser/engraved_grid";

fn golden() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/fixtures_grid_padding_v107.curvyo")
}

fn build() -> Vec<u8> {
    let d = Document::new(1);
    let laser = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let m = laser.kind.manufacturing().unwrap();
    let Value::Object(params) = json!({
        "spacing_mm": 10.0, "major_every": 5, "tapes": ["bottom", "left", "top", "right"],
        "origin_x_mm": 0.0, "origin_y_mm": 0.0,
        "padding_top_mm": 10.0, "padding_left_mm": 20.0, "padding_bottom_mm": 7.5
    }) else {
        unreachable!()
    };
    d.add_fixture(
        m,
        &NewFixture {
            add: FixtureAdd::Grid,
            kind: GRID,
            label: "Grid",
            params: &params,
            matrix: None,
        },
    )
    .unwrap();
    pack(&d, "padding golden").unwrap()
}

fn bytes() -> Vec<u8> {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(golden(), build()).unwrap();
    }
    std::fs::read(golden()).unwrap()
}

fn manifest_version(bytes: &[u8]) -> u64 {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let manifest: Value = serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap();
    manifest["format_version"].as_u64().unwrap()
}

/// The grid values of the laser page of `bytes`, as the Fixtures block shows them.
fn grid_values(bytes: &[u8]) -> (Session, Value) {
    let d = unpack(2, bytes).unwrap();
    let laser = d
        .pages()
        .into_iter()
        .find(|p| p.kind.manufacturing().is_some())
        .unwrap()
        .id;
    let mut s = Session::open(3, bytes).unwrap();
    assert!(s.activate_page(&laser));
    let view: Value = serde_json::from_str(&s.fixtures_view_json()).unwrap();
    let grid = view["job_fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|r| (!r["grid"].is_null()).then(|| r["grid"].clone()))
        .unwrap_or_else(|| panic!("a grid row in {view}"));
    (s, grid)
}

#[test]
fn c11_the_v107_golden_reads_its_four_paddings_and_saves_back_unchanged() {
    const { assert!(CURRENT_FORMAT_VERSION >= 107) };
    let bytes = bytes();
    assert_eq!(manifest_version(&bytes), 107);
    let (s, grid) = grid_values(&bytes);
    assert_eq!(
        (
            grid["padding_top_mm"].as_f64(),
            grid["padding_right_mm"].as_f64(),
            grid["padding_bottom_mm"].as_f64(),
            grid["padding_left_mm"].as_f64(),
        ),
        (Some(10.0), Some(0.0), Some(7.5), Some(20.0))
    );
    let before = unpack(4, &bytes).unwrap().manufacturings();
    let after = unpack(5, &s.pack("0.1.0").unwrap())
        .unwrap()
        .manufacturings();
    assert_eq!(after, before, "nothing rewritten on read");
}

#[test]
fn c11_a_grid_without_padding_keys_opens_with_four_zeros_and_a_save_writes_none() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-document-core/tests/fixtures/fixtures_grid_v39.curvyo");
    let bytes = std::fs::read(path).unwrap();
    assert!(manifest_version(&bytes) < 107);
    let (s, grid) = grid_values(&bytes);
    for key in [
        "padding_top_mm",
        "padding_right_mm",
        "padding_bottom_mm",
        "padding_left_mm",
    ] {
        assert_eq!(grid[key].as_f64(), Some(0.0), "{key}");
    }
    let saved = unpack(6, &s.pack("0.1.0").unwrap()).unwrap();
    let text = format!("{:?}", saved.manufacturings());
    assert!(!text.contains("padding_"), "a save adds no key");
}
