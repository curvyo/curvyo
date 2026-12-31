//! A saved project is the same bytes on every system: the zip's host byte is Unix (3), not the
//! `Dos` the zip crate writes by default on Windows (ADR vtqk, `specs/s3ax-same-bytes-everywhere`).

#![allow(clippy::unwrap_used, reason = "a test asserts by panicking")]

use curvyo_document_core::{Document, pack, pack_recovery, pack_snapshot};

/// The host byte ("version made by") of every central-directory entry of `zip`.
fn host_bytes(zip: &[u8]) -> Vec<u8> {
    zip.windows(4)
        .enumerate()
        .filter(|(_, w)| *w == b"PK\x01\x02")
        .map(|(i, _)| zip[i + 5])
        .collect()
}

#[test]
fn every_member_of_every_container_names_unix_as_its_host() {
    let document = Document::new(1);
    for bytes in [
        pack(&document, "0.1.0").unwrap(),
        pack_snapshot(&document, "0.1.0").unwrap(),
        pack_recovery(&document, "0.1.0").unwrap(),
    ] {
        let hosts = host_bytes(&bytes);
        assert!(hosts.len() >= 3, "{hosts:?}");
        assert!(hosts.iter().all(|h| *h == 3), "{hosts:?}");
    }
}
