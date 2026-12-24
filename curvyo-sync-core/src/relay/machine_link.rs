//! A connector's machine room (yccg-cloud adrs.md §d.2.1, criteria 67, 77, 86): which rooms are
//! machine rooms, the account their proven members act for, and the frame `Owner` naming it.

use std::collections::BTreeMap;

use curvyo_crypto_core::MemberId;

use super::gate::{Access, Owner};
use super::{Relay, RelayFrame, RelayOutput, Stage};
use crate::frame::{ConnectionId, PROTOCOL_MACHINE, RoomId};
use crate::time::Millis;

/// What the operator sees of a connector's room (criterion 87, adrs.md §d.2.13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorPresence {
    /// A connection that sent `Serving` is admitted; when the newest one sent it.
    Online {
        /// The time of its `Serving`, which a connector sends right after its `Welcome`.
        since: Millis,
    },
    /// No such connection is admitted now.
    Offline,
}

impl Access {
    /// Whether `room` is a machine room: one linked as `machine` or one in which a connection
    /// sent `Serving`. It admits protocol 6 and later only, after a valid proof.
    pub(super) fn is_machine_room(&self, room: RoomId) -> bool {
        self.serving_rooms.contains(&room) || self.machine_link(room).is_some()
    }

    /// The account `room` is linked to as a machine room.
    pub(super) fn machine_link(&self, room: RoomId) -> Option<Owner> {
        self.links
            .get(&room)
            .filter(|link| link.machine)
            .map(|link| link.owner)
    }

    /// The display name the gate gives `owner`; empty when it gives none.
    fn owner_name(&self, owner: Owner) -> String {
        self.gate.names.get(&owner).cloned().unwrap_or_default()
    }
}

impl Relay {
    /// Whether `room` is a connector's room (linked as `machine`, or a connection sent `Serving`
    /// in it since the process started) and whether its connector is admitted now; `None` for
    /// any other room. The operator learns nothing else of a machine.
    #[must_use]
    pub fn connector_presence(&self, room: &RoomId) -> Option<ConnectorPresence> {
        if !self.access.is_machine_room(*room) {
            return None;
        }
        let since = self
            .serving
            .iter()
            .filter(|(c, _)| {
                matches!(self.connections.get(c), Some(Stage::Admitted { room: r, .. }) if r == room)
            })
            .map(|(_, at)| *at)
            .max();
        Some(since.map_or(ConnectorPresence::Offline, |since| {
            ConnectorPresence::Online { since }
        }))
    }

    /// The account a proven identity acts for in a machine-linked room: the link's account when
    /// the room's keyring lists `member` as a current member (no ticket needed, after the grace
    /// too); `None` for any other room or identity.
    pub(super) fn machine_owner(
        &self,
        connection: ConnectionId,
        member: &MemberId,
    ) -> Option<Owner> {
        let room = match *self.connections.get(&connection)? {
            Stage::Challenged { room, .. }
            | Stage::Proven { room, .. }
            | Stage::Admitted { room, .. } => room,
            Stage::Fresh => return None,
        };
        let owner = self.access.machine_link(room)?;
        let listed = self
            .rooms
            .get(&room)
            .is_some_and(|log| log.keyring().role(member).is_some());
        listed.then_some(owner)
    }

    /// `Owner{name}` to a connection just admitted to `room`, when the room is linked as
    /// `machine` and the connection speaks protocol 6 or later; nothing in any other room.
    pub(super) fn owner_after_welcome(
        &self,
        connection: ConnectionId,
        room: RoomId,
        out: &mut Vec<RelayOutput>,
    ) {
        let Some(owner) = self.access.machine_link(room) else {
            return;
        };
        if self.protocol_of(connection) >= PROTOCOL_MACHINE {
            out.push(RelayOutput::Send {
                connection,
                frame: RelayFrame::Owner {
                    name: self.access.owner_name(owner),
                },
            });
        }
    }

    /// `room` was just linked as `machine`: its admitted connections without an owner act for
    /// the link's account from now on, and each of protocol 6 or later is told `Owner`. A failed
    /// write of the link takes those owners back ([`Relay::links_failed`]); the `Owner` frames
    /// follow the store operation, so the shell drops them with it.
    pub(super) fn machine_linked(&mut self, room: RoomId, out: &mut Vec<RelayOutput>) {
        let Some(owner) = self.access.machine_link(room) else {
            return;
        };
        let connections = self
            .rooms
            .get(&room)
            .map(super::RoomLog::connections)
            .unwrap_or_default();
        for connection in connections {
            if let std::collections::btree_map::Entry::Vacant(place) =
                self.access.owners.entry(connection)
            {
                place.insert(owner);
                self.access.owner_given(connection);
            }
            self.owner_after_welcome(connection, room, out);
        }
    }

    /// After a gate change: `Owner` once more in each machine-linked room whose account's name
    /// changed, to its admitted connections of protocol 6 or later.
    pub(super) fn owner_names_changed(
        &self,
        before: &BTreeMap<Owner, String>,
        out: &mut Vec<RelayOutput>,
    ) {
        for (room, link) in &self.access.links {
            if !link.machine || before.get(&link.owner) == self.access.gate.names.get(&link.owner) {
                continue;
            }
            let Some(log) = self.rooms.get(room) else {
                continue;
            };
            for connection in log.connections() {
                self.owner_after_welcome(connection, *room, out);
            }
        }
    }
}
