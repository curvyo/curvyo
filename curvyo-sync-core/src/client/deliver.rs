//! The in-order hand-out of received records to the host, which reads the room again when one
//! does not open.

use curvyo_crypto_core::{EnvelopeHeader, EnvelopeKind};

use super::inbound::Incoming;
use super::{ClientOutput, ClientSession, SessionEvent, State};
use crate::frame::{PROTOCOL_VERSION, RecordKind, StreamTag};

impl ClientSession {
    /// Opens and hands out the waiting records in order, as far as this device holds their
    /// keys. A record under a key the keyring does not name at all is rejected, never waited
    /// for, so a forged header cannot stall the queue.
    pub(super) fn deliver_pending(&mut self) {
        while let Some(incoming) = self.pending.front() {
            let (seq, kind, envelope) = (incoming.seq, incoming.kind, &incoming.envelope);
            let named = EnvelopeHeader::parse(envelope).is_ok_and(|h| {
                self.keys.keyring().is_some_and(|k| {
                    k.epochs()
                        .iter()
                        .any(|e| e.key_id == h.key_id && e.number == h.epoch)
                })
            });
            if named && !self.keys.can_open(envelope) {
                self.settle_fetches();
                return;
            }
            let Some(Incoming {
                envelope, own, tag, ..
            }) = self.pending.pop_front()
            else {
                return;
            };
            // In protocol 5 snapshots of different streams cover different sequences: the cursor
            // moves by records, and to the head at the catch-up's end (`on_pong`). A subset
            // session moves per-stream cursors only (review 1 of c2, C).
            let subset = self.is_subset();
            if subset {
                self.fetch_received(&tag, envelope.len());
            } else if kind != RecordKind::Snapshot || self.protocol < PROTOCOL_VERSION {
                self.delivered = self.delivered.max(seq);
            }
            if let Some(client_id) = own.filter(|id| self.outbox.contains_key(id)) {
                // The push's own record: its answer, never a remote change.
                self.on_ack(client_id, seq);
                continue;
            }
            if tag != StreamTag::default() {
                self.deliver_tagged(tag, seq, kind, &envelope);
                continue;
            }
            let len = u64::try_from(envelope.len()).unwrap_or(u64::MAX);
            if subset && kind == RecordKind::Snapshot {
                self.tagged.book.snapshot_part(tag, seq, len);
            } else if subset {
                self.tagged.book.record(tag, seq, len);
            } else if kind == RecordKind::Snapshot {
                self.since_snapshot = (0, 0);
                self.note_snapshot_part(seq, envelope.len());
            } else {
                self.count_record(envelope.len());
            }
            let envelope_kind = match kind {
                RecordKind::Update => EnvelopeKind::Update,
                RecordKind::Asset => EnvelopeKind::Asset,
                RecordKind::Snapshot => EnvelopeKind::Snapshot,
            };
            // A resync clears the queue; without one the next record is delivered.
            match self.keys.open(&envelope, envelope_kind) {
                Ok(opened) => self.event(SessionEvent::Remote {
                    seq,
                    kind,
                    bytes: opened.plaintext,
                }),
                Err(_) => self.record_rejected(seq),
            }
        }
        self.settle_fetches();
    }

    /// Criterion 25: the record `seq` was refused, here because it did not open or by the
    /// caller because its plaintext did not import. It is never merged, the rejection is shown
    /// once, and the session resyncs from the room's snapshot: it reconnects with cursor 0, so
    /// the snapshot and every record after it arrive again (ADR 0031 decision 3). A record up to
    /// the room's head at the last resync starts none, so a record that stays damaged is
    /// skipped instead of looping.
    pub fn record_rejected(&mut self, seq: u64) {
        if !self.rejected_shown {
            self.rejected_shown = true;
            self.event(SessionEvent::UpdateRejected);
        }
        self.refetch(seq);
    }

    /// History the record `seq` builds on is missing here (a record that did not import yet, a
    /// file the background writer could not write): the room is read again from its snapshot as
    /// for [`Self::record_rejected`], at most once per room head, but nothing was refused, so no
    /// notice is shown (`specs/yccg-cloud` c1 fix round 8, architect review S2).
    pub fn refetch(&mut self, seq: u64) {
        if self.state == State::Ended || self.resynced_through.is_some_and(|t| seq <= t) {
            return;
        }
        self.resynced_through = Some(seq.max(self.head_seq));
        self.resync();
    }

    /// Reads the room again from its snapshot: the session reconnects with cursor 0, so the
    /// snapshot and every record after it arrive again (ADR 0031 decision 3); importing them
    /// twice changes nothing. A shared workspace downloads a document that is missing on this
    /// computer this way (`specs/0095-workspace` criterion 41, Download again).
    pub fn resync(&mut self) {
        if self.state == State::Ended {
            return;
        }
        if self.is_subset() {
            self.subset_resync();
        } else {
            self.delivered = 0;
        }
        self.pending.clear();
        self.event(SessionEvent::Resyncing);
        if matches!(self.state, State::Handshake | State::Joined { .. }) {
            self.peers.clear();
            for connection in self.presence.forget_all() {
                self.event(SessionEvent::PresenceGone { connection });
            }
            for item in self.outbox.values_mut() {
                item.sent = false;
            }
            self.state = State::Connecting;
            self.out.push(ClientOutput::Close);
            self.out.push(ClientOutput::Connect);
        }
    }
}
