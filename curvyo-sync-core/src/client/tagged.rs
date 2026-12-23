//! A workspace session's side of protocol 5's stream tags (ADR 17n3 notes 2026-12-22, plan C2.2):
//! tagged pushes once the room is known to be tagged, tagged records checked against their sealed
//! stream id, per-stream snapshots, and the conversion of an untagged room.
//!
//! A session sends tags only while the room is known to be tagged: it received a tagged record or
//! snapshot, or the relay stored its own conversion (the `Pong` after it came with no `Nack`).
//! Until then it pushes untagged records, which every room accepts and every reader receives, so
//! a device that missed the conversion loses nothing; its next due snapshot converts again.

use curvyo_crypto_core::EnvelopeKind;

use super::streams::StreamBook;
use super::{ClientSession, SessionError, SessionEvent, State};
use crate::frame::{ClientFrame, PROTOCOL_VERSION, RecordKind, StreamTag};
use crate::stream_tag::stream_tag;
use crate::workspace_stream::{
    StreamEntry, decode_inner_record, encode_snapshot_stream, split_snapshot,
};

/// One stream's sealed snapshot parts waiting for the connection.
pub(super) struct TaggedUpload {
    tag: StreamTag,
    covers_seq: u64,
    envelopes: Vec<Vec<u8>>,
}

/// The session's knowledge of the room's tagged streams.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // Four independent facts, each set on its own event.
pub(super) struct TaggedState {
    pub(super) book: StreamBook,
    /// The room holds tagged data, as far as this session learnt it.
    pub(super) known: bool,
    /// The host's stored flag said so ([`ClientSession::assume_tagged`]).
    assumed: bool,
    /// A conversion went out and its verdict `Pong` has not come.
    conversion_sent: bool,
    /// Whether the relay fault was shown this session.
    fault_shown: bool,
    /// Stream snapshots waiting for the connection, in upload order.
    pub(super) pending: Vec<TaggedUpload>,
}

impl ClientSession {
    /// Whether this session's snapshots go per stream: a workspace room's session whose
    /// connection speaks protocol 5. Then [`SessionEvent::SnapshotDue`] asks for a conversion and
    /// [`SessionEvent::StreamSnapshotDue`] for one stream (ADR 17n3 notes 2026-12-22).
    #[must_use]
    pub fn tags_streams(&self) -> bool {
        self.workspace_snapshot.is_some() && self.protocol >= PROTOCOL_VERSION
    }

    /// Whether the room is known to hold tagged data (criterion 41 d: converted, or made by a
    /// version 5 device).
    #[must_use]
    pub fn is_tagged(&self) -> bool {
        self.knows_tagged()
    }

    /// The host's stored knowledge that the room is tagged (local sync state; nothing stored
    /// means unknown, and this is not called): in all mode pushes and stream snapshots go tagged
    /// from now on, as after a tagged record. A subset session ignores it: its list's fetch at
    /// every `Welcome` shows a tagged room, and a `Nack{tagged}` covers an untagged push before
    /// that (architect review 2 of c2, should 2).
    /// A stale or wrong value (a server restored from a backup made before the conversion, a
    /// move to an older copy) tags the room early: the relay closes every protocol 1 to 4
    /// connection to it and refuses them from then on; nothing of the room is lost.
    pub fn assume_tagged(&mut self) {
        self.tagged.assumed = true;
    }

    /// Whether this session sends tags: it learnt the room is tagged, or the host's flag says
    /// so and the session is not in subset mode.
    pub(super) fn knows_tagged(&self) -> bool {
        self.tagged.known || (self.tagged.assumed && !self.subset_asked())
    }

    /// The sequence through which this session holds the tagged stream `stream`: delivered
    /// records and snapshots and own pushes the relay acknowledged ("stored means acknowledged"),
    /// never a push alone; 0 for a stream it never saw.
    #[must_use]
    pub fn stream_cursor(&self, stream: [u8; 16]) -> u64 {
        self.tagged.book.cursor(&stream_tag(self.room, stream))
    }

    /// Queues an update or asset of the workspace stream `stream` (an inner record, ADR 0037
    /// decision 5) like [`push`](Self::push); it goes out tagged once the room is known to be
    /// tagged.
    ///
    /// # Errors
    /// As [`push`](Self::push).
    pub fn push_stream(
        &mut self,
        kind: RecordKind,
        stream: [u8; 16],
        plaintext: Vec<u8>,
    ) -> Result<u64, SessionError> {
        self.push_item(kind, Some(stream), plaintext)
    }

    /// Uploads one snapshot per entry, each the snapshot stream v1 with exactly that entry, sealed
    /// and tagged with its stream's tag, covering every record up to `covers_seq`. With
    /// `convert`, an untagged snapshot with no entry follows, covering the same records: that is
    /// the conversion of an untagged room, or its repetition (ADR 17n3 notes 2026-12-22). The
    /// caller's replica holds every record and own acknowledged push up to `covers_seq`.
    ///
    /// # Errors
    /// `NoKey` without the current key; `TooLarge` for a part over the message limit; `NotWhole`
    /// for a conversion or a stream not held whole in subset mode; `Ended`; nothing is sent then.
    pub fn upload_stream_snapshots(
        &mut self,
        entries: &[StreamEntry],
        covers_seq: u64,
        convert: bool,
    ) -> Result<(), SessionError> {
        if self.state == State::Ended {
            return Err(SessionError::Ended);
        }
        let subset = self.is_subset();
        let whole = self.subset_whole_tags();
        let partial = entries
            .iter()
            .any(|e| !whole.contains(&stream_tag(self.room, e.stream)));
        if subset && (convert || partial) {
            return Err(SessionError::NotWhole);
        }
        let mut uploads = Vec::with_capacity(entries.len());
        let mut sealed_bytes = 0_u64;
        for entry in entries {
            let id = self.fresh_snapshot_id();
            let parts = split_snapshot(&encode_snapshot_stream(core::slice::from_ref(entry)), id);
            let envelopes = self.seal_parts(&parts)?;
            sealed_bytes += envelopes.iter().map(|e| e.len() as u64).sum::<u64>();
            let plain = parts.iter().map(|p| p.len() as u64).sum::<u64>();
            uploads.push((entry.stream, plain, envelopes));
        }
        let zero = if convert {
            let id = self.fresh_snapshot_id();
            let parts = split_snapshot(&encode_snapshot_stream(&[]), id);
            let envelopes = self.seal_parts(&parts)?;
            sealed_bytes += envelopes.iter().map(|e| e.len() as u64).sum::<u64>();
            Some((parts.iter().map(|p| p.len() as u64).sum::<u64>(), envelopes))
        } else {
            None
        };
        let mut queued = Vec::with_capacity(uploads.len());
        for (stream, plain, envelopes) in uploads {
            let tag = stream_tag(self.room, stream);
            self.tagged.book.uploaded(tag, stream, covers_seq, plain);
            queued.push(TaggedUpload {
                tag,
                covers_seq,
                envelopes,
            });
        }
        self.snapshot_len = sealed_bytes;
        let zero = zero.map(|(plain, envelopes)| {
            self.since_snapshot = (0, 0);
            self.snapshot_asked = false;
            self.snapshot_refused = None;
            self.workspace_snapshot = Some(plain);
            (covers_seq, envelopes)
        });
        if self.is_online() {
            for upload in queued {
                self.send_tagged_parts(upload);
            }
            if let Some((covers, envelopes)) = zero {
                self.send_parts(covers, envelopes);
                self.conversion_out();
            }
            self.snapshot_sent();
        } else {
            if zero.is_some() {
                self.tagged.pending.clear();
            }
            self.tagged
                .pending
                .retain(|old| queued.iter().all(|new| new.tag != old.tag));
            self.tagged.pending.extend(queued);
            if zero.is_some() {
                self.pending_parts = zero;
            }
        }
        Ok(())
    }

    /// Sends the stream snapshots that waited for the connection; a conversion's untagged
    /// snapshot follows them (`send_pending_snapshot`).
    pub(super) fn send_pending_tagged(&mut self) {
        for upload in core::mem::take(&mut self.tagged.pending) {
            self.send_tagged_parts(upload);
        }
    }

    fn send_tagged_parts(&mut self, upload: TaggedUpload) {
        let count = upload.envelopes.len();
        for (index, envelope) in (0_u32..).zip(upload.envelopes) {
            self.send(&ClientFrame::TaggedSnapshotPart {
                tag: upload.tag,
                covers_seq: upload.covers_seq,
                index,
                last: index as usize + 1 == count,
                envelope,
            });
        }
    }

    /// A conversion's last frame went out: the `Pong` of the `Ping` after it is its verdict.
    pub(super) fn conversion_out(&mut self) {
        if self.tags_streams() {
            self.tagged.conversion_sent = true;
            self.send_verdict_ping();
        }
    }

    /// `Nack{tagged}`: the room is tagged and the push `client_id` went out untagged, so the relay
    /// did not store it (a session that restarted into a tagged room, or was online while another
    /// device converted it). The room is tagged from now on and the push goes out again at once,
    /// under its stream's tag. `false` for a push that names no stream (not an inner record),
    /// which waits like one the relay could not store.
    pub(super) fn tagged_nack(&mut self, client_id: u64) -> bool {
        if !self.tags_streams() {
            return false;
        }
        let Some(item) = self.outbox.get_mut(&client_id) else {
            return true;
        };
        // A push queued without its stream (`push`) names it in its inner header.
        if item.stream.is_none() {
            item.stream = decode_inner_record(&item.plaintext)
                .ok()
                .map(|(header, _)| header.stream);
        }
        if item.stream.is_none() {
            return false;
        }
        item.sent = false;
        item.sent_at = None;
        item.nonces.clear();
        self.tagged.known = true;
        // A push that cannot be sealed now waits for the next flush.
        let _ = self.flush();
        true
    }

    /// The verdict `Pong`: no `Nack` came before it, so the relay stored the conversion and the
    /// room is tagged.
    pub(super) fn conversion_ponged(&mut self) {
        if core::mem::take(&mut self.tagged.conversion_sent) {
            self.tagged.known = true;
        }
    }

    /// A snapshot was refused (`Nack{0}`), or the link was lost before the verdict: the
    /// conversion counts as not stored, and the streams asked are asked again when due.
    pub(super) fn tagged_snapshot_not_stored(&mut self) {
        self.tagged.conversion_sent = false;
        self.tagged.book.not_stored();
    }

    /// The streams whose snapshot is due, each asked of the app once (tagged rooms only). In all
    /// mode a snapshot covers the room cursor; in subset mode only a stream whose fetch ended is
    /// asked, covering that stream's own cursor (architect review 1 of c2, B).
    pub(super) fn check_stream_snapshots(&mut self) {
        if !self.tags_streams() || !self.knows_tagged() || !self.is_online() {
            return;
        }
        let subset = self.is_subset();
        let room_cursor = self.cursor();
        let whole: Vec<StreamTag> = self.subset_whole_tags();
        let due = self
            .tagged
            .book
            .take_due(|tag| !subset || whole.contains(tag));
        for (stream, cursor) in due {
            let covers_seq = if subset { cursor } else { room_cursor };
            self.event(SessionEvent::StreamSnapshotDue { stream, covers_seq });
        }
    }

    /// Whether this session may build a whole snapshot or a conversion: it holds every stream
    /// (all mode). A subset session never does: its empty untagged snapshot would prune every
    /// untagged record (architect review 1 of c2, A).
    pub(super) fn may_snapshot_whole(&self) -> bool {
        !self.is_subset()
    }

    /// One record of a tagged stream, in order: opened and checked against its sealed stream id.
    pub(super) fn deliver_tagged(
        &mut self,
        tag: StreamTag,
        seq: u64,
        kind: RecordKind,
        envelope: &[u8],
    ) {
        let envelope_kind = match kind {
            RecordKind::Update => EnvelopeKind::Update,
            RecordKind::Asset => EnvelopeKind::Asset,
            RecordKind::Snapshot => EnvelopeKind::Snapshot,
        };
        let Ok(opened) = self.keys.open(envelope, envelope_kind) else {
            self.record_rejected(seq);
            return;
        };
        let len = envelope.len() as u64;
        // A subset session counted the bytes for its progress before (`deliver_pending`).
        if kind == RecordKind::Snapshot {
            self.tagged.book.snapshot_part(tag, seq, len);
        } else {
            let Ok((header, _)) = decode_inner_record(&opened.plaintext) else {
                self.record_rejected(seq);
                return;
            };
            if stream_tag(self.room, header.stream) != tag {
                self.note_relay_fault();
                return;
            }
            self.tagged.book.learn(tag, header.stream);
            self.tagged.book.record(tag, seq, len);
        }
        self.event(SessionEvent::StreamRemote {
            tag,
            seq,
            kind,
            bytes: opened.plaintext,
        });
    }

    /// A record, snapshot entry or blob came under a tag that is not its sealed stream's: it is
    /// dropped as a relay fault, and the maker is told once per session. The app calls this for a
    /// snapshot entry it reassembled ([`TaggedSnapshots`](crate::TaggedSnapshots)).
    pub fn note_relay_fault(&mut self) {
        if !core::mem::replace(&mut self.tagged.fault_shown, true) {
            self.event(SessionEvent::RelayFault);
        }
    }
}
