//! Linking a room to an account: the admin's signed `Link`, the link table's store write and the
//! owner's byte quota over its linked rooms (ADR zway and k68q notes 2026-12-14, criterion 30).

use curvyo_crypto_core::keyring::Role;
use curvyo_crypto_core::verify;

use super::gate::{Owner, RoomLink};
use super::quota::Allowance;
use super::{Relay, RelayOutput, RoomLog, Stage, StoreOp};
use crate::frame::{
    ConnectionId, LinkKind, LinkOutcome, PROTOCOL_MACHINE, RefusalReason, RelayFrame, RoomId,
};

const LINK_TAG: &[u8] = b"curvyo-link-v1";

/// What an admin signs to link a room: `"curvyo-link-v1" ‖ room [16] ‖ account [16] ‖ kind u8 ‖
/// nonce [32]`, the nonce being the `Challenge` nonce of the connection the frame is sent on and
/// the account the connection's ticket account. It binds the consent to one account and one
/// connection.
#[must_use]
pub fn link_message(room: RoomId, account: [u8; 16], kind: LinkKind, nonce: &[u8; 32]) -> Vec<u8> {
    let mut message = Vec::with_capacity(LINK_TAG.len() + 16 + 16 + 1 + 32);
    message.extend_from_slice(LINK_TAG);
    message.extend_from_slice(&room.0);
    message.extend_from_slice(&account);
    message.push(kind.signed_byte());
    message.extend_from_slice(nonce);
    message
}

impl Relay {
    /// A `Link` from a connection admitted to `room`: obeyed when the connection has an owner,
    /// the signature covers that owner and this connection's nonce and the identity is a current
    /// admin; otherwise `forbidden`. The answer to an accepted `Link` is a [`RelayFrame::LinkDone`]; a `Link`
    /// that is not accepted is a refusal, which ends the connection (`dispatch` refuses on `Err`).
    pub(super) fn on_link(
        &mut self,
        room: RoomId,
        connection: ConnectionId,
        nonce: &[u8; 32],
        request: (LinkKind, &[u8; 64]),
        out: &mut Vec<RelayOutput>,
    ) -> Result<Option<Stage>, RefusalReason> {
        let (kind, signature) = request;
        if !self.is_protocol_4(connection) {
            return Err(RefusalReason::Protocol);
        }
        // `machine` is a kind of protocol 6 (yccg-cloud adrs.md §d.2.1).
        if kind == LinkKind::Machine && self.protocol_of(connection) < PROTOCOL_MACHINE {
            return Err(RefusalReason::Protocol);
        }
        let owner = *self
            .access
            .tickets
            .get(&connection)
            .ok_or(RefusalReason::Forbidden)?;
        let log = self.rooms.get(&room).ok_or(RefusalReason::Protocol)?;
        let member = log.member_of(connection).ok_or(RefusalReason::Protocol)?;
        verify(
            &member,
            &link_message(room, owner.0, kind, nonce),
            signature,
        )
        .map_err(|_| RefusalReason::Forbidden)?;
        if log.keyring().role(&member) != Some(Role::Admin) {
            return Err(RefusalReason::Forbidden);
        }
        if !self.access.enabled(owner) {
            return Err(RefusalReason::AccountDisabled);
        }
        let (outcome, changed) = self.link_room(connection, room, owner, kind);
        if changed {
            out.push(RelayOutput::Store(StoreOp::Links));
        }
        out.push(RelayOutput::Send {
            connection,
            frame: RelayFrame::LinkDone { outcome },
        });
        if changed {
            self.machine_linked(room, out);
        }
        Ok(None)
    }

    /// The outcome of linking `room` to `owner` as `kind`, and whether the link table changed:
    /// another account's room is `linked-room`, a second current group of one account
    /// `linked-account`; a `group` link never goes back to `room`; an unchanged link is `done`
    /// without a write. A room of the owner's old cloud space stays old: `Link{group}` is
    /// `linked-account` (the account has moved on), `Link{room}` `done` without a write.
    /// `Link{machine}` (yccg-cloud adrs.md §d.2.1) links an unlinked room or turns the owner's
    /// `room` link into `machine`; a group, an old link or another account's room is
    /// `linked-room`. A machine link never goes back to `room` and never becomes a group.
    fn link_room(
        &mut self,
        connection: ConnectionId,
        room: RoomId,
        owner: Owner,
        kind: LinkKind,
    ) -> (LinkOutcome, bool) {
        let existing = self.access.links.get(&room).copied();
        if existing.is_some_and(|link| link.owner != owner) {
            return (LinkOutcome::LinkedRoom, false);
        }
        let machine_misfit = match kind {
            LinkKind::Machine => existing.is_some_and(|link| link.group || link.old),
            LinkKind::Group => existing.is_some_and(|link| link.machine),
            LinkKind::Room => false,
        };
        if machine_misfit {
            return (LinkOutcome::LinkedRoom, false);
        }
        if existing.is_some_and(|link| link.old) {
            let outcome = match kind {
                LinkKind::Group => LinkOutcome::LinkedAccount,
                LinkKind::Room | LinkKind::Machine => LinkOutcome::Done,
            };
            return (outcome, false);
        }
        let group = kind == LinkKind::Group || existing.is_some_and(|link| link.group);
        let other_group =
            self.access.links.iter().any(|(other, link)| {
                link.owner == owner && link.group && !link.old && *other != room
            });
        if group && other_group {
            return (LinkOutcome::LinkedAccount, false);
        }
        let machine = kind == LinkKind::Machine || existing.is_some_and(|link| link.machine);
        let wanted = RoomLink {
            owner,
            group,
            machine,
            old: false,
        };
        if existing == Some(wanted) {
            return (LinkOutcome::Done, false);
        }
        self.access.linking(connection, room, existing);
        self.access.links.insert(room, wanted);
        self.access.owners_stale = true;
        (LinkOutcome::Done, true)
    }

    /// The write of [`StoreOp::Links`] failed: the change goes back. The requester of a `Link` is
    /// told `LinkDone{store}` (nothing changed); the creator of a room is closed, its `Welcome`
    /// dropped with the write, and reconnects at once; the connections a machine link gave an
    /// owner lose it again. The shell drops the outputs that followed the failed write.
    pub fn links_failed(&mut self) -> Vec<RelayOutput> {
        let mut out = Vec::new();
        let Some(undo) = self.access.take_linking() else {
            return out;
        };
        match undo.previous {
            Some(link) => self.access.links.insert(undo.room, link),
            None => self.access.links.remove(&undo.room),
        };
        for given in &undo.owners_given {
            self.access.owners.remove(given);
        }
        self.access.owners_stale = true;
        let connection = undo.connection;
        if !self.connections.contains_key(&connection) {
            return out;
        }
        if undo.genesis {
            out.push(RelayOutput::Close { connection });
            out.extend(self.disconnect(connection));
        } else {
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::LinkDone {
                    outcome: LinkOutcome::Store,
                },
            });
        }
        out
    }

    /// What `room` may hold under its owner's quota: the quota less what the owner's other
    /// linked rooms store; `None` for an unlinked room or an owner without a limit.
    fn owner_cap(&self, room: RoomId) -> Option<u64> {
        let link = self.access.links.get(&room)?;
        let quota = self.access.quotas.get(&link.owner)?;
        let others: u64 = self
            .access
            .links
            .iter()
            .filter(|(other, l)| l.owner == link.owner && **other != room)
            .filter_map(|(other, _)| self.rooms.get(other))
            .map(RoomLog::used)
            .sum();
        Some(quota.0.saturating_sub(others))
    }

    /// The room's allowance cut by its owner's quota.
    pub(super) fn owner_allowance(&self, room: RoomId, allowance: Allowance) -> Allowance {
        match self.owner_cap(room) {
            Some(cap) => allowance.capped(cap),
            None => allowance,
        }
    }
}
