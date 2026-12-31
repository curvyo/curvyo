//! The SVG export compared byte for byte in the wasm build, the build that writes the file in the
//! browser (`specs/s3ax-same-bytes-everywhere` criteria 8 and 9, ADR vtqk): the same documents and
//! the same committed goldens as `svg_export_golden.rs`, opened and exported through `Session`
//! (the call `wasm_svg_export.rs` forwards), with the sources, goldens and the faces the texts ask
//! for embedded by `include_str!`/`include_bytes!` so the comparison needs no file system and
//! runs natively and in Node on `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-editor-wasm --test svg_export_wasm_golden
//! ```
//!
//! Cases: rotated arcs and ellipses (`export_arcs`), curves (`export_curved`), text outlines with
//! a missing face and a rotated text (`export_text_paths`), every option at once
//! (`export_all_options`) and a transform chain, `rotate(45 ...)` on a `use`
//! (`struct-use-03-t`). No golden is written here; `svg_export_golden.rs` regenerates them.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_editor_wasm::{Session, SvgExportResult};
use curvyo_ui_core::{FontBlock, SvgExportOptions};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

macro_rules! export_file {
    ($name:literal, $ext:literal) => {
        include_str!(concat!(
            "../../curvyo-svg-core/tests/fixtures/export/",
            $name,
            $ext
        ))
    };
}

macro_rules! font {
    ($file:literal) => {
        (
            $file,
            include_bytes!(concat!("../../frontend/public/fonts/", $file)) as &[u8],
        )
    };
}

const INDEX: &str = include_str!("../../frontend/public/fonts/index.json");

/// The faces the cases below ask for; a face missing here fails the test loudly.
const FONTS: &[(&str, &[u8])] = &[
    font!("source-sans-3/SourceSans3-Regular.otf"),
    font!("source-sans-3/SourceSans3-Bold.otf"),
    font!("source-sans-3/SourceSans3-LightIt.otf"),
];

fn clock() -> curvyo_document_core::Timestamp {
    curvyo_document_core::Timestamp::from_secs(1_950_000_000)
}

/// `(file, family, style, index)` of every included face, as the host lists them.
fn included_faces() -> Vec<(String, String, String, u32)> {
    let index: serde_json::Value = serde_json::from_str(INDEX).unwrap();
    index["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["file"].as_str().unwrap().to_owned(),
                f["family"].as_str().unwrap().to_owned(),
                f["style"].as_str().unwrap().to_owned(),
                0,
            )
        })
        .collect()
}

/// Hands every wanted face over, as the host does; returns how many.
fn load(s: &mut Session) -> usize {
    let wanted = s.wanted_font_files();
    for file in &wanted {
        let (_, bytes) = FONTS
            .iter()
            .find(|(name, _)| name == file)
            .unwrap_or_else(|| panic!("{file} is wanted but not embedded"));
        assert!(s.add_font_file(file, bytes), "{file} loads");
    }
    wanted.len()
}

/// Open… of an SVG with the host's loop, as `svg_export_golden.rs` does.
fn open(bytes: &[u8]) -> Session {
    let mut s = Session::open_file(32, bytes, "drawing.svg").unwrap();
    s.set_clock(clock);
    s.resize_viewport(1200.0, 800.0);
    s.set_font_list(FontBlock::Included, included_faces(), Vec::new());
    for _ in 0..8 {
        load(&mut s);
        if !s.continue_open_svg(false) {
            break;
        }
    }
    for _ in 0..4 {
        if load(&mut s) == 0 {
            break;
        }
    }
    s
}

/// `name.options` of the export folder: one option name per line.
fn options(text: &str) -> SvgExportOptions {
    SvgExportOptions {
        text_as_paths: text.contains("text_as_paths"),
        strokes_as_paths: text.contains("strokes_as_paths"),
        selection_only: text.contains("selection_only"),
        active_page_only: text.contains("active_page_only"),
    }
}

fn check(name: &str, source: &str, options: SvgExportOptions, want: &str) {
    let SvgExportResult::Written { text, .. } = open(source.as_bytes()).export_svg(options) else {
        panic!("{name}: nothing written");
    };
    let differing = text
        .lines()
        .zip(want.lines())
        .enumerate()
        .find(|(_, (got, want))| got != want);
    assert!(
        text == want,
        "{name} differs from its golden, first at (line, (got, want)) {differing:?}; \
         lengths {} and {}",
        text.len(),
        want.len()
    );
}

#[test]
fn rotated_arcs_and_ellipses() {
    check(
        "export_arcs",
        export_file!("export_arcs", ".source.svg"),
        SvgExportOptions::default(),
        export_file!("export_arcs", ".exported.svg"),
    );
}

#[test]
fn curves() {
    check(
        "export_curved",
        export_file!("export_curved", ".source.svg"),
        SvgExportOptions::default(),
        export_file!("export_curved", ".exported.svg"),
    );
}

#[test]
fn text_outlines() {
    check(
        "export_text_paths",
        export_file!("export_text_paths", ".source.svg"),
        options(export_file!("export_text_paths", ".options")),
        export_file!("export_text_paths", ".exported.svg"),
    );
}

#[test]
fn every_option_at_once() {
    check(
        "export_all_options",
        export_file!("export_all_options", ".source.svg"),
        options(export_file!("export_all_options", ".options")),
        export_file!("export_all_options", ".exported.svg"),
    );
}

#[test]
fn transform_chain_of_a_use() {
    check(
        "struct-use-03-t",
        include_str!("../../curvyo-svg-core/tests/fixtures/svg_real/w3c/struct-use-03-t.svg"),
        SvgExportOptions::default(),
        include_str!(
            "../../curvyo-svg-core/tests/fixtures/export/real/w3c/struct-use-03-t.exported.svg"
        ),
    );
}
