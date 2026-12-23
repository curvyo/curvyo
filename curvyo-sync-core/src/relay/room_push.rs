//! A room's storing of one pushed record (ADR 0031 decision 5, ADR 17n3 notes 2026-12-22).

use curvyo_crypto_core::EnvelopeKind;

use super::bodies::{StoredRecord, StreamTag};
use super::room::RoomLog;
use super::{RelayOutput, StoreOp};
use crate::frame::{
    ConnectionId, NackReason, PROTOCOL_VERSION, RecordKind, RefusalReason, RelayFrame,
};

impl RoomLog {
    /// Stores a pushed update or asset of stream `tag` under the next sequence, acknowledges it
    /// to the sender and relays it to the others that receive the stream.
    pub(super) fn on_push(
        &mut self,
        connection: ConnectionId,
        client_id: u64,
        (kind, tag): (RecordKind, StreamTag),
        envelope: Vec<u8>,
        out: &mut Vec<RelayOutput>,
    ) -> Result<(), RefusalReason> {
        let expected = match kind {
            RecordKind::Update => EnvelopeKind::Update,
            RecordKind::Asset => EnvelopeKind::Asset,
            RecordKind::Snapshot => return Err(RefusalReason::Protocol),
        };
        self.check_envelope(&envelope, expected)?;
        // A device that does not know the room is tagged pushes untagged: storing it would put a
        // document's change outside its stream, so it is sent again tagged (plan C2.2 stage 3).
        let speaks_tags = self
            .views
            .get(&connection)
            .is_some_and(|view| view.protocol >= PROTOCOL_VERSION);
        if tag == StreamTag::default() && speaks_tags && self.is_tagged() {
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Nack {
                    client_id,
                    reason: NackReason::Tagged,
                },
            });
            return Ok(());
        }
        self.head_seq += 1;
        let seq = self.head_seq;
        let record = StoredRecord {
            seq,
            kind,
            envelope: envelope.clone(),
        };
        let room = self.room;
        out.push(RelayOutput::Store(if tag == StreamTag::default() {
            StoreOp::Record { room, record }
        } else {
            StoreOp::TaggedRecord { room, tag, record }
        }));
        out.push(RelayOutput::Send {
            connection,
            frame: RelayFrame::Ack { client_id, seq },
        });
        self.records.push(seq, kind, tag, &envelope);
        let frame = if tag == StreamTag::default() {
            RelayFrame::Record {
                seq,
                kind,
                envelope,
            }
        } else {
            RelayFrame::TaggedRecord {
                tag,
                seq,
                kind,
                envelope,
            }
        };
        // The connections of protocol 1 to 4 leave before the first tagged record goes out.
        if tag != StreamTag::default() {
            self.become_tagged(out);
        }
        self.broadcast_stream(Some(connection), &tag, &frame, out);
        Ok(())
    }
}
