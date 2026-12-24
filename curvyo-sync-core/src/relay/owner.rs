//! Which account an open connection acts for: derived at its proof and again whenever the group
//! it named, that group's link or its keyring changes (criterion 34, Frage n3zg answer A).

use curvyo_crypto_core::MemberId;

use super::gate::Owner;
use super::{Relay, RelayFrame, RelayOutput, Stage};
use crate::frame::ConnectionId;
use crate::time::Millis;

impl Relay {
    /// Fixes the owner of `connection` as [`Self::owner_at_proof`] derives it.
    pub(super) fn settle_owner(&mut self, connection: ConnectionId, member: &MemberId) {
        match self.owner_at_proof(connection, member) {
            Some(owner) => self.access.owners.insert(connection, owner),
            None => self.access.owners.remove(&connection),
        };
    }

    /// The owner a connection acts for once its identity is proven.
    ///
    /// **Frage n3zg: A** (the customer's answer of 2026-12-14). The owner is the account of the
    /// connection's ticket; else the account of the `group` link of the room the connection
    /// named (`DeviceGroup`) when that room's keyring lists `member` as a current member; else
    /// none, with no refusal. Not "any linked group that lists the identity": an admin can add
    /// any public key to his own group without its consent, so only the group the device names
    /// itself counts. Every other rule reads the owner this returns; answer B would return the
    /// ticket's account only. Last, a current member of a room linked as `machine` acts for the
    /// link's account.
    pub(super) fn owner_at_proof(
        &self,
        connection: ConnectionId,
        member: &MemberId,
    ) -> Option<Owner> {
        if let Some(owner) = self.access.tickets.get(&connection) {
            return Some(*owner);
        }
        let named = self.access.groups.get(&connection).and_then(|group| {
            let link = self.access.links.get(group).filter(|link| link.group)?;
            let listed = self
                .rooms
                .get(group)
                .is_some_and(|log| log.keyring().role(member).is_some());
            listed.then_some(link.owner)
        });
        // A proven member of a machine-linked room acts for the link's account (yccg-cloud
        // adrs.md §d.2.1, criterion 86).
        named.or_else(|| self.machine_owner(connection, member))
    }

    /// Derives again the owner of every open connection that named a group, after that group's
    /// keyring, its link or the gate changed. During the grace a connection that gained an owner
    /// is told `Grace{end: 0}` (none applies to it), one that lost it `Grace{end}`; after the
    /// grace one that lost it is refused `login-required` at once. `tell` is false when the
    /// caller tells the grace itself.
    pub(super) fn refresh_owners(&mut self, now: Millis, tell: bool, out: &mut Vec<RelayOutput>) {
        self.access.owners_stale = false;
        let named: Vec<ConnectionId> = self.access.groups.keys().copied().collect();
        for connection in named {
            let Some(member) = self.proven_member(connection) else {
                continue;
            };
            let before = self.access.owners.get(&connection).copied();
            self.settle_owner(connection, &member);
            let after = self.access.owners.get(&connection).copied();
            if before.is_some() == after.is_some() || !tell || !self.is_protocol_4(connection) {
                continue;
            }
            if let Some(end) = self.access.grace_running(now) {
                let end = if after.is_some() { 0 } else { end };
                out.push(RelayOutput::Send {
                    connection,
                    frame: RelayFrame::Grace { end },
                });
            }
        }
        let named: Vec<ConnectionId> = self.access.groups.keys().copied().collect();
        for connection in named {
            if let Some(reason) = self.standing_refusal(connection, now) {
                self.refuse(connection, reason, out);
            }
        }
    }

    /// The identity an open connection proved, once it has.
    fn proven_member(&self, connection: ConnectionId) -> Option<MemberId> {
        match *self.connections.get(&connection)? {
            Stage::Admitted { room, .. } => self.rooms.get(&room)?.member_of(connection),
            Stage::Proven { member, .. } => Some(member),
            Stage::Fresh | Stage::Challenged { .. } => None,
        }
    }
}
