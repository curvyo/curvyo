//! A container with Deflated and Stored members is the same bytes on every system and in every build
//! (ADR vtqk decision 15 (c)): the SHA-256 of an archive built through the entry helper from fixed
//! members. A zip, flate2 or zlib-rs bump that moves it is a reviewed change that regenerates the
//! value (Frage 7ngj A). The font folder archive (`zip_entry::folder_zip`) goes through the same entry
//! helper; the catalogue's `stitch_sha256` in `curvyo-stitchfonts-ctl` (test `catalogue_e15`) pins a
//! different archive, a real font folder, and is not this golden.

#![allow(clippy::unwrap_used, reason = "a test asserts by panicking")]

use std::fmt::Write as _;
use std::io::{Cursor, Write};

use curvyo_document_core::zip_entry::start_entry;
use sha2::{Digest, Sha256};
use zip::{CompressionMethod, ZipWriter};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        write!(out, "{byte:02x}").unwrap();
        out
    })
}

/// A compressible JSON-like text, long enough for deflate to choose a real block.
fn text() -> Vec<u8> {
    let mut text = String::new();
    for n in 0..400 {
        writeln!(
            text,
            "{{\"id\":{n},\"x\":{}.5,\"name\":\"member {n}\"}}",
            n * 7
        )
        .unwrap();
    }
    text.into_bytes()
}

fn container() -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    start_entry(&mut writer, "manifest.json", CompressionMethod::Deflated).unwrap();
    writer.write_all(&text()).unwrap();
    start_entry(&mut writer, "document.json", CompressionMethod::Deflated).unwrap();
    writer.write_all(b"{}").unwrap();
    start_entry(&mut writer, "assets/aa.png", CompressionMethod::Stored).unwrap();
    writer.write_all(b"\x89PNG\r\n\x1a\nnot a picture").unwrap();
    writer.finish().unwrap().into_inner()
}

#[test]
fn a_container_with_deflated_and_stored_members_hashes_to_the_committed_value() {
    let bytes = container();
    assert_eq!(bytes, container(), "the same members give the same bytes");
    assert_eq!(
        hex(&Sha256::digest(&bytes)),
        "d23338a8055fc8ef922e7575d90e8ea9963c1b635edcc4255d68de7b0bd448aa"
    );
}
