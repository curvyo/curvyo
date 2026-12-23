//! The relay's answers to pushes and the end of a session: a refusal, a push that was not stored,
//! the room's use.

use super::{
    ClientSession, Deletion, FULL_RETRY_MS, FirstRecord, NACK_RETRY_MS, SessionEvent, State,
};
use crate::frame::{NackReason, PROTOCOL_CLOUD, PROTOCOL_VERSION, RefusalReason};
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

/// Which quota a `full` refusal met (ux-notes 18.10 answer A3). `Nack{full}` carries no cause;
/// the client tells them apart by the room's last `Usage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FullCause {
    /// The room's own quota: 7.2's "Box job is full on the server (2 GB)".
    Room,
    /// The account's quota or the instance total: "This cloud is full".
    Cloud,
}

/// A3's rule: a refusal of `len` stored bytes is the room's when the last `Usage` has
/// `used + len > quota`, otherwise the cloud's (also with no `Usage` yet: nothing shows the room
/// is full). The `Usage` may lag up to a minute, so near the room's quota the guess can be wrong
/// either way (accepted).
#[must_use]
pub fn full_cause(usage: Option<(u64, u64)>, len: u64) -> FullCause {
    match usage {
        Some((used, quota)) if used.saturating_add(len) > quota => FullCause::Room,
        _ => FullCause::Cloud,
    }
}

impl ClientSession {
    /// A refusal ends the session, but a limit refusal (`Rate`, `Busy`) before admission is
    /// retried with the backoff, and a relay older than this protocol refusing the `Hello` is
    /// asked again one protocol lower: 5 to 4 (ADR 17n3 note 2026-12-22; the host presents a
    /// fresh ticket before the next connection, as before every one), and 4 to 3 (plan task A6)
    /// with no `DeviceGroup` (a protocol 3 relay knows none and it grants nothing there), never
    /// after a `Ticket`, which no old relay may drop.
    pub(super) fn on_refused(&mut self, reason: RefusalReason, now: Millis) {
        // The relay's limits against strangers are temporary: reconnect with the backoff
        // (ADR 17n3 decision 6).
        if matches!(reason, RefusalReason::Rate | RefusalReason::Busy)
            && self.state == State::Handshake
        {
            self.lose(now, true);
            return;
        }
        let lower = match self.protocol {
            PROTOCOL_VERSION => Some(PROTOCOL_CLOUD),
            PROTOCOL_CLOUD if self.ticketed.is_none() => Some(PROTOCOL_CLOUD - 1),
            _ => None,
        };
        // An older relay refuses the `Hello` itself, before its `Challenge`. A refusal after the
        // `Proof` comes from a relay of protocol 5 whose room is tagged (criterion 41): a session
        // that fell back while the server was older asks again in protocol 5, once until the next
        // `Welcome` (`retried_from`).
        let challenged = self.nonce.is_some();
        if reason == RefusalReason::Protocol && self.state == State::Handshake {
            if !challenged && let Some(lower) = lower {
                self.protocol = lower;
                self.lose(now, true);
                return;
            }
            if challenged && self.protocol < PROTOCOL_VERSION && self.retried_from.is_none() {
                self.retried_from = Some(self.protocol);
                self.protocol = PROTOCOL_VERSION;
                self.lose(now, true);
                return;
            }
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
            self.tagged_snapshot_not_stored();
            if reason == NackReason::Full {
                self.blocked = Some(reason);
                self.full_cause = Some(full_cause(self.usage, self.snapshot_len));
                self.snapshot_refused = Some(self.usage.map_or(0, |(_, quota)| quota));
            }
            self.share_snapshot_refused(reason);
            self.event(SessionEvent::NotStored { client_id, reason });
            return;
        }
        // A refused thumbnail is dropped and holds nothing (ux-notes 20.10).
        if self.thumbnail_nacked(client_id) {
            return;
        }
        if reason == NackReason::Tagged && self.tagged_nack(client_id) {
            return;
        }
        let mut len = None;
        if let Some(item) = self.outbox.get_mut(&client_id) {
            item.sent = false;
            // The relay did not store it: no record of it can answer it later. No earlier send
            // of it is in the room either (the catch-up before this send would have matched it),
            // so its nonces go too and the set stays bounded by reconnects (c1 review S2).
            item.sent_at = None;
            item.nonces.clear();
            len = Some(u64::try_from(item.plaintext.len()).unwrap_or(u64::MAX));
        }
        self.blocked = Some(reason);
        if reason == NackReason::Full {
            let sealed = len.unwrap_or(0).saturating_add(ENVELOPE_OVERHEAD);
            self.full_cause = Some(full_cause(self.usage, sealed));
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
        if self.snapshot_refused.is_some_and(|refused| quota > refused)
            && self.is_online()
            && self.may_snapshot_whole()
        {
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
    fn a_full_refusal_is_the_rooms_only_when_the_usage_shows_it() {
        assert_eq!(full_cause(Some((1_900, 2_000)), 101), FullCause::Room);
        assert_eq!(full_cause(Some((1_900, 2_000)), 100), FullCause::Cloud);
        assert_eq!(full_cause(Some((10, 2_000)), 50), FullCause::Cloud);
        assert_eq!(full_cause(None, 50), FullCause::Cloud, "no usage yet");
        assert_eq!(full_cause(Some((u64::MAX, 2_000)), 1), FullCause::Room);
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
