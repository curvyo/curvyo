//! When a client's snapshot is due and what waits to be uploaded: the room's tail since its last
//! snapshot, the snapshot asked of the app, and the snapshots sent once the connection is back.

use super::{ClientOutput, ClientSession, SNAPSHOT_BYTES, SNAPSHOT_RECORDS, SessionEvent};
use crate::frame::ClientFrame;

impl ClientSession {
    pub(super) fn count_record(&mut self, len: usize) {
        self.since_snapshot.0 += 1;
        self.since_snapshot.1 += u64::try_from(len).unwrap_or(u64::MAX);
    }

    /// A workspace room's snapshot arrives as consecutive records of one sequence: their sizes
    /// add up to the snapshot's.
    pub(super) fn note_snapshot_part(&mut self, seq: u64, len: usize) {
        let len = u64::try_from(len).unwrap_or(u64::MAX);
        let (at, bytes) = self.receiving_snapshot;
        self.receiving_snapshot = if at == seq {
            (seq, bytes.saturating_add(len))
        } else {
            (seq, len)
        };
        if let Some(last) = self.workspace_snapshot.as_mut() {
            *last = self.receiving_snapshot.1;
        }
    }

    /// Asks for a snapshot after 500 records or 4 MiB since the last one (decision 10); in a
    /// workspace room by [`snapshot_due`](crate::snapshot_due) (ADR 0037 decision 7).
    pub(super) fn check_snapshot(&mut self) {
        let (records, bytes) = self.since_snapshot;
        let due = match self.workspace_snapshot {
            Some(last) => crate::snapshot_due(bytes, records, last),
            None => records > SNAPSHOT_RECORDS || bytes > SNAPSHOT_BYTES,
        };
        if self.is_online() && !self.snapshot_asked && due && self.may_snapshot_whole() {
            self.snapshot_asked = true;
            let covers_seq = self.cursor();
            self.event(SessionEvent::SnapshotDue { covers_seq });
        }
        self.check_stream_snapshots();
    }

    pub(super) fn send_pending_snapshot(&mut self) {
        if !self.is_online() {
            return;
        }
        let tagged = !self.tagged.pending.is_empty();
        let zero = self.pending_parts.take();
        // A conversion's stream snapshots go before its untagged one.
        self.send_pending_tagged();
        let had_zero = zero.is_some();
        if let Some((covers_seq, envelopes)) = zero {
            self.send_parts(covers_seq, envelopes);
            if tagged {
                self.conversion_out();
            }
        }
        if tagged || had_zero {
            self.snapshot_sent();
        }
        if let Some((covers_seq, envelope)) = self.pending_snapshot.take() {
            self.out.push(ClientOutput::Send(
                ClientFrame::Snapshot {
                    covers_seq,
                    envelope,
                }
                .encode(),
            ));
            self.snapshot_sent();
        }
    }
}
