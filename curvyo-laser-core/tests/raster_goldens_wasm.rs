//! The raster goldens of `tests/raster_goldens.rs` as a test binary of their own, so that
//! `wasm-bindgen-test-runner` can run them in Node on `wasm32-unknown-unknown`: the bitmaps (dot
//! maps of every dither, halftone and line screen) and the GRBL files are the same bytes in the
//! build that ships to the browser (specs/s3ax criterion 20, ADR vtqk decision 12):
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-laser-core --test raster_goldens
//! ```

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

#[path = "raster_goldens.rs"]
mod raster_goldens;
