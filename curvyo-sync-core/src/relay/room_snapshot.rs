//! A room's snapshot uploads: a whole snapshot or the parts of one replace the stored snapshot of
//! its stream and prune that stream's records it covers when the quotas admit the room's size
//! afterwards (ADR 0037 decision 7, ADR 17n3 decision 6 and note 2026-12-22: per-tag snapshots,
//! the zero tag being the untagged part).

use curvyo_crypto_core::EnvelopeKind;

use super::RelayOutput;
use super::StoreOp;
use super::bodies::StreamTag;
use super::quota::Allowance;
use super::room::{Handled, RoomLog};
use super::snapshot::{STAGED_BYTES_MAX, Staged};
use crate::frame::{ConnectionId, RefusalReason};

/// The fields of one `SnapshotPart` or `TaggedSnapshotPart` frame.
pub(super) struct Part {
    pub(super) covers_seq: u64,
    pub(super) index: u32,
    pub(super) last: bool,
    pub(super) envelope: Vec<u8>,
}

impl RoomLog {
    /// Keeps a signed untagged snapshot that covers at least the stored one's records and prunes
    /// the untagged records, when the quotas admit the room's size after the swap (ADR 17n3
    /// decision 6).
    pub(super) fn on_snapshot(
        &mut self,
        covers_seq: u64,
        envelope: Vec<u8>,
        allowance: Allowance,
        out: &mut Vec<RelayOutput>,
    ) -> Result<Handled, RefusalReason> {
        let header = self.check_envelope(&envelope, EnvelopeKind::Snapshot)?;
        if !header.signed || covers_seq > self.head_seq {
            return Err(RefusalReason::Protocol);
        }
        if covers_seq < self.snapshots.covers() {
            return Ok(Handled::Done);
        }
        let zero = StreamTag::default();
        let before = self.used();
        let after = self
            .used()
            .saturating_sub(self.records.bytes_up_to(&zero, covers_seq))
            .saturating_sub(self.snapshots.bytes())
            .saturating_add(envelope.len() as u64);
        if !allowance.admits_snapshot(before, after) {
            return Ok(Handled::Full);
        }
        if self.snapshots.replace(covers_seq, &envelope) {
            out.push(RelayOutput::Store(StoreOp::Snapshot {
                room: self.room,
                covers_seq,
                envelope,
            }));
            self.records.prune(&zero, covers_seq);
        }
        Ok(Handled::Done)
    }

    /// Stages one part of a multi-part snapshot of stream `tag` (zero: the untagged part); the
    /// last swaps the parts in and prunes that stream's records they cover (ADR 0037 decision 7),
    /// when the quotas admit the room's size then. `STAGED_BYTES_MAX` bounds every staged part
    /// of the room together.
    pub(super) fn on_snapshot_part(
        &mut self,
        connection: ConnectionId,
        tag: StreamTag,
        part: Part,
        allowance: Allowance,
        out: &mut Vec<RelayOutput>,
    ) -> Result<Handled, RefusalReason> {
        let header = self.check_envelope(&part.envelope, EnvelopeKind::Snapshot)?;
        if !header.signed || part.covers_seq > self.head_seq {
            return Err(RefusalReason::Protocol);
        }
        let zero = StreamTag::default();
        let others = if tag == zero {
            self.streams.staged_bytes_except(&zero)
        } else {
            self.snapshots.staged_bytes() + self.streams.staged_bytes_except(&tag)
        };
        let before = self.used();
        let room = self.room;
        let Self {
            snapshots,
            streams,
            records,
            ..
        } = self;
        let stream = if tag == zero {
            snapshots
        } else {
            streams.stream_mut(tag)
        };
        let mut ops = Vec::new();
        if others > 0 && stream.free_or_owned_by(connection) {
            let own = if part.index == 0 {
                0
            } else {
                stream.staged_by(connection)
            };
            if others + own + part.envelope.len() as u64 > STAGED_BYTES_MAX {
                stream.drop_staging(room, &mut ops);
                out.extend(ops.into_iter().map(RelayOutput::Store));
                return Err(RefusalReason::Protocol);
            }
        }
        let kept = before.saturating_sub(stream.bytes());
        let admits = |covers: u64, parts: u64| {
            let after = kept.saturating_sub(records.bytes_up_to(&tag, covers)) + parts;
            allowance.admits_snapshot(before, after)
        };
        let staged = stream.stage(
            room,
            connection,
            (part.covers_seq, part.index, part.last),
            part.envelope,
            admits,
            &mut ops,
        );
        out.extend(ops.into_iter().map(RelayOutput::Store));
        match staged? {
            Staged::Swapped { covers } => {
                self.records.prune(&tag, covers);
                if tag != zero {
                    self.become_tagged(out);
                }
            }
            Staged::Full => return Ok(Handled::Full),
            Staged::Waiting | Staged::Dropped | Staged::Ignored => {}
        }
        Ok(Handled::Done)
    }
}
