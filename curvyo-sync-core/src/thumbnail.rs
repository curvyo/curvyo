//! The plaintext format of a document's sealed thumbnail blob (ADR 17n3 decision 3, note
//! 2026-12-22, `specs/yccg-cloud` criterion 46): `"CVTHUMB1" ‖ document id [16] ‖ png`.
//!
//! A reader checks a blob against it before it shows the picture.
//!
//! The PNG is the saved container's `thumbnail.png` (160 x 112) when it is at most
//! [`THUMBNAIL_BLOB_MAX`] bytes, else an 80 x 56 drawing of it the page makes, else none. The
//! list register `thumb` holds [`thumbnail_hash`] of it, so a reader knows whether its copy is
//! current without fetching.

use sha2::{Digest, Sha256};

/// The largest PNG a thumbnail blob carries (16 KiB).
pub const THUMBNAIL_BLOB_MAX: usize = 16_384;
/// What opens every thumbnail plaintext.
const MAGIC: &[u8; 8] = b"CVTHUMB1";
/// The eight bytes every PNG begins with.
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Whether `png` may be a thumbnail blob's picture: it begins with the PNG signature and is at
/// most [`THUMBNAIL_BLOB_MAX`] bytes.
#[must_use]
pub fn is_thumbnail_png(png: &[u8]) -> bool {
    png.starts_with(PNG_SIGNATURE) && png.len() <= THUMBNAIL_BLOB_MAX
}

/// The value of the list register `thumb`: the first 16 bytes of the PNG's SHA-256.
#[must_use]
pub fn thumbnail_hash(png: &[u8]) -> [u8; 16] {
    let digest = Sha256::digest(png);
    let mut hash = [0_u8; 16];
    hash.copy_from_slice(&digest[..16]);
    hash
}

/// The plaintext sealed for the thumbnail `png` of `document`; `None` when `png` is no
/// thumbnail picture ([`is_thumbnail_png`]), so nothing is sent.
#[must_use]
pub fn encode_thumbnail(document: [u8; 16], png: &[u8]) -> Option<Vec<u8>> {
    if !is_thumbnail_png(png) {
        return None;
    }
    let mut out = Vec::with_capacity(MAGIC.len() + 16 + png.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&document);
    out.extend_from_slice(png);
    Some(out)
}

/// The picture of an opened thumbnail plaintext of `document`: `None` (the placeholder) unless it
/// begins with the magic, names `document` and carries a thumbnail picture.
#[must_use]
pub fn decode_thumbnail(document: [u8; 16], plaintext: &[u8]) -> Option<&[u8]> {
    let rest = plaintext.strip_prefix(MAGIC.as_slice())?;
    let png = rest.strip_prefix(document.as_slice())?;
    is_thumbnail_png(png).then_some(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(len: usize) -> Vec<u8> {
        let mut bytes = PNG_SIGNATURE.to_vec();
        bytes.resize(len, 7);
        bytes
    }

    #[test]
    fn a_picture_round_trips_under_its_document() {
        let picture = png(400);
        let sealed = encode_thumbnail([3; 16], &picture).unwrap();
        assert_eq!(&sealed[..8], b"CVTHUMB1");
        assert_eq!(&sealed[8..24], &[3; 16]);
        assert_eq!(decode_thumbnail([3; 16], &sealed), Some(picture.as_slice()));
    }

    #[test]
    fn the_limit_is_16_kib_inclusive() {
        assert!(encode_thumbnail([1; 16], &png(THUMBNAIL_BLOB_MAX)).is_some());
        assert!(encode_thumbnail([1; 16], &png(THUMBNAIL_BLOB_MAX + 1)).is_none());
    }

    #[test]
    fn a_blob_of_another_document_a_non_png_or_an_oversized_one_is_refused() {
        let sealed = encode_thumbnail([3; 16], &png(100)).unwrap();
        assert_eq!(decode_thumbnail([4; 16], &sealed), None, "another document");
        let mut not_png = b"CVTHUMB1".to_vec();
        not_png.extend_from_slice(&[3; 16]);
        not_png.extend_from_slice(b"GIF89a....");
        assert_eq!(
            decode_thumbnail([3; 16], &not_png),
            None,
            "no PNG signature"
        );
        let mut big = b"CVTHUMB1".to_vec();
        big.extend_from_slice(&[3; 16]);
        big.extend_from_slice(&png(THUMBNAIL_BLOB_MAX + 1));
        assert_eq!(decode_thumbnail([3; 16], &big), None, "over 16 KiB");
        assert_eq!(decode_thumbnail([3; 16], b"CVTHUMB0"), None, "no magic");
        assert!(encode_thumbnail([3; 16], b"not a png").is_none());
    }

    #[test]
    fn the_hash_is_the_first_16_bytes_of_sha_256() {
        // SHA-256("") = e3b0c442 98fc1c14 9afbf4c8 996fb924 ...
        assert_eq!(
            thumbnail_hash(b""),
            [
                0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f,
                0xb9, 0x24
            ]
        );
    }
}
