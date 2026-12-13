//! The relay's limits against strangers (ADR 17n3 decision 6, criteria 8 to 10): at connect, on
//! a tick, on a push, at the hand-over to pairing or backups.

use super::{Relay, RelayOutput, Source};
use crate::frame::{ClientFrame, ConnectionId, NackReason, RefusalReason, RoomId};

/// How long a connection the limits refused at connect may take to send its first frame (the
/// `Hello` that tells its protocol) before it is closed without a frame.
pub const REFUSED_HELLO_WAIT_MS: u64 = 1_000;
use crate::time::Millis;

impl Relay {
    /// Registers a connection from `source` accepted at `now`; with limits, a source over its
    /// share or a full relay is not counted and is refused at its first frame (criterion 9,
    /// `refused_at_first`).
    pub fn connect_from(&mut self, source: Source, now: Millis) -> ConnectionId {
        self.writing = None;
        let connection = self.connect();
        if let Some(Err(reason)) = self
            .limits
            .as_mut()
            .map(|limits| limits.open(connection, source, now))
        {
            // Not counted; its first frame decides how it is refused (`refused_at_first`).
            self.refusing.insert(connection, (reason, now));
        }
        connection
    }

    /// Time passed: connections not admitted within the admission time, or that will not be
    /// by `ahead_ms` from `now` (the shell's next tick), are closed without a word (criterion 8).
    pub fn tick(&mut self, now: Millis, ahead_ms: u64) -> Vec<RelayOutput> {
        self.writing = None;
        let mut out = Vec::new();
        self.usage_changes(now, &mut out);
        let Some(limits) = self.limits.as_mut() else {
            return out;
        };
        limits.forget_idle(now);
        let overdue = limits.overdue(now.plus(ahead_ms));
        let silent: Vec<ConnectionId> = self
            .refusing
            .iter()
            .filter(|(_, (_, at))| at.plus(REFUSED_HELLO_WAIT_MS) <= now)
            .map(|(c, _)| *c)
            .collect();
        for connection in overdue.into_iter().chain(silent) {
            out.push(RelayOutput::Close { connection });
            out.extend(self.disconnect(connection));
        }
        out
    }

    /// Whether the connection was refused by the limits and waits for its first frame.
    #[must_use]
    pub fn is_refusing(&self, connection: ConnectionId) -> bool {
        self.refusing.contains_key(&connection)
    }

    /// The first frame of a connection the limits refused at connect, `bytes`: a protocol 4
    /// `Hello` gets `Refused{reason}` and a close; anything else (a `Hello` of protocol 1 to 3,
    /// which cannot read the reason, or another frame) a close without a frame.
    pub(super) fn refused_at_first(
        &mut self,
        connection: ConnectionId,
        reason: RefusalReason,
        bytes: &[u8],
        out: &mut Vec<RelayOutput>,
    ) {
        let protocol_4 = matches!(
            ClientFrame::decode(bytes),
            Ok(ClientFrame::Hello { protocol, .. }) if protocol >= 4
        );
        if protocol_4 {
            self.refuse(connection, reason, out);
        } else {
            out.push(RelayOutput::Close { connection });
            out.extend(self.disconnect(connection));
        }
    }

    /// Whether a push of `client_id` in `room` is within the room's rate; one over it is
    /// answered with a `Nack` and goes no further. A push within it is the frame's write.
    pub(super) fn push_allowed(
        &mut self,
        connection: ConnectionId,
        client_id: u64,
        room: RoomId,
        now: Millis,
        out: &mut Vec<RelayOutput>,
    ) -> bool {
        if let Some(limits) = self.limits.as_mut()
            && !limits.record(room, now)
        {
            self.nack(connection, client_id, NackReason::Rate, out);
            return false;
        }
        self.writing = Some((connection, client_id));
        true
    }

    /// The connection's first message made it a pairing (`timed`: false) or a backup
    /// connection: the room relay forgets it, but it stays counted against its source and the
    /// total until it closes (architect review B2); a backup connection keeps the admission
    /// timer, a pairing one is bounded by its slot's lifetime.
    pub fn hand_over(&mut self, connection: ConnectionId, timed: bool) {
        self.writing = None;
        self.connections.remove(&connection);
        self.protocols.remove(&connection);
        if !timed && let Some(limits) = self.limits.as_mut() {
            limits.untimed(connection);
        }
    }
}
