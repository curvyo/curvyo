//! The client's handling of each relay frame.

use curvyo_crypto_core::EnvelopeKind;
use curvyo_crypto_core::keyring::Entry;

use super::{ClientSession, FirstRecord, SessionEvent, Start, State};
use crate::frame::{ClientFrame, ConnectionId, PROTOCOL_TAGS, RecordKind, RelayFrame, StreamTag};
use crate::relay::relay_proof_message;
use crate::time::Millis;

/// A received record waiting to be handed out in order.
pub(super) struct Incoming {
    pub(super) seq: u64,
    pub(super) kind: RecordKind,
    pub(super) envelope: Vec<u8>,
    /// The own push it is, when it carries the nonce of an unanswered one.
    pub(super) own: Option<u64>,
    /// Its stream's tag; zero for the untagged part.
    pub(super) tag: StreamTag,
}

impl ClientSession {
    /// One message from the relay. A message that is not a frame is ignored.
    pub fn received(&mut self, bytes: &[u8], now: Millis) {
        // Before `connected` no socket of this session is open: what arrives is left over from
        // a closed one.
        if matches!(
            self.state,
            State::Ended | State::Idle { .. } | State::Connecting
        ) {
            return;
        }
        self.link.heard(now);
        let Ok(frame) = RelayFrame::decode(bytes) else {
            return;
        };
        match frame {
            RelayFrame::Challenge { nonce } => self.on_challenge(&nonce),
            RelayFrame::Welcome {
                head_seq,
                snapshot_seq,
                ..
            } => self.on_welcome(head_seq, snapshot_seq, now),
            RelayFrame::Keyring { entry } => self.on_keyring(&entry, now),
            RelayFrame::Record {
                seq,
                kind,
                envelope,
            } => self.queue_record(StreamTag::default(), seq, kind, envelope),
            RelayFrame::TaggedRecord {
                tag,
                seq,
                kind,
                envelope,
            } => {
                // Only a connection of protocol 5 is sent one; the room holds tagged data.
                if self.protocol >= PROTOCOL_TAGS {
                    self.tagged.known = true;
                    self.queue_record(tag, seq, kind, envelope);
                }
            }
            RelayFrame::Ack { client_id, seq } => self.on_ack(client_id, seq),
            RelayFrame::Peer {
                connection,
                identity,
            } => self.on_peer(connection, identity),
            RelayFrame::Awareness {
                connection,
                envelope,
            } => self.on_awareness(connection, &envelope, now),
            RelayFrame::Refused { reason } => self.on_refused(reason, now),
            RelayFrame::Nack { client_id, reason } => self.on_nack(client_id, reason, now),
            RelayFrame::Pong => self.on_pong(now),
            RelayFrame::Usage { used, quota } => self.on_usage(used, quota),
            RelayFrame::LinkDone { outcome } => self.on_link_done(outcome),
            RelayFrame::Grace { end } => self.event(SessionEvent::Grace { end }),
            // Pairing and backup frames belong to their own connections, never to a room
            // session; channel frames to a machine room's member session (stage d2b and d3): a
            // document session opens no channel and reads none.
            RelayFrame::PairSlot { .. }
            | RelayFrame::PairJoined { .. }
            | RelayFrame::PairMsg { .. }
            | RelayFrame::PairClose { .. }
            | RelayFrame::BackupRecord { .. }
            | RelayFrame::BackupDone
            | RelayFrame::ChannelIncoming { .. }
            | RelayFrame::ChannelData { .. }
            | RelayFrame::ChannelEnded { .. }
            | RelayFrame::Owner { .. } => {}
            RelayFrame::Blob { tag, envelope } => self.on_blob(tag, envelope.as_deref()),
            RelayFrame::BlobStored { client_id } => self.on_blob_stored(client_id),
        }
    }

    /// A record or snapshot part of stream `tag` (zero: untagged) waits to be handed out in order.
    fn queue_record(&mut self, tag: StreamTag, seq: u64, kind: RecordKind, envelope: Vec<u8>) {
        self.head_seq = self.head_seq.max(seq);
        // Only a snapshot ends the wait: updates alone give a joiner nothing to apply them to.
        if kind == RecordKind::Snapshot {
            self.first_record = FirstRecord::NotAwaited;
        }
        // In a catch-up an own push stored with its `Ack` lost comes back as a record.
        let own = (self.state == State::Joined { caught_up: false })
            .then(|| self.own_push(&envelope))
            .flatten();
        self.pending.push_back(Incoming {
            seq,
            kind,
            envelope,
            own,
            tag,
        });
        self.deliver_pending();
    }

    /// A `Pong` confirms the own entries before its `Ping`. The first one of a connection ends
    /// the relay's catch-up: what the relay lacks goes out again, and the session is caught up
    /// once that resend is confirmed too, so a push sealed under a resent `NewEpoch` reaches a
    /// relay that knows the epoch (ADR 0041 decision 11).
    fn on_pong(&mut self, now: Millis) {
        if self.state == (State::Joined { caught_up: false }) {
            self.adopt_relay_keyring();
        }
        let ponged = self.ponged();
        if ponged.verdict {
            self.verdict_ponged();
            self.conversion_ponged();
        }
        if !ponged.fetched.is_empty() {
            self.fetches_ponged(&ponged.fetched);
            self.check_stream_snapshots();
        }
        let resent = ponged.ends_catch_up;
        if self.state != (State::Joined { caught_up: false }) {
            return;
        }
        if !resent {
            if self.is_resending() {
                return;
            }
            if self.removed_here() || self.resend_unconfirmed() {
                return;
            }
        }
        // A protocol 5 catch-up sent every record up to the welcome's head that no snapshot it
        // sent covers (ADR 17n3 note 2026-12-22): the cursor reaches the head only now. A subset
        // session received only some streams: its room cursor never moves (review 1 of c2, C).
        if self.protocol >= PROTOCOL_TAGS && self.pending.is_empty() && !self.is_subset() {
            self.delivered = self.delivered.max(self.welcome_head);
        }
        self.state = State::Joined { caught_up: true };
        self.subset_caught_up();
        self.on_caught_up(now);
        self.snapshot_after_restore();
    }

    fn on_welcome(&mut self, head_seq: u64, snapshot_seq: u64, now: Millis) {
        self.state = State::Joined { caught_up: false };
        self.retried_from = None;
        self.welcomed();
        if !self.welcome_below_cursor(head_seq) {
            self.head_seq = self.head_seq.max(head_seq);
        }
        self.welcome_head = head_seq;
        if let Start::Join { .. } = self.start {
            self.start = Start::Member;
        }
        self.link.reset_backoff();
        self.since_snapshot = (head_seq.saturating_sub(snapshot_seq), 0);
        // The relay answers in order: its pong follows the keyring and every record of the
        // admission, so it marks the end of the catch-up (Proposal); in subset mode also of the
        // `Fetch` sent now.
        self.fetch_on_welcome();
        self.send_ping();
        self.link.pinged(now);
    }

    pub(super) fn on_ack(&mut self, client_id: u64, seq: u64) {
        if let Some(item) = self.outbox.remove(&client_id) {
            let len = u64::try_from(item.plaintext.len()).unwrap_or(u64::MAX);
            match (item.tag_sent, item.stream) {
                (Some(tag), Some(stream)) => {
                    self.tagged.book.learn(tag, stream);
                    self.ack_record(tag, seq, len);
                }
                // An untagged push in subset mode is the untagged part's record.
                _ if self.is_subset() => self.ack_record(StreamTag::default(), seq, len),
                _ => self.count_record(item.plaintext.len()),
            }
            // A push refused as full or rate-limited and still held, or a share snapshot
            // refused as full, keeps its state.
            if self.full_hold.is_none()
                && self.retry_nacked.is_none()
                && self.snapshot_refused.is_none()
            {
                self.blocked = None;
            }
            // What waited behind a picture goes out now.
            let _ = self.flush();
        }
        if self.pending.is_empty() && !self.is_subset() {
            self.delivered = self.delivered.max(seq);
        }
        self.event(SessionEvent::Acked { client_id, seq });
        self.check_snapshot();
    }

    /// The own push `seq` of stream `tag` is stored: it counts toward the stream's tail, and the
    /// stream's cursor moves to it only when no earlier record of the stream waits for a key, as
    /// the room cursor (architect review 2 of c2, should 1).
    fn ack_record(&mut self, tag: StreamTag, seq: u64, len: u64) {
        if self.pending.iter().any(|p| p.tag == tag && p.seq < seq) {
            self.tagged.book.count(tag, len);
        } else {
            self.tagged.book.record(tag, seq, len);
        }
    }

    fn on_awareness(&mut self, connection: ConnectionId, envelope: &[u8], now: Millis) {
        if let Ok(opened) = self.keys.open(envelope, EnvelopeKind::Presence) {
            self.presence.heard(connection, now);
            self.event(SessionEvent::Presence {
                connection,
                member: self.peers.get(&connection).copied(),
                payload: opened.plaintext,
            });
        }
    }

    fn on_challenge(&mut self, nonce: &[u8; 32]) {
        self.nonce = Some(*nonce);
        let signature = self
            .keys
            .identity
            .sign(&relay_proof_message(self.room, nonce));
        self.send(&ClientFrame::Proof { signature });
        let first = match &self.start {
            Start::Share { genesis, uploaded } if !*uploaded => genesis.encode().ok(),
            Start::Join { key, claimed } if !*claimed => self
                .keys
                .claim(key, true)
                .ok()
                .and_then(|e| e.encode().ok()),
            _ => None,
        };
        if let Some(entry) = first {
            self.send(&ClientFrame::Keyring { entry });
        } else if matches!(self.start, Start::Member) {
            // A member is admitted on its proof and the relay answers this with a pong after the
            // admission; a device the room's keyring does not list is refused "not a member"
            // instead of waiting for a genesis or a claim that never comes (criterion 27).
            self.send_ping();
        }
    }

    fn on_keyring(&mut self, bytes: &[u8], now: Millis) {
        let Ok(entry) = Entry::decode(bytes) else {
            return;
        };
        // The relay holds it, whether or not this device knew it already.
        if let Ok(hash) = entry.try_hash() {
            self.relay_holds(hash);
        }
        let had_key = self.keys.holds_any_key();
        if !self.keys.add_entries(vec![entry]) {
            return;
        }
        self.event(SessionEvent::KeyringChanged);
        // While catching up the keyring arrives entry by entry: a device removed and admitted
        // again (a workspace switched off and on, ADR 0040 decision 6) passes its removal first,
        // so the removal counts once the catch-up ends.
        if self.state != (State::Joined { caught_up: false }) && self.removed_here() {
            return;
        }
        if self.claim_once_invite_is_known() {
            return;
        }
        if !had_key && self.keys.holds_any_key() {
            self.note_admitted();
            if self.state == (State::Joined { caught_up: true }) {
                self.event(SessionEvent::Online);
            }
        }
        self.deliver_pending();
        if self.state == (State::Joined { caught_up: true }) {
            self.after_keyring_change(now);
        }
    }

    /// A joiner that received the keyring after its probe claims the invite on its heads.
    fn claim_once_invite_is_known(&mut self) -> bool {
        let Start::Join { key, claimed } = &mut self.start else {
            return false;
        };
        if *claimed {
            return false;
        }
        let Some(expires) = self
            .keys
            .keyring()
            .and_then(|k| k.invite(&key.invite_id()))
            .map(|i| i.expires)
        else {
            return false;
        };
        *claimed = true;
        self.invite_expires = Some(expires);
        if let Ok(claim) = self.keys.claim(key, false) {
            self.send_own(&[claim]);
        }
        true
    }

    /// Writes the rewraps this device owes and sends what waited for a key.
    fn after_keyring_change(&mut self, now: Millis) {
        if let Ok(entries) = self
            .keys
            .write_rewraps(now.unix_seconds(), &mut self.entropy)
        {
            self.send_own(&entries);
        }
        let _ = self.flush();
        self.send_pending_snapshot();
    }

    /// Ends the session as removed when the confirmed keyring no longer lists this device; an
    /// own leave the relay has not confirmed goes out first (ADR 0041 decision 11). A device
    /// that was removed and claims a new invite is not removed while its own claim waits for
    /// the relay's confirmation (customer 2026-11-09).
    fn removed_here(&mut self) -> bool {
        let me = self.keys.me();
        let unclaimed = matches!(self.start, Start::Join { claimed: false, .. });
        if unclaimed
            || !self.confirmed_keyring().is_some_and(|k| k.was_removed(&me))
            || self.keys.keyring().is_some_and(|k| k.role(&me).is_some())
        {
            return false;
        }
        self.end_removed();
        true
    }

    fn on_caught_up(&mut self, now: Millis) {
        if self.removed_here() {
            return;
        }
        if self.keys.holds_any_key() {
            self.note_admitted();
            self.event(SessionEvent::Online);
        } else {
            self.event(SessionEvent::WaitingForMember);
        }
        self.presence.resend();
        self.link_if_wanted();
        self.after_keyring_change(now);
        if let Start::Share { uploaded, .. } = &mut self.start {
            // Criterion 1 (b): sharing uploads the sealed state as the first snapshot; its
            // verdict is the `Pong` after it (`share_verdict`).
            *uploaded = true;
            self.start = Start::Member;
            self.ask_share_snapshot();
            return;
        }
        if self.ask_share_snapshot_again() {
            return;
        }
        self.check_snapshot();
    }

    fn on_peer(
        &mut self,
        connection: ConnectionId,
        identity: Option<curvyo_crypto_core::MemberId>,
    ) {
        if let Some(member) = identity {
            self.peers.insert(connection, member);
            self.event(SessionEvent::Peer { connection, member });
        } else {
            self.peers.remove(&connection);
            self.presence.forget(connection);
            self.event(SessionEvent::PresenceGone { connection });
        }
    }

    /// The unanswered own push whose sent envelope carries the nonce of `envelope`.
    fn own_push(&self, envelope: &[u8]) -> Option<u64> {
        let nonce = super::outgoing::envelope_nonce(envelope)?;
        self.outbox
            .iter()
            .find(|(_, item)| item.nonces.contains(&nonce))
            .map(|(client_id, _)| *client_id)
    }

    /// A joiner received its first key.
    fn note_admitted(&mut self) {
        if self.awaiting_admission {
            self.awaiting_admission = false;
            self.event(SessionEvent::Admitted);
        }
    }
}
