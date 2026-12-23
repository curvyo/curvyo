//! A room's tagged streams of protocol 5 (ADR 17n3 and ADR 0031 notes 2026-12-22): the catch-up
//! of an all-mode connection, `Fetch` of a subset connection, tagged pushes and snapshot parts,
//! blobs, and the switch to tagged mode that closes connections of protocol 1 to 4.

use std::collections::{BTreeMap, BTreeSet};

use curvyo_crypto_core::EnvelopeKind;

use super::bodies::{StoredRead, StreamTag, length_of};
use super::quota::Allowance;
use super::room::{Handled, RoomLog};
use super::room_snapshot::Part;
use super::{RelayOutput, StoreOp};
use crate::frame::{
    BLOB_ENVELOPE_MAX, ClientFrame, ConnectionId, FETCH_TAGS_MAX, PROTOCOL_VERSION, RefusalReason,
    RelayFrame,
};

/// Whether a snapshot covering `covers` goes to a cursor at `since`: a fresh cursor (0) or one
/// before it.
fn snapshot_due_for(since: u64, covers: u64) -> bool {
    since == 0 || since < covers
}

/// What an admitted connection receives (ADR 17n3 note 2026-12-22).
#[derive(Debug, Clone)]
pub(super) struct View {
    /// The protocol of its `Hello`.
    pub(super) protocol: u16,
    /// `None` in all mode (every stream); in subset mode the tags it fetched (the untagged part
    /// always comes live).
    pub(super) fetched: Option<BTreeSet<StreamTag>>,
}

impl View {
    /// Whether a live record of stream `tag` goes to this connection.
    pub(super) fn wants(&self, tag: &StreamTag) -> bool {
        if *tag == StreamTag::default() {
            return true;
        }
        self.protocol >= PROTOCOL_VERSION
            && self.fetched.as_ref().is_none_or(|set| set.contains(tag))
    }
}

impl RoomLog {
    /// Sends a record of stream `tag` to every admitted connection but `except` that receives
    /// the stream.
    pub(super) fn broadcast_stream(
        &self,
        except: Option<ConnectionId>,
        tag: &StreamTag,
        frame: &RelayFrame,
        out: &mut Vec<RelayOutput>,
    ) {
        for &connection in self.online.keys() {
            let wanted = self
                .views
                .get(&connection)
                .is_none_or(|view| view.wants(tag));
            if Some(connection) != except && wanted {
                out.push(RelayOutput::Send {
                    connection,
                    frame: frame.clone(),
                });
            }
        }
    }

    /// All mode: the untagged snapshot and each tagged stream's snapshot after the cursor, then
    /// every live record after the cursor in sequence order (a stream whose snapshot went out:
    /// its records after the snapshot).
    pub(super) fn catch_up_all(
        &self,
        connection: ConnectionId,
        since: u64,
        out: &mut Vec<RelayOutput>,
    ) {
        let mut reads = Vec::new();
        let zero = StreamTag::default();
        let mut zero_after = since;
        if let Some((covers, parts)) = self.snapshots.current()
            && snapshot_due_for(since, *covers)
        {
            reads.extend(part_reads(&zero, *covers, parts.len()));
            zero_after = *covers;
        }
        let mut sent = BTreeSet::new();
        for (tag, (covers, parts)) in self.streams.stored() {
            if snapshot_due_for(since, *covers) {
                reads.extend(part_reads(tag, *covers, parts.len()));
                sent.insert(*tag);
            }
        }
        self.records.reads_after(
            |tag| {
                Some(if *tag == zero {
                    zero_after
                } else if sent.contains(tag) {
                    since.max(self.streams.covers(tag))
                } else {
                    since
                })
            },
            &mut reads,
        );
        self.send_reads(connection, reads, out);
    }

    /// A frame of protocol 5 from an admitted connection of protocol 5 (the relay checked it).
    pub(super) fn handle_tagged(
        &mut self,
        connection: ConnectionId,
        frame: ClientFrame,
        allowance: Allowance,
        out: &mut Vec<RelayOutput>,
    ) -> Result<Handled, RefusalReason> {
        match frame {
            ClientFrame::TaggedPush {
                client_id,
                kind,
                tag,
                envelope,
            } => self.on_push(connection, client_id, (kind, tag), envelope, out)?,
            ClientFrame::TaggedSnapshotPart {
                tag,
                covers_seq,
                index,
                last,
                envelope,
            } => {
                if tag == StreamTag::default() {
                    return Err(RefusalReason::Protocol);
                }
                let part = Part {
                    covers_seq,
                    index,
                    last,
                    envelope,
                };
                return self.on_snapshot_part(connection, tag, part, allowance, out);
            }
            ClientFrame::Fetch { streams } => self.on_fetch(connection, &streams, out)?,
            ClientFrame::BlobPut {
                client_id,
                tag,
                envelope,
            } => self.on_blob_put(connection, client_id, tag, envelope, out)?,
            ClientFrame::BlobGet { tags } => self.on_blob_get(connection, &tags, out),
            _ => return Err(RefusalReason::Protocol),
        }
        Ok(Handled::Done)
    }

    /// `Fetch` adds streams to a subset connection: per stream, in the frame's order, its newest
    /// snapshot after the given cursor, then its records after it; live records of the stream
    /// follow. The records are read in one pass over the room's live records. An all-mode
    /// connection may not fetch, and a connection's fetched set stays below the room's stored
    /// streams plus [`FETCH_TAGS_MAX`] and the untagged part (architect review 1 of c2, should 4).
    fn on_fetch(
        &mut self,
        connection: ConnectionId,
        streams: &[(StreamTag, u64)],
        out: &mut Vec<RelayOutput>,
    ) -> Result<(), RefusalReason> {
        let cap = self.streams.stored().count() + FETCH_TAGS_MAX + 1;
        let fetched = self
            .views
            .get_mut(&connection)
            .and_then(|view| view.fetched.as_mut())
            .ok_or(RefusalReason::Protocol)?;
        fetched.extend(streams.iter().map(|(tag, _)| *tag));
        if fetched.len() > cap {
            return Err(RefusalReason::Protocol);
        }
        let zero = StreamTag::default();
        // Per stream of the frame (the first naming of a tag counts): its snapshot's reads and
        // the cursor its records start after.
        let mut order: BTreeMap<StreamTag, usize> = BTreeMap::new();
        let mut per_stream: Vec<(Vec<StoredRead>, u64)> = Vec::new();
        for (tag, since) in streams {
            if order.contains_key(tag) {
                continue;
            }
            let current = if *tag == zero {
                self.snapshots.current()
            } else {
                self.streams.stream(tag).and_then(|s| s.current())
            };
            let mut reads = Vec::new();
            let mut after = *since;
            if let Some((covers, parts)) = current
                && snapshot_due_for(*since, *covers)
            {
                reads.extend(part_reads(tag, *covers, parts.len()));
                after = *covers;
            }
            order.insert(*tag, per_stream.len());
            per_stream.push((reads, after));
        }
        let mut records = Vec::new();
        self.records
            .reads_after(|tag| order.get(tag).map(|i| per_stream[*i].1), &mut records);
        for read in records {
            let tag = match &read {
                StoredRead::TaggedRecord { tag, .. } => *tag,
                _ => zero,
            };
            if let Some(i) = order.get(&tag) {
                per_stream[*i].0.push(read);
            }
        }
        let reads = per_stream
            .into_iter()
            .flat_map(|(reads, _)| reads)
            .collect();
        self.send_reads(connection, reads, out);
        Ok(())
    }

    /// Stores or replaces the blob of `tag` (a sealed asset envelope of this room) and answers
    /// `BlobStored`; the relay checked the rate and the quota.
    fn on_blob_put(
        &mut self,
        connection: ConnectionId,
        client_id: u64,
        tag: StreamTag,
        envelope: Vec<u8>,
        out: &mut Vec<RelayOutput>,
    ) -> Result<(), RefusalReason> {
        if tag == StreamTag::default() {
            return Err(RefusalReason::Protocol);
        }
        if envelope.len() > BLOB_ENVELOPE_MAX {
            return Err(RefusalReason::TooLarge);
        }
        self.check_envelope(&envelope, EnvelopeKind::Asset)?;
        self.streams.put_blob(tag, length_of(&envelope));
        out.push(RelayOutput::Store(StoreOp::Blob {
            room: self.room,
            tag,
            envelope,
        }));
        out.push(RelayOutput::Send {
            connection,
            frame: RelayFrame::BlobStored { client_id },
        });
        self.become_tagged(out);
        Ok(())
    }

    /// One `Blob` per asked tag, in the order asked: the stored envelope read from the store, or
    /// an absent one.
    fn on_blob_get(
        &self,
        connection: ConnectionId,
        tags: &[StreamTag],
        out: &mut Vec<RelayOutput>,
    ) {
        let mut reads = Vec::new();
        for tag in tags {
            if self.streams.blob(tag).is_some() {
                reads.push(StoredRead::Blob { tag: *tag });
                continue;
            }
            self.send_reads(connection, std::mem::take(&mut reads), out);
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Blob {
                    tag: *tag,
                    envelope: None,
                },
            });
        }
        self.send_reads(connection, reads, out);
    }

    /// The bytes a blob of `len` bytes for `tag` adds to the room (a replaced blob's bytes go).
    pub(super) fn blob_growth(&self, tag: &StreamTag, len: u64) -> (u64, u64) {
        let old = self.streams.blob(tag).map_or(0, u64::from);
        (self.used().saturating_sub(old), len)
    }

    /// The room holds tagged data now: every connection of protocol 1 to 4 is refused
    /// `protocol` and closed, at once (criterion 41 c).
    pub(super) fn become_tagged(&mut self, out: &mut Vec<RelayOutput>) {
        if self.tagged {
            return;
        }
        self.tagged = true;
        let old: Vec<ConnectionId> = self
            .views
            .iter()
            .filter(|(_, view)| view.protocol < PROTOCOL_VERSION)
            .map(|(c, _)| *c)
            .collect();
        for connection in old {
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Refused {
                    reason: RefusalReason::Protocol,
                },
            });
            out.push(RelayOutput::Close { connection });
            self.leave(connection, out);
        }
    }

    fn send_reads(
        &self,
        connection: ConnectionId,
        reads: Vec<StoredRead>,
        out: &mut Vec<RelayOutput>,
    ) {
        if !reads.is_empty() {
            out.push(RelayOutput::Store(StoreOp::Read {
                connection,
                room: self.room,
                reads,
            }));
        }
    }
}

/// The reads of a snapshot's parts: untagged parts for the zero tag, tagged ones otherwise.
fn part_reads(tag: &StreamTag, covers_seq: u64, count: usize) -> Vec<StoredRead> {
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    (0..count)
        .map(|index| {
            if *tag == StreamTag::default() {
                StoredRead::Part { covers_seq, index }
            } else {
                StoredRead::TaggedPart {
                    tag: *tag,
                    covers_seq,
                    index,
                }
            }
        })
        .collect()
}
