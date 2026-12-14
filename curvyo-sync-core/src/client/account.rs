//! A session's account side: the login ticket sent first, the `Link` of its room to the account
//! and the relay's answer (ADR zway and k68q notes 2026-12-14, criteria 29 and 30).

use super::{ClientSession, SessionError, SessionEvent};
use crate::frame::{ClientFrame, LinkKind, LinkOutcome, RoomId, TicketBytes};
use crate::relay::link_message;

impl ClientSession {
    /// Hands the session a login ticket for its next connection, sent as that connection's first
    /// frame before the `Hello`: `ticket` is one use, `account` the account it stands for (the
    /// `Link` signature covers it). `link` is what to link this room to the account as when the
    /// device is an admin: the room once, `Group` for the account's device group, `None` when it
    /// is linked. Call it before every [`Self::connected`]: a reconnect without a new ticket is
    /// an unticketed connection. A session that sent a ticket never falls back to protocol 3.
    pub fn present_ticket(&mut self, account: [u8; 16], ticket: [u8; 32], link: Option<LinkKind>) {
        self.account = Some(account);
        self.ticket = Some(ticket);
        self.link_goal = link;
    }

    /// Names the device group room of this device, sent as the first frame of a connection that
    /// has no ticket (a desktop of a linked group acts for its account by it, also after the
    /// grace). A ticket wins. Call it once; it is sent on every connection.
    pub fn name_device_group(&mut self, room: RoomId) {
        self.device_group = Some(room);
    }

    /// Links this room to the account as `kind` (the user chose "Link to my account"): sent now,
    /// or at the next catch-up of a ticketed connection. The answer is
    /// [`SessionEvent::LinkDone`].
    ///
    /// # Errors
    /// `Ended`; online, also `NotAdmin` and `NotAMember`. Offline, or without a ticket on the
    /// open connection, nothing is sent now: the goal waits for a ticketed connection.
    pub fn link_to_account(&mut self, kind: LinkKind) -> Result<(), SessionError> {
        if self.state == super::State::Ended {
            return Err(SessionError::Ended);
        }
        self.link_goal = Some(kind);
        if self.is_online() {
            self.require_admin()?;
            self.link_if_wanted();
        }
        Ok(())
    }

    /// The ticket of this connection's first frame, if one was handed over.
    pub(super) fn send_ticket(&mut self) {
        self.ticketed = None;
        self.grouped = None;
        if let Some(ticket) = self.ticket.take() {
            self.send(&ClientFrame::Ticket {
                ticket: TicketBytes(ticket),
            });
            self.ticketed = self.account;
        } else if let Some(room) = self
            .device_group
            .filter(|_| self.protocol >= crate::frame::PROTOCOL_VERSION)
        {
            self.send(&ClientFrame::DeviceGroup { room });
            self.grouped = Some(room);
        }
    }

    /// Sends the `Link` this session still wants on a ticketed connection, where the device is
    /// an admin and the connection is caught up.
    pub(super) fn link_if_wanted(&mut self) {
        let (Some(kind), Some(account), Some(nonce)) = (self.link_goal, self.ticketed, self.nonce)
        else {
            return;
        };
        if self.require_admin().is_err() {
            return;
        }
        let signature = self
            .keys
            .identity
            .sign(&link_message(self.room, account, kind, &nonce));
        self.send(&ClientFrame::Link { kind, signature });
    }

    /// The relay's answer to a `Link`: any but `Store` settles it.
    pub(super) fn on_link_done(&mut self, outcome: LinkOutcome) {
        if outcome != LinkOutcome::Store {
            self.link_goal = None;
        }
        self.event(SessionEvent::LinkDone(outcome));
    }
}
