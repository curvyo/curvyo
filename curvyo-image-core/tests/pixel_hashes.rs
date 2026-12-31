//! The pixel hash golden of `specs/s3ax-same-bytes-everywhere` criterion 17 (ADR vtqk decisions 10
//! and 12): the same bytes on Windows, Linux, macOS and in the browser. Every file in
//! `tests/fixtures/pixels/` (JPEG baseline and progressive, 4:2:0 and 4:4:4, EXIF-turned, CMYK; PNG
//! 8- and 16-bit, grey, palette, interlaced, alpha; WebP lossy, lossless, with alpha) is decoded
//! and four SHA-256 are compared with `tests/fixtures/pixels/hashes.txt`:
//!
//! 1. `decoded`: the working pixels (width and height as little-endian `u32`, then RGBA bytes);
//! 2. `denoise`: the colour output of the bilateral filter on them, in the same form (the only
//!    step that stays in colour);
//! 3. `chain`: the output of one fixed chain (Denoise, Levels, Curves, Local contrast, Sharpen,
//!    Resize), which is a grey plane (width and height, then the grey bytes);
//! 4. `png`: the bytes of [`encode_png`] of the decoded picture.
//!
//! The files and the list are embedded with `include_bytes!` and `include_str!`, so the same
//! comparison runs natively on the nightly's three legs and in Node on `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-image-core --test pixel_hashes
//! ```
//!
//! `CURVYO_UPDATE_GOLDEN=1` rewrites `hashes.txt` natively; the diff is then reviewed line by line,
//! and a change that is not a deliberate decoder or adjustment change is a bug (a bump of `image`,
//! `moxcms` or `rten` reruns this test, criterion 21).

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

use std::fmt::Write as _;

use curvyo_image_core::{Adjusted, PixelStep, SubPx, decode_working, encode_png, run_steps};
use sha2::{Digest, Sha256};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

macro_rules! fixtures {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("fixtures/pixels/", $name)))),*]
    };
}

/// Every fixture file, embedded at compile time.
const FIXTURES: &[(&str, &[u8])] = fixtures![
    "jpeg_baseline_420.jpg",
    "jpeg_baseline_444.jpg",
    "jpeg_progressive_420.jpg",
    "jpeg_progressive_444.jpg",
    "jpeg_exif_6_420.jpg",
    "jpeg_cmyk.jpg",
    "png_rgb8.png",
    "png_rgba8.png",
    "png_grey8.png",
    "png_grey16.png",
    "png_palette.png",
    "png_interlaced.png",
    "webp_lossy.webp",
    "webp_lossless.webp",
    "webp_lossy_alpha.webp",
    "webp_lossless_alpha.webp",
];

/// The committed hashes: one line `name decoded denoise chain png` per fixture.
const HASHES: &str = include_str!("fixtures/pixels/hashes.txt");

/// The colour step.
const DENOISE: PixelStep = PixelStep::Denoise {
    strength_pct: 50,
    detail_pct: 50,
};

/// The fixed adjustment chain: every step that computes with a table, a blur or a division.
const CHAIN: [PixelStep; 6] = [
    DENOISE,
    PixelStep::Levels {
        black_pct: 5,
        white_pct: 95,
        gamma_centi: 130,
    },
    PixelStep::Curves {
        points: [
            (0, 0),
            (30, 20),
            (70, 80),
            (100, 100),
            (0, 0),
            (0, 0),
            (0, 0),
            (0, 0),
        ],
        count: 4,
    },
    PixelStep::LocalContrast {
        radius: SubPx(128),
        amount_pct: 70,
    },
    PixelStep::Sharpen {
        radius: SubPx(24),
        amount_pct: 120,
        threshold_pct: 0,
    },
    PixelStep::Resize { width_px: 61 },
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        write!(s, "{b:02x}").unwrap();
        s
    })
}

/// The SHA-256 of a size and its bytes.
fn bytes_hash(width: u32, height: u32, bytes: &[u8]) -> String {
    let mut sha = Sha256::new();
    sha.update(width.to_le_bytes());
    sha.update(height.to_le_bytes());
    sha.update(bytes);
    hex(&sha.finalize())
}

fn adjusted_hash(name: &str, adjusted: &Adjusted) -> String {
    match adjusted {
        Adjusted::Rgba(i) => bytes_hash(i.width, i.height, &i.pixels),
        Adjusted::Grey(p) => bytes_hash(p.width, p.height, &p.grey),
        Adjusted::Unchanged => panic!("{name}: no step ran"),
    }
}

/// `name decoded chain png` of one fixture.
fn line(name: &str, bytes: &[u8]) -> String {
    let decoded = decode_working(bytes).unwrap();
    let png = encode_png(&decoded).unwrap();
    format!(
        "{name} {} {} {} {}",
        bytes_hash(decoded.width, decoded.height, &decoded.pixels),
        adjusted_hash(name, &run_steps(&decoded, &[DENOISE])),
        adjusted_hash(name, &run_steps(&decoded, &CHAIN)),
        hex(&Sha256::digest(&png))
    )
}

fn lines() -> String {
    FIXTURES.iter().fold(String::new(), |mut s, (n, b)| {
        writeln!(s, "{}", line(n, b)).unwrap();
        s
    })
}

/// Writes `hashes.txt` when `CURVYO_UPDATE_GOLDEN` is set (native only).
#[cfg(not(target_arch = "wasm32"))]
fn update(lines: &str) -> bool {
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_none() {
        return false;
    }
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/pixels/hashes.txt");
    std::fs::write(path, lines).unwrap();
    true
}

#[cfg(target_arch = "wasm32")]
fn update(_: &str) -> bool {
    false
}

#[test]
fn every_fixture_hashes_as_committed() {
    let now = lines();
    if update(&now) {
        return;
    }
    assert_eq!(now.lines().count(), FIXTURES.len());
    for (got, want) in now.lines().zip(HASHES.lines()) {
        assert_eq!(
            got, want,
            "pixel hashes moved (name, decoded, denoise, chain, png); see the header of pixel_hashes.rs"
        );
    }
    assert_eq!(
        HASHES.lines().count(),
        FIXTURES.len(),
        "hashes.txt has a stray line"
    );
}

#[test]
fn the_exif_turned_fixture_is_turned_and_the_rest_keep_their_size() {
    for (name, bytes) in FIXTURES {
        let image = decode_working(bytes).unwrap();
        let turned = name.contains("exif_6");
        let want = if turned { (61, 97) } else { (97, 61) };
        assert_eq!((image.width, image.height), want, "{name}");
        assert!(!image.truncated && !image.animated, "{name}");
    }
}

#[test]
fn the_same_picture_in_three_lossless_containers_decodes_to_the_same_pixels() {
    let decoded = |name: &str| {
        let (_, bytes) = FIXTURES.iter().find(|(n, _)| *n == name).unwrap();
        decode_working(bytes).unwrap().pixels
    };
    let png = decoded("png_rgb8.png");
    assert!(png == decoded("png_interlaced.png"), "interlaced PNG");
    assert!(png == decoded("webp_lossless.webp"), "lossless WebP");
}
