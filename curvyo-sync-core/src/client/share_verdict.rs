//! Whether a new share's first snapshot was stored (ux-notes 18.10 answer A4, ADR 0040 note
//! 2026-12-17): a `Ping` after the snapshot's last frame; its `Pong` closes the wait, because the
//! relay answers one connection's frames in order, and a `Nack{0}` before it is the refusal.
//!
//! A retry drives the same session: it reconnects now while the genesis is not admitted (the
//! same genesis goes out; the relay drops a repeated one once the room holds it) and asks for
//! the snapshot again while it is not stored. There is never a second genesis for the room.
//!
//! Limit: "stored" means no `Nack` came before the `Pong`. The relay also takes a snapshot without
//! storing it and without a `Nack` when it covers less than the stored one
//! (`relay/room_snapshot.rs`) or while another connection of the room stages one (`Staged::Ignored`
//! in `relay/snapshot.rs`, e.g. a half-open older connection after a retry). Both are improbable
//! for a fresh room; `docs/technical-debt.md` keeps the gap.

use super::{ClientSession, SessionEvent, State};
use crate::frame::NackReason;
use crate::time::Millis;

/// Where a new share's first snapshot stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareSnapshot {
    /// Not stored yet: due, sent without an answer, or its connection was lost.
    Waiting,
    /// The relay stored it: the room is made.
    Stored,
    /// The relay did not store it, and why; [`ClientSession::full_cause`] tells which quota a
    /// `Full` met.
    Refused(NackReason),
}

/// The session's own view, finer than [`ShareSnapshot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShareState {
    /// Asked of the app, or to be asked again.
    Due,
    /// Sent with the verdict `Ping` after it.
    Sent,
    Stored,
    Refused(NackReason),
}

impl ClientSession {
    /// Where this session's share snapshot stands; `None` for a session that did not start a
    /// share or has not been admitted with it yet.
    #[must_use]
    pub fn share_snapshot(&self) -> Option<ShareSnapshot> {
        self.share_snapshot.map(|state| match state {
            ShareState::Due | ShareState::Sent => ShareSnapshot::Waiting,
            ShareState::Stored => ShareSnapshot::Stored,
            ShareState::Refused(reason) => ShareSnapshot::Refused(reason),
        })
    }

    /// Create pressed again after "not made" (A4): a session that is not online reconnects now
    /// (a share whose genesis was not admitted sends the same genesis again); an online one
    /// whose share snapshot is not stored and not in flight asks the app for it again
    /// ([`SessionEvent::SnapshotDue`]). Nothing for an ended session or a stored snapshot.
    pub fn retry_share(&mut self, now: Millis) {
        match self.state {
            State::Ended => {}
            State::Idle { .. } => self.network_back(now),
            State::Connecting | State::Handshake | State::Joined { caught_up: false } => {
                self.lose(now, true);
                self.network_back(now);
            }
            State::Joined { caught_up: true } => {
                if matches!(
                    self.share_snapshot,
                    Some(ShareState::Due | ShareState::Refused(_))
                ) {
                    self.ask_share_snapshot();
                }
            }
        }
    }

    /// The share was admitted and caught up: its snapshot is asked of the app.
    pub(super) fn ask_share_snapshot(&mut self) {
        self.share_snapshot = Some(ShareState::Due);
        self.snapshot_asked = true;
        let covers_seq = self.cursor();
        self.event(SessionEvent::SnapshotDue { covers_seq });
    }

    /// A reconnect caught up with the share snapshot's verdict still open: asked again.
    pub(super) fn ask_share_snapshot_again(&mut self) -> bool {
        if self.share_snapshot == Some(ShareState::Due) && !self.snapshot_asked {
            self.ask_share_snapshot();
            return true;
        }
        false
    }

    /// A snapshot's frames went out: the share's is followed by its verdict `Ping`.
    pub(super) fn snapshot_sent(&mut self) {
        if matches!(
            self.share_snapshot,
            Some(ShareState::Due | ShareState::Refused(_))
        ) {
            self.share_snapshot = Some(ShareState::Sent);
            self.send_verdict_ping();
        }
    }

    /// The `Pong` of the verdict `Ping`: no `Nack` came before it, so the snapshot is stored. A
    /// full state that the earlier refusal of this snapshot set ends with it, unless a push is
    /// still held as full.
    pub(super) fn verdict_ponged(&mut self) {
        if self.share_snapshot != Some(ShareState::Sent) {
            return;
        }
        self.share_snapshot = Some(ShareState::Stored);
        self.snapshot_refused = None;
        if self.blocked == Some(NackReason::Full) && self.full_hold.is_none() {
            self.blocked = None;
        }
    }

    /// A `Nack{0}`: the share snapshot in flight was refused.
    pub(super) fn share_snapshot_refused(&mut self, reason: NackReason) {
        if self.share_snapshot == Some(ShareState::Sent) {
            self.share_snapshot = Some(ShareState::Refused(reason));
        }
    }

    /// The connection was lost with the verdict open: due again, asked at the next catch-up.
    pub(super) fn share_link_lost(&mut self) {
        if self.share_snapshot == Some(ShareState::Sent) {
            self.share_snapshot = Some(ShareState::Due);
            self.snapshot_asked = false;
        }
    }
}
