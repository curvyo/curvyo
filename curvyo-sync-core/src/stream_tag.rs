//! The clear stream tag of a record, snapshot or blob (ADR 17n3 decision 1 and note 2026-12-22):
//! `SHA-256("curvyo-stream-tag-v1" ‖ room id ‖ stream)[0..16]`, computed by clients; the relay
//! sees 16 opaque bytes and never the stream id, which stays sealed.

use sha2::{Digest, Sha256};

use crate::frame::{RoomId, StreamTag};

/// The label that opens every tag's hash input.
const LABEL: &[u8] = b"curvyo-stream-tag-v1";
/// What precedes a document id in the stream of its thumbnail blob.
const THUMB: &[u8] = b"thumb";

fn hash_tag(room: RoomId, stream: &[u8]) -> StreamTag {
    let mut hash = Sha256::new();
    hash.update(LABEL);
    hash.update(room.0);
    hash.update(stream);
    let digest = hash.finalize();
    let mut tag = StreamTag::default();
    tag.copy_from_slice(&digest[..16]);
    tag
}

/// The tag of a stream of `room` named by its 16-byte id: a document's id, or the workspace's id
/// for its list (ADR 0037 decision 5). Label and room are of fixed length, so the stream's bytes
/// end the input unambiguously.
#[must_use]
pub fn stream_tag(room: RoomId, stream: [u8; 16]) -> StreamTag {
    hash_tag(room, &stream)
}

/// The tag of the thumbnail blob of `document` in `room`: the stream `"thumb" ‖ document id`
/// (21 bytes).
#[must_use]
pub fn thumbnail_tag(room: RoomId, document: [u8; 16]) -> StreamTag {
    let mut stream = THUMB.to_vec();
    stream.extend_from_slice(&document);
    hash_tag(room, &stream)
}
