//! A workspace session's thumbnail blob traffic with the relay (protocol 5, ADR 17n3 decision 3,
//! note 2026-12-22, `specs/yccg-cloud` criteria 46, 48, 64).
//!
//! A save puts its sealed thumbnail; a workspace's thumbnails are fetched in tag order.
//!
//! A put waits apart from the outbox, at most one per document (a newer one replaces it), and
//! goes out before every outbox item of the same flush, so the `BlobPut` precedes the list push
//! that writes the `thumb` register. It is sent only while the room is known to be tagged on a
//! protocol 5 connection: a blob makes a room tagged, which a device's own put must never do
//! ahead of the conversion. It never counts as an unsent edit; a refused one is dropped (the next
//! save sends it again, ux-notes 20.10).

use std::collections::BTreeMap;

use curvyo_crypto_core::EnvelopeKind;

use super::{ClientSession, SessionError, SessionEvent, State};
use crate::frame::{BLOB_GET_MAX, ClientFrame, StreamTag};
use crate::stream_tag::thumbnail_tag;
use crate::thumbnail::{decode_thumbnail, encode_thumbnail};

/// One thumbnail put waiting for the relay's `BlobStored`.
struct ThumbPut {
    client_id: u64,
    plaintext: Vec<u8>,
    sent: bool,
}

/// The session's thumbnail puts and the tags its `BlobGet`s asked for.
#[derive(Default)]
pub(super) struct Thumbnails {
    /// By the blob's tag.
    puts: BTreeMap<StreamTag, ThumbPut>,
    /// Tags asked and not answered yet, with their document.
    asked: BTreeMap<StreamTag, [u8; 16]>,
}

impl ClientSession {
    /// Queues the thumbnail `png` of the workspace document `document`, sealed as an asset
    /// envelope of the room (`"CVTHUMB1" ‖ document ‖ png`) and put under
    /// `thumbnail_tag(room, document)`; it replaces an earlier one of the document not yet stored.
    /// Call it before the list push that writes the `thumb` register. `false` and nothing queued
    /// when `png` is no thumbnail picture (`is_thumbnail_png`) or this is no workspace session.
    ///
    /// # Errors
    /// `Ended`.
    pub fn put_thumbnail(&mut self, document: [u8; 16], png: &[u8]) -> Result<bool, SessionError> {
        if self.state == State::Ended {
            return Err(SessionError::Ended);
        }
        let Some(plaintext) = encode_thumbnail(document, png) else {
            return Ok(false);
        };
        if self.workspace_snapshot.is_none() {
            return Ok(false);
        }
        let client_id = self.next_client_id;
        self.next_client_id += 1;
        let tag = thumbnail_tag(self.room, document);
        self.thumbnails.puts.insert(
            tag,
            ThumbPut {
                client_id,
                plaintext,
                sent: false,
            },
        );
        self.send_thumbnails();
        Ok(true)
    }

    /// How many thumbnail puts wait for the relay.
    #[must_use]
    pub fn thumbnail_puts_waiting(&self) -> usize {
        self.thumbnails.puts.len()
    }

    /// Asks for the thumbnails of `documents` not asked already, in ascending tag order and at
    /// most [`BLOB_GET_MAX`] per `BlobGet` (Frage 1hhm B: the order does not depend on the rows
    /// shown); each answer is a [`SessionEvent::Thumbnail`]. Returns the documents asked now
    /// (none on a connection below protocol 5 or outside a workspace session). A lost connection drops the
    /// open questions: ask again once online.
    ///
    /// # Errors
    /// `Offline` while not online (nothing is queued); `Ended`.
    pub fn fetch_thumbnails(
        &mut self,
        documents: &[[u8; 16]],
    ) -> Result<Vec<[u8; 16]>, SessionError> {
        if self.state == State::Ended {
            return Err(SessionError::Ended);
        }
        if !self.is_online() {
            return Err(SessionError::Offline);
        }
        if !self.tags_streams() {
            return Ok(Vec::new());
        }
        let mut tags: Vec<(StreamTag, [u8; 16])> = documents
            .iter()
            .map(|document| (thumbnail_tag(self.room, *document), *document))
            .filter(|(tag, _)| !self.thumbnails.asked.contains_key(tag))
            .collect();
        tags.sort_unstable();
        tags.dedup_by_key(|(tag, _)| *tag);
        for chunk in tags.chunks(BLOB_GET_MAX) {
            self.send(&ClientFrame::BlobGet {
                tags: chunk.iter().map(|(tag, _)| *tag).collect(),
            });
        }
        let asked = tags.iter().map(|(_, document)| *document).collect();
        self.thumbnails.asked.extend(tags);
        Ok(asked)
    }

    /// Sends every waiting put while the room is known to be tagged on a protocol 5 connection.
    pub(super) fn send_thumbnails(&mut self) {
        if !self.is_online()
            || self.full_hold.is_some()
            || !(self.tags_streams() && self.knows_tagged())
        {
            return;
        }
        let waiting: Vec<StreamTag> = self
            .thumbnails
            .puts
            .iter()
            .filter(|(_, put)| !put.sent)
            .map(|(tag, _)| *tag)
            .collect();
        for tag in waiting {
            let Some(put) = self.thumbnails.puts.get(&tag) else {
                continue;
            };
            let client_id = put.client_id;
            let plaintext = put.plaintext.clone();
            // No current key: it waits for the next flush.
            let Ok(Some(envelope)) = self.keys.seal(EnvelopeKind::Asset, &plaintext) else {
                return;
            };
            self.send(&ClientFrame::BlobPut {
                client_id,
                tag,
                envelope,
            });
            if let Some(put) = self.thumbnails.puts.get_mut(&tag) {
                put.sent = true;
            }
        }
    }

    /// `BlobStored`: the put is done.
    pub(super) fn on_blob_stored(&mut self, client_id: u64) {
        self.thumbnails
            .puts
            .retain(|_, put| put.client_id != client_id);
    }

    /// A `Nack` of a thumbnail put: dropped, nothing else is held; whether it was one.
    pub(super) fn thumbnail_nacked(&mut self, client_id: u64) -> bool {
        let before = self.thumbnails.puts.len();
        self.on_blob_stored(client_id);
        self.thumbnails.puts.len() < before
    }

    /// A `Blob`: the picture of the document asked for under `tag`, checked; an answer nobody
    /// asked for is dropped.
    pub(super) fn on_blob(&mut self, tag: StreamTag, envelope: Option<&[u8]>) {
        let Some(document) = self.thumbnails.asked.remove(&tag) else {
            return;
        };
        let png = envelope
            .and_then(|envelope| self.keys.open(envelope, EnvelopeKind::Asset).ok())
            .and_then(|opened| decode_thumbnail(document, &opened.plaintext).map(<[u8]>::to_vec));
        self.event(SessionEvent::Thumbnail { document, png });
    }

    /// The connection is lost: puts go again on the next one, questions are dropped.
    pub(super) fn thumbnails_lost(&mut self) {
        for put in self.thumbnails.puts.values_mut() {
            put.sent = false;
        }
        self.thumbnails.asked.clear();
    }
}
