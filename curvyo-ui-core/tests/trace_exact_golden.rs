//! A trace with a shape, a plain outline and a text region, compared bit for bit with
//! `tests/fixtures/exact/trace_with_text.bits`, the same bytes natively and in wasm
//! (`specs/s3ax-same-bytes-everywhere` criterion 7, ADR vtqk). The body and the fixture are
//! vectrace v0.1.3's `tests/exact_trace_golden.rs` (its repository has no wasm harness); a vectrace
//! bump that moves the file is a vectrace change to read first. The picture is drawn with
//! integers and the OCR line is typed out, so no model and no file system is needed. Run in Node:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-ui-core --test trace_exact_golden
//! ```
//!
//! `CURVYO_UPDATE_GOLDENS=1` rewrites the file natively.

#![allow(
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    missing_docs
)]

use std::fmt::Write as _;

use vectrace::job::{self, Job, Mode};
use vectrace::ocr::OcrLine;
use vectrace::{PixelMap, Raster, TraceParams, wire};

const BITS: &str = include_str!("fixtures/exact/trace_with_text.bits");
const PIXEL_MM: f64 = 25.4 / 96.0;
const SIDE: (u32, u32) = (200, 120);

/// White, with a dark disc, a dark rectangle and five dark bars standing for the letters of a
/// line that is a little rotated.
fn picture() -> Vec<u8> {
    let (w, h) = SIDE;
    let mut rgba = Vec::new();
    for y in 0..i64::from(h) {
        for x in 0..i64::from(w) {
            let disc = (x - 40) * (x - 40) + (y - 35) * (y - 35) <= 22 * 22;
            let rectangle = (110..170).contains(&x) && (15..50).contains(&y);
            let bar = (0..5).any(|i| {
                let x0 = 30 + i * 28;
                let top = 74 + i;
                (x0..x0 + 14).contains(&x) && (top..top + 20).contains(&y)
            });
            let v = if disc || rectangle || bar { 20 } else { 235 };
            rgba.extend_from_slice(&[v, v, v, 255]);
        }
    }
    rgba
}

fn line() -> OcrLine {
    OcrLine {
        quad: [[22.5, 70.25], [172.5, 76.0], [171.5, 98.5], [21.75, 92.75]],
        text: "Hello".to_owned(),
        confidence: vec![0.96, 0.93, 0.95, 0.97, 0.94],
        positions: Vec::new(),
    }
}

fn trace() -> Vec<f64> {
    let rgba = picture();
    let params = TraceParams::with_threshold(128);
    let lines = [line()];
    let job = Job {
        raster: Raster {
            width: SIDE.0,
            height: SIDE.1,
            rgba: &rgba,
        },
        map: PixelMap::scale(PIXEL_MM, PIXEL_MM),
        mode: Mode::Mono(&params),
        lines: &lines,
        mask: None,
        shapes: true,
    };
    job::run(&job, &mut |_| {})
}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

#[test]
fn a_trace_with_a_text_region_is_the_same_bits_on_every_system() {
    let numbers = trace();
    let result = wire::read(&numbers).unwrap();
    assert!(!result.outlines.is_empty(), "the trace has outlines");
    assert!(
        result.texts.lines.len() == 1,
        "the text line made a text region"
    );
    assert!(!result.shapes.is_empty(), "the shapes pass found a shape");
    let mut text = String::new();
    for n in &numbers {
        writeln!(text, "{:016x}", n.to_bits()).unwrap();
    }
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("CURVYO_UPDATE_GOLDENS").is_some() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/exact/trace_with_text.bits");
        std::fs::write(path, &text).unwrap();
        return;
    }
    assert!(
        text == BITS,
        "the trace differs from its golden, first number that differs (line, got, want): {:?}",
        text.lines()
            .zip(BITS.lines())
            .enumerate()
            .find(|(_, (a, b))| a != b)
    );
}
