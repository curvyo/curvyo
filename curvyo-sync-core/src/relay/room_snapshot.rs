//! A room's snapshot uploads: a whole snapshot or the parts of one replace the stored snapshot
//! and prune the records it covers when the quotas admit the room's size afterwards (ADR 0037
//! decision 7, ADR 17n3 decision 6).

use curvyo_crypto_core::EnvelopeKind;

use super::RelayOutput;
use super::StoreOp;
use super::quota::Allowance;
use super::room::{Handled, RoomLog};
use super::snapshot::Staged;
use crate::frame::{ConnectionId, RefusalReason};

/// The fields of one `SnapshotPart` frame.
pub(super) struct Part {
    pub(super) covers_seq: u64,
    pub(super) index: u32,
    pub(super) last: bool,
    pub(super) envelope: Vec<u8>,
}

impl RoomLog {
    /// Keeps a signed snapshot that covers at least the stored one's records and prunes them,
    /// when the quotas admit the room's size after the swap (ADR 17n3 decision 6).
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
        let before = self.used();
        let after = self.size_after_swap(covers_seq, envelope.len() as u64);
        if !allowance.admits_snapshot(before, after) {
            return Ok(Handled::Full);
        }
        if self.snapshots.replace(covers_seq, &envelope) {
            out.push(RelayOutput::Store(StoreOp::Snapshot {
                room: self.room,
                covers_seq,
                envelope,
            }));
            self.records.prune(covers_seq);
        }
        Ok(Handled::Done)
    }

    /// The room's size once a snapshot of `parts` bytes covering `covers` replaced the stored
    /// one and pruned the records up to `covers`.
    fn size_after_swap(&self, covers: u64, parts: u64) -> u64 {
        self.used()
            .saturating_sub(self.records.bytes_up_to(covers))
            .saturating_sub(self.snapshots.bytes())
            .saturating_add(parts)
    }

    /// Stages one part of a multi-part snapshot; the last swaps the parts in and prunes the
    /// records they cover (ADR 0037 decision 7), when the quotas admit the room's size then.
    pub(super) fn on_snapshot_part(
        &mut self,
        connection: ConnectionId,
        part: Part,
        allowance: Allowance,
        out: &mut Vec<RelayOutput>,
    ) -> Result<Handled, RefusalReason> {
        let header = self.check_envelope(&part.envelope, EnvelopeKind::Snapshot)?;
        if !header.signed || part.covers_seq > self.head_seq {
            return Err(RefusalReason::Protocol);
        }
        let before = self.used();
        let kept = before.saturating_sub(self.snapshots.bytes());
        let records = &self.records;
        let admits = |covers: u64, parts: u64| {
            let after = kept.saturating_sub(records.bytes_up_to(covers)) + parts;
            allowance.admits_snapshot(before, after)
        };
        let mut ops = Vec::new();
        let staged = self.snapshots.stage(
            self.room,
            connection,
            (part.covers_seq, part.index, part.last),
            part.envelope,
            admits,
            &mut ops,
        );
        out.extend(ops.into_iter().map(RelayOutput::Store));
        match staged? {
            Staged::Swapped { covers } => self.records.prune(covers),
            Staged::Full => return Ok(Handled::Full),
            Staged::Waiting | Staged::Dropped | Staged::Ignored => {}
        }
        Ok(Handled::Done)
    }
}
