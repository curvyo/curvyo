//! The session's answer to its socket opening or closing, the network coming back, or the clock.

use super::{ClientOutput, ClientSession, SessionEvent, State};
use crate::frame::ClientFrame;
use crate::time::Millis;

impl ClientSession {
    /// The socket opened.
    pub fn connected(&mut self, now: Millis) {
        if self.state != State::Connecting {
            return;
        }
        self.link.heard(now);
        self.state = State::Handshake;
        self.reset_pings();
        self.send_ticket();
        // Subset mode asks for the keyring and `Welcome` only (ADR 17n3 note 2026-12-22); fallen
        // back below protocol 5 it reads the room from 0 first (`fallback_since`).
        let since_seq = if self.is_subset() {
            u64::MAX
        } else {
            self.fallback_since().unwrap_or_else(|| self.cursor())
        };
        self.send(&ClientFrame::Hello {
            protocol: self.protocol,
            room: self.room,
            since_seq,
            identity: self.keys.me(),
        });
    }

    /// The socket closed or failed to open.
    pub fn disconnected(&mut self, now: Millis) {
        if matches!(self.state, State::Ended | State::Idle { .. }) {
            return;
        }
        self.lose(now, false);
    }

    /// The platform reports the network is back (the browser's `online` event): a reconnect
    /// waiting for its backoff is tried now, from the first delay again, so a merge after a long
    /// outage does not wait up to 10 s (criterion 18). Connected or ended: nothing.
    pub fn network_back(&mut self, now: Millis) {
        if let State::Idle { .. } = self.state {
            self.link.reset_backoff();
            self.state = State::Idle { retry_at: now };
            self.tick(now);
        }
    }

    /// Time passed: pings, loss detection, reconnects, presence and invite expiry.
    pub fn tick(&mut self, now: Millis) {
        self.link.ticked(now);
        match self.state {
            State::Ended => return,
            State::Idle { retry_at } => {
                if now >= retry_at {
                    self.state = State::Connecting;
                    self.link.heard(now);
                    self.out.push(ClientOutput::Connect);
                }
                return;
            }
            State::Connecting | State::Handshake | State::Joined { .. } => {
                if self.link.is_lost(now) {
                    self.lose(now, true);
                    return;
                }
            }
        }
        if let State::Joined { caught_up } = self.state {
            if self.link.ping_due(now) {
                self.send_ping();
            }
            if self.full_hold.is_some_and(|at| now >= at) {
                self.full_hold = None;
                let _ = self.flush();
            }
            if self.retry_nacked.is_some_and(|at| now >= at) {
                self.retry_nacked = None;
                // A push that cannot be sealed now waits for the next flush.
                let _ = self.flush();
            }
            if caught_up {
                // A put waits until the room is known to be tagged, which a record can tell.
                self.send_thumbnails();
                self.tick_joined(now);
            }
        }
    }

    pub(super) fn tick_joined(&mut self, now: Millis) {
        if !self.keys.holds_any_key()
            && self
                .invite_expires
                .is_some_and(|expires| expires <= now.unix_seconds())
        {
            self.event(SessionEvent::InviteExpired);
            self.end();
            return;
        }
        self.send_presence(now);
        for connection in self.presence.expire(now) {
            self.event(SessionEvent::PresenceGone { connection });
        }
    }

    /// The link is gone: offline, peers gone, a reconnect scheduled; a return check ends.
    pub(super) fn lose(&mut self, now: Millis, close: bool) {
        let was_online = self.is_online();
        if close {
            self.out.push(ClientOutput::Close);
        }
        if was_online {
            self.event(SessionEvent::Offline);
        }
        self.peers.clear();
        self.nonce = None;
        self.ticketed = None;
        self.grouped = None;
        for connection in self.presence.forget_all() {
            self.event(SessionEvent::PresenceGone { connection });
        }
        for item in self.outbox.values_mut() {
            item.sent = false;
        }
        self.share_link_lost();
        self.tagged_snapshot_not_stored();
        self.subset_lost();
        self.thumbnails_lost();
        let retry_at = self.link.next_attempt(now, &mut self.entropy);
        self.state = State::Idle { retry_at };
    }
}
