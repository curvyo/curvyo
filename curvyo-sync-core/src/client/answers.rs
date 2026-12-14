//! The relay's answers to pushes and the end of a session: a refusal, a push that was not stored,
//! the room's use.

use super::{
    ClientSession, Deletion, FULL_RETRY_MS, FirstRecord, NACK_RETRY_MS, SessionEvent, State,
};
use crate::frame::{NackReason, PROTOCOL_VERSION, RefusalReason};
use crate::time::Millis;

/// What a stored sealed update adds to its plaintext: the envelope's header (39), nonce (24) and
/// tag (16). The relay counts the sealed bytes against the quota, so a held push fits only when
/// the free room covers its plaintext plus this (architect review S4).
const ENVELOPE_OVERHEAD: u64 = 79;

/// Whether a push held for a full room may go out: the room has space, and the smallest held
/// plaintext sealed fits in it. `None` for nothing held.
fn held_push_fits(used: u64, quota: u64, smallest_plaintext: Option<usize>) -> bool {
    let room = quota.saturating_sub(used);
    room > 0
        && smallest_plaintext.is_none_or(|len| {
            u64::try_from(len)
                .unwrap_or(u64::MAX)
                .saturating_add(ENVELOPE_OVERHEAD)
                <= room
        })
}

impl ClientSession {
    /// A refusal ends the session, but a limit refusal (`Rate`, `Busy`) before admission is
    /// retried with the backoff, and a relay older than this protocol refusing the `Hello` is
    /// asked again in protocol 3 (plan task A6), with no `DeviceGroup` (a protocol 3 relay knows
    /// none and it grants nothing there); never after a `Ticket`, which no old relay may drop.
    pub(super) fn on_refused(&mut self, reason: RefusalReason, now: Millis) {
        // The relay's limits against strangers are temporary: reconnect with the backoff
        // (ADR 17n3 decision 6).
        if matches!(reason, RefusalReason::Rate | RefusalReason::Busy)
            && self.state == State::Handshake
        {
            self.lose(now, true);
            return;
        }
        if reason == RefusalReason::Protocol
            && self.state == State::Handshake
            && self.protocol == PROTOCOL_VERSION
            && self.ticketed.is_none()
        {
            self.protocol = PROTOCOL_VERSION - 1;
            self.lose(now, true);
            return;
        }
        if reason == RefusalReason::Deleted {
            // Terminal, and the local copy is the app's: nothing here touches it.
            let requested = self.deletion == Deletion::Asked;
            self.deletion = Deletion::Done;
            self.event(SessionEvent::Deleted { requested });
            self.end();
            return;
        }
        self.event(SessionEvent::Refused(reason));
        if reason == RefusalReason::Removed {
            self.end_removed();
        } else {
            self.end();
        }
    }

    /// The relay did not store a push. A `full` push is held until a `Usage` shows room or
    /// [`FULL_RETRY_MS`] passed; a `rate` or `store` push is sent again after [`NACK_RETRY_MS`].
    /// `client_id` 0 is a snapshot or the deletion, not a push.
    pub(super) fn on_nack(&mut self, client_id: u64, reason: NackReason, now: Millis) {
        if client_id == 0 {
            if self.deletion == Deletion::Asked && reason == NackReason::Store {
                self.deletion = Deletion::None;
                self.event(SessionEvent::DeleteFailed);
                return;
            }
            // A refused snapshot is asked for again once the next push is stored.
            self.snapshot_asked = false;
            if reason == NackReason::Full {
                self.blocked = Some(reason);
                self.snapshot_refused = Some(self.usage.map_or(0, |(_, quota)| quota));
            }
            self.event(SessionEvent::NotStored { client_id, reason });
            return;
        }
        if let Some(item) = self.outbox.get_mut(&client_id) {
            item.sent = false;
        }
        self.blocked = Some(reason);
        if reason == NackReason::Full {
            self.full_hold.get_or_insert(now.plus(FULL_RETRY_MS));
        } else {
            self.retry_nacked.get_or_insert(now.plus(NACK_RETRY_MS));
        }
        self.event(SessionEvent::NotStored { client_id, reason });
    }

    /// The room's use: reported to the app; a held push goes out when it fits now.
    pub(super) fn on_usage(&mut self, used: u64, quota: u64) {
        let grew = self.usage.is_some_and(|(before, _)| used > before);
        self.usage = Some((used, quota));
        self.event(SessionEvent::Usage { used, quota });
        // A joiner admitted to a room that held nothing yet is sent nothing when the first
        // snapshot is stored later: the room grew, so it reads the room again.
        if grew
            && self.first_record == FirstRecord::Awaited
            && self.state == (State::Joined { caught_up: true })
            && self.keys.holds_any_key()
        {
            self.resync();
            return;
        }
        // A snapshot the room refused as full (a new share's first one, with nothing else stored
        // to ask for it again) is asked for again once the quota was raised.
        if self.snapshot_refused.is_some_and(|refused| quota > refused) && self.is_online() {
            self.snapshot_refused = None;
            self.snapshot_asked = true;
            let covers_seq = self.cursor();
            self.event(SessionEvent::SnapshotDue { covers_seq });
        }
        let smallest = self.outbox.values().map(|item| item.plaintext.len()).min();
        if held_push_fits(used, quota, smallest) {
            if self.blocked == Some(NackReason::Full) {
                self.blocked = None;
            }
            if self.full_hold.take().is_some() {
                let _ = self.flush();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use curvyo_crypto_core::{EnvelopeKind, EpochKey, Sealing, seal};

    use super::*;
    use crate::frame::RoomId;

    #[test]
    fn the_overhead_is_what_sealing_adds() {
        let key = EpochKey::from_bytes([1; 32]);
        let sealed = seal(
            &Sealing {
                kind: EnvelopeKind::Update,
                epoch: 0,
                key: &key,
                document_id: RoomId([2; 16]).document_id(),
                sender_peer: 1,
                signer: None,
            },
            [3; 24],
            &[7; 40],
        )
        .unwrap();
        assert_eq!(sealed.len() as u64, 40 + ENVELOPE_OVERHEAD);
    }

    #[test]
    fn a_held_push_goes_out_only_when_its_sealed_size_fits() {
        // 100 plaintext bytes seal to 179; a room of 100 or 178 free bytes is not enough.
        assert!(!held_push_fits(0, 100, Some(100)));
        assert!(!held_push_fits(0, 178, Some(100)));
        assert!(held_push_fits(0, 179, Some(100)));
        assert!(held_push_fits(10, 189, Some(100)));
        assert!(!held_push_fits(100, 100, None), "no space at all");
        assert!(held_push_fits(0, 1, None), "nothing held, space shown");
    }
}
