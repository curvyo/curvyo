//! Every member of a saved project but its two pictures is the same bytes on every system
//! (`specs/s3ax-same-bytes-everywhere` criteria 8, 9 and 19, ADR vtqk decisions 12, 14 and 16, Frage 54ng B and 3mp4): a
//! project with images, a stack of adjustments and three derived PNGs is saved, the two kinds of
//! member that the GPU and the browser's encoder draw (`thumbnail.png`, `pages/<id>.png`) are
//! put in and left out, and `tests/fixtures/container_members/members.txt` holds
//! `name length sha256` of every other member, **`document.loro` included**.
//!
//! `document.loro` is the same bytes because the project is built from a fixed peer id (the same
//! history) and the `curvyo/loro` fork writes Loro's tables in key order and compresses the same on
//! every target (`tests/loro_bytes_golden.rs` holds the wider Loro guard). Its content is also kept
//! as a dump (every `f64` as its bits, maps in key order) in
//! `tests/fixtures/container_members/document_loro_content.txt`, so a moved byte list can be told
//! from a moved value. The files are embedded, so the same comparison runs natively on the
//! nightly's three legs and in Node on `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-document-core --test container_members_golden
//! ```
//!
//! `CURVYO_UPDATE_GOLDEN=1` rewrites the list natively; the diff is reviewed line by line.

#![allow(clippy::unwrap_used, missing_docs)]

use std::fmt::Write as _;
use std::io::Read;
use std::sync::Arc;

use curvyo_document_core::{
    AdjustEntry, AdjustStep, AdjustmentsWrite, Affine, AssetHash, Document, NewImage, PAGES_PREFIX,
    RanStep, StepResult, THUMBNAIL_MEMBER, pack, with_pictures,
};
use sha2::{Digest, Sha256};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const GOLDEN: &str = include_str!("fixtures/container_members/members.txt");
const CONTENT_GOLDEN: &str = include_str!("fixtures/container_members/document_loro_content.txt");

/// The picture of the two image objects (a PNG of image-core's pixel fixtures).
const PICTURE: &[u8] = include_bytes!("../../curvyo-image-core/tests/fixtures/pixels/png_rgb8.png");
const JPEG: &[u8] =
    include_bytes!("../../curvyo-image-core/tests/fixtures/pixels/jpeg_baseline_420.jpg");
/// Three derived results, as the AI steps store them.
const DERIVED: [&[u8]; 3] = [
    include_bytes!("../../curvyo-image-core/tests/fixtures/adjust/upscale_stored_2x.png"),
    include_bytes!("../../curvyo-image-core/tests/fixtures/adjust/denoise_ai_stored.png"),
    include_bytes!("../../curvyo-image-core/tests/fixtures/adjust/mask_stored.png"),
];

fn step(kind: &str, fields: &[(&str, i64)]) -> AdjustStep {
    AdjustStep {
        kind: kind.to_owned(),
        enabled: true,
        fields: fields.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
    }
}

fn ran(step: AdjustStep, asset: AssetHash, size: u32) -> AdjustEntry {
    AdjustEntry::Ran(RanStep {
        step,
        result: StepResult {
            asset,
            model: "model".to_owned(),
            model_version: "1".to_owned(),
            input_hash: AssetHash::of(b"model"),
            width_px: size,
            height_px: size,
        },
    })
}

/// The project: two images (a PNG and a JPEG), the first with Levels, Denoise and three ran AI
/// steps with a derived PNG each.
fn project() -> Document {
    let d = Document::new(1);
    let ids = d
        .add_images(&[
            NewImage {
                bytes: Arc::from(PICTURE),
                placement: Affine::new(40.0, 0.0, 0.0, 30.0, 10.0, 20.0),
                name: "PNG".to_owned(),
            },
            NewImage {
                bytes: Arc::from(JPEG),
                placement: Affine::new(40.0, 0.0, 0.0, 30.0, 60.0, 20.0),
                name: "JPEG".to_owned(),
            },
        ])
        .unwrap();
    let hashes: Vec<_> = DERIVED
        .iter()
        .map(|bytes| d.insert_derived_asset(bytes).unwrap())
        .collect();
    let [up, dn, mask] = <[_; 3]>::try_from(hashes).unwrap();
    let stack = vec![
        ran(step("upscale", &[("factor", 2)]), up, 128),
        AdjustEntry::Step(step(
            "levels",
            &[("black_pct", 5), ("white_pct", 95), ("gamma_centi", 130)],
        )),
        ran(step("ai_denoise", &[("strength_pct", 50)]), dn, 64),
        AdjustEntry::Step(step("denoise", &[("strength_pct", 40), ("detail_pct", 60)])),
        ran(
            step(
                "remove_background",
                &[("softness_pct", 5), ("threshold_pct", 50)],
            ),
            mask,
            20,
        ),
    ];
    let write = AdjustmentsWrite {
        steps: Some(stack),
        ..AdjustmentsWrite::default()
    };
    assert!(d.edit_image_adjustments(ids[0], &write).unwrap());
    d
}

/// The members of a container: name to bytes.
fn members(zip: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    let mut out = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        if file.is_dir() {
            continue;
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        out.push((file.name().unwrap().into_owned(), bytes));
    }
    out.sort();
    out
}

/// `name length sha256` of every member except the thumbnail and the page pictures (see the header).
fn list(container: &[u8]) -> String {
    let mut text = String::new();
    for (name, bytes) in members(container) {
        if name == THUMBNAIL_MEMBER || name.starts_with(PAGES_PREFIX) {
            continue;
        }
        let digest = Sha256::digest(&bytes);
        let hex = digest.iter().fold(String::new(), |mut s, b| {
            write!(s, "{b:02x}").unwrap();
            s
        });
        writeln!(text, "{name} {} {hex}", bytes.len()).unwrap();
    }
    text
}

#[cfg(not(target_arch = "wasm32"))]
fn update(name: &str, text: &str) -> bool {
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_none() {
        return false;
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/container_members")
        .join(name);
    std::fs::write(path, text).unwrap();
    true
}

#[cfg(target_arch = "wasm32")]
fn update(_: &str, _: &str) -> bool {
    false
}

/// The deep value as text: maps in key order, every `f64` as its bits, so two values are the same
/// text exactly when every stored number is the same bit for bit.
fn dump(value: &loro::LoroValue, out: &mut String) {
    use loro::LoroValue as V;
    match value {
        V::Null => out.push_str("null"),
        V::Bool(flag) => write!(out, "{flag}").unwrap(),
        V::Double(number) => write!(out, "f64:{:016x}", number.to_bits()).unwrap(),
        V::I64(number) => write!(out, "{number}").unwrap(),
        V::String(text) => write!(out, "{:?}", text.as_str()).unwrap(),
        V::Binary(bytes) => {
            out.push_str("bin:");
            for byte in bytes.iter() {
                write!(out, "{byte:02x}").unwrap();
            }
        }
        V::List(items) => {
            out.push('[');
            for item in items.iter() {
                dump(item, out);
                out.push(',');
            }
            out.push(']');
        }
        V::Map(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for key in keys {
                write!(out, "{key:?}:").unwrap();
                dump(&map[key], out);
                out.push(',');
            }
            out.push('}');
        }
        V::Container(id) => write!(out, "container:{id:?}").unwrap(),
    }
}

/// `length sha256` of the dump of the deep value of the container's `document.loro`.
fn content(container: &[u8]) -> String {
    let (_, snapshot) = members(container)
        .into_iter()
        .find(|(name, _)| name == "document.loro")
        .unwrap();
    let doc = loro::LoroDoc::new();
    doc.import(&snapshot).unwrap();
    let mut text = String::new();
    dump(&doc.get_deep_value(), &mut text);
    let digest = Sha256::digest(text.as_bytes());
    let hex = digest.iter().fold(String::new(), |mut s, b| {
        write!(s, "{b:02x}").unwrap();
        s
    });
    format!("{} {hex}\n", text.len())
}

#[test]
fn every_member_but_the_two_pictures_is_the_committed_bytes() {
    let saved = pack(&project(), "0.1.0").unwrap();
    let now = list(&saved);
    if update("members.txt", &now) {
        return;
    }
    assert_eq!(now.lines().count(), GOLDEN.lines().count(), "{now}");
    for (got, want) in now.lines().zip(GOLDEN.lines()) {
        assert_eq!(got, want, "a member moved (name, length, SHA-256)");
    }
}

#[test]
fn document_loro_has_the_committed_content_every_number_bit_for_bit() {
    let now = content(&pack(&project(), "0.1.0").unwrap());
    if update("document_loro_content.txt", &now) {
        return;
    }
    assert_eq!(now, CONTENT_GOLDEN, "a stored value of document.loro moved");
}

#[test]
fn the_derived_pngs_and_both_originals_are_members() {
    let names: Vec<String> = members(&pack(&project(), "0.1.0").unwrap())
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    let derived = names
        .iter()
        .filter(|n| n.starts_with("assets/derived/"))
        .count();
    assert_eq!(derived, 3, "{names:?}");
    assert!(names.iter().any(|n| {
        n.starts_with("assets/")
            && std::path::Path::new(n)
                .extension()
                .is_some_and(|x| x == "png")
    }));
    assert!(names.iter().any(|n| {
        n.starts_with("assets/")
            && std::path::Path::new(n)
                .extension()
                .is_some_and(|x| x == "jpg")
    }));
}

#[test]
fn another_thumbnail_and_other_page_pictures_change_no_other_member() {
    let saved = pack(&project(), "0.1.0").unwrap();
    let plain = list(&saved);
    let png_a = DERIVED[0];
    let png_b = DERIVED[1];
    let with_a = with_pictures(&saved, Some(png_a), &[("p1".to_owned(), png_b.to_vec())]).unwrap();
    let with_b = with_pictures(&saved, Some(png_b), &[("p1".to_owned(), png_a.to_vec())]).unwrap();
    assert_ne!(with_a, with_b);
    assert!(members(&with_a).iter().any(|(n, _)| n == THUMBNAIL_MEMBER));
    assert_eq!(list(&with_a), plain);
    assert_eq!(list(&with_b), plain);
}
