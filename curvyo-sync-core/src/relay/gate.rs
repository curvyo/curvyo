//! The cloud's login rule as data the server passes in: which connections may open, create and
//! link rooms (ADR zway and k68q notes 2026-12-14, criteria 21, 29, 30, 34, 41).
//!
//! The relay knows [`Owner`]s as 16 opaque bytes: no session, ticket or `OpenID` notion lives
//! here. The server builds the [`Gate`] from its accounts, redeems tickets itself and tells the
//! relay the owner each ticket stands for.

use std::collections::{BTreeMap, BTreeSet};

use super::quota::Bytes;
use super::{Relay, RelayOutput, Stage};
use crate::frame::{ConnectionId, RefusalReason, RelayFrame, RoomId};
use crate::time::Millis;

/// An account as the relay sees it: 16 opaque bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Owner(pub [u8; 16]);

/// Whether the cloud asks for a login.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Login {
    /// No login is asked for (the effective login `off` and `optional`).
    #[default]
    Open,
    /// A login is asked for: a new room needs an owner at once, and every connection does from
    /// `grace_end` on.
    Required {
        /// The first moment a connection without an owner is refused.
        grace_end: Millis,
    },
}

/// The login rule and the accounts that may act.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gate {
    /// Whether a login is asked for.
    pub login: Login,
    /// The accounts that may act. A deleted or unknown account is not in it, so one rule
    /// refuses it.
    pub enabled: BTreeSet<Owner>,
    /// The accounts whose deletion has begun (they are not in `enabled` either). A room linked
    /// to one is refused `deleted`, not `account-disabled`: the account does not come back, and
    /// the room is about to be, or already is, gone (`specs/yccg-cloud` b2b UX fix M1).
    pub deleting: BTreeSet<Owner>,
    /// Each account's display name (ADR k68q decision 4) for the frame `Owner` of a machine-linked
    /// room (yccg-cloud adrs.md §d.2.1); empty when login is `off`; unlisted is the empty name.
    pub names: BTreeMap<Owner, String>,
}

/// What a room is linked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomLink {
    /// The account whose storage the room counts against.
    pub owner: Owner,
    /// Whether the room is a device group of the account (at most one current per account).
    pub group: bool,
    /// Whether the room is a connector's machine room of the account (`Link{machine}`, protocol
    /// 6): its proven members are admitted acting for the account, after the grace too.
    pub machine: bool,
    /// Whether the link belongs to the account's old cloud space (criterion 32d): it still counts
    /// against the account and its group still names the account's devices, but it never becomes
    /// current again.
    pub old: bool,
}

/// A link change whose store write is being carried out, which a failed write undoes.
struct Linking {
    /// The connection that caused the change: told `LinkDone{store}` for a `Link`, closed for a
    /// genesis (its `Welcome` is dropped with the failed write, so it reconnects).
    connection: ConnectionId,
    genesis: bool,
    room: RoomId,
    previous: Option<RoomLink>,
    /// The connections a machine link gave an owner they did not have (yccg-cloud adrs.md
    /// §d.2.1): a failed write takes those owners back.
    owners_given: Vec<ConnectionId>,
}

/// A link change a failed write takes back.
pub(super) struct LinkUndo {
    pub(super) connection: ConnectionId,
    pub(super) genesis: bool,
    pub(super) room: RoomId,
    pub(super) previous: Option<RoomLink>,
    pub(super) owners_given: Vec<ConnectionId>,
}

/// Everything the login rule keeps: the gate, the links, each connection's owner and the byte
/// quotas per owner.
#[derive(Default)]
pub(super) struct Access {
    pub(super) gate: Gate,
    pub(super) links: BTreeMap<RoomId, RoomLink>,
    /// The owner each connection acts for, from its ticket until it closes (also after a
    /// hand-over to pairing or backups).
    pub(super) owners: BTreeMap<ConnectionId, Owner>,
    /// The account of the ticket a connection presented, which only a ticket gives: a `Link`
    /// needs it (the admin's consent in a signed-in app), a device group's account does not.
    pub(super) tickets: BTreeMap<ConnectionId, Owner>,
    /// The device group room each unticketed connection named (`DeviceGroup`).
    pub(super) groups: BTreeMap<ConnectionId, RoomId>,
    /// A group's keyring or link changed: the named-group owners are derived again.
    pub(super) owners_stale: bool,
    /// The most each owner's linked rooms store together; none listed is unlimited.
    pub(super) quotas: BTreeMap<Owner, Bytes>,
    /// Rooms in which an admitted connection sent `Serving` since the process started (memory
    /// only, yccg-cloud adrs.md §d.2.1).
    pub(super) serving_rooms: BTreeSet<RoomId>,
    linking: Option<Linking>,
    /// When the open connections are checked once more against the grace's end.
    sweep_at: Option<Millis>,
}

impl Access {
    pub(super) fn requires_login(&self) -> bool {
        matches!(self.gate.login, Login::Required { .. })
    }

    pub(super) fn enabled(&self, owner: Owner) -> bool {
        self.gate.enabled.contains(&owner)
    }

    /// What a room linked to `owner` is refused while `owner` may not act: `deleted` while the
    /// account is being deleted, else `account-disabled`.
    fn room_owner_refusal(&self, owner: Owner) -> RefusalReason {
        if self.gate.deleting.contains(&owner) {
            RefusalReason::Deleted
        } else {
            RefusalReason::AccountDisabled
        }
    }

    /// The refusal of `room` for its link's owner, if that account may not act.
    fn linked_refusal(&self, room: RoomId) -> Option<RefusalReason> {
        let link = self.links.get(&room)?;
        (!self.enabled(link.owner)).then(|| self.room_owner_refusal(link.owner))
    }

    /// The grace's end in Unix seconds while it still runs at `now`.
    pub(super) fn grace_running(&self, now: Millis) -> Option<u64> {
        match self.gate.login {
            Login::Required { grace_end } if now < grace_end => Some(grace_end.unix_seconds()),
            _ => None,
        }
    }

    /// Whether a connection without an owner is refused at `now`.
    fn unowned_refused(&self, now: Millis) -> bool {
        matches!(self.gate.login, Login::Required { grace_end } if now >= grace_end)
    }

    /// The refusal for a proven identity entering `room`, in the order of the pass: a room
    /// linked to an account that may not act, an owner that may not act (criterion 34: the
    /// account's devices, by ticket or by the group they name), a connection without an owner
    /// past the grace.
    pub(super) fn proof_refusal(
        &self,
        room: RoomId,
        owner: Option<Owner>,
        now: Millis,
    ) -> Result<(), RefusalReason> {
        if let Some(reason) = self.linked_refusal(room) {
            return Err(reason);
        }
        if owner.is_some_and(|owner| !self.enabled(owner)) {
            return Err(RefusalReason::AccountDisabled);
        }
        if owner.is_none() && self.unowned_refused(now) {
            return Err(RefusalReason::LoginRequired);
        }
        Ok(())
    }

    /// A genesis creates a room: it needs an owner on a required cloud (also in the grace), and
    /// an owner links it; old when the owner comes from an old group link the connection named
    /// without a ticket (it belongs to that group's space). Returns whether the room was linked.
    pub(super) fn link_genesis(
        &mut self,
        connection: ConnectionId,
        room: RoomId,
    ) -> Result<bool, RefusalReason> {
        let Some(owner) = self.owners.get(&connection).copied() else {
            return if self.requires_login() {
                Err(RefusalReason::LoginRequired)
            } else {
                Ok(false)
            };
        };
        let old = !self.tickets.contains_key(&connection)
            && self
                .groups
                .get(&connection)
                .and_then(|group| self.links.get(group))
                .is_some_and(|link| link.old && link.owner == owner);
        self.links.insert(
            room,
            RoomLink {
                owner,
                group: false,
                machine: false,
                old,
            },
        );
        self.linking = Some(Linking {
            connection,
            genesis: true,
            room,
            previous: None,
            owners_given: Vec::new(),
        });
        Ok(true)
    }

    /// Remembers the link change `connection` asked for, for a failed write to undo.
    pub(super) fn linking(
        &mut self,
        connection: ConnectionId,
        room: RoomId,
        previous: Option<RoomLink>,
    ) {
        self.linking = Some(Linking {
            connection,
            genesis: false,
            room,
            previous,
            owners_given: Vec::new(),
        });
    }

    /// `connection` acts for the machine link's account since the change awaiting its write.
    pub(super) fn owner_given(&mut self, connection: ConnectionId) {
        if let Some(linking) = self.linking.as_mut() {
            linking.owners_given.push(connection);
        }
    }

    pub(super) fn clear_linking(&mut self) {
        self.linking = None;
    }

    /// The link change awaiting its write: who asked, the room and what it was before.
    pub(super) fn take_linking(&mut self) -> Option<LinkUndo> {
        self.linking.take().map(|l| LinkUndo {
            connection: l.connection,
            genesis: l.genesis,
            room: l.room,
            previous: l.previous,
            owners_given: l.owners_given,
        })
    }
}

impl Relay {
    /// The relay with the server's login rule at its start (before any connection).
    #[must_use]
    pub fn with_gate(mut self, gate: Gate) -> Self {
        self.access.sweep_at = sweep_of(&gate, Millis(0));
        self.access.gate = gate;
        self
    }

    /// The relay with the room links the server stored. Links to a deleted room are dropped, so
    /// call this after [`Self::with_tombstones`].
    #[must_use]
    pub fn with_links(mut self, links: impl IntoIterator<Item = (RoomId, RoomLink)>) -> Self {
        for (room, link) in links {
            if !self.tombstones.contains(&room) {
                self.access.links.insert(room, link);
            }
        }
        self
    }

    /// The login rule in force.
    #[must_use]
    pub fn gate(&self) -> &Gate {
        &self.access.gate
    }

    /// The room links, for the server to write after a [`super::StoreOp::Links`].
    #[must_use]
    pub fn links(&self) -> &BTreeMap<RoomId, RoomLink> {
        &self.access.links
    }

    /// The rooms linked to `owner`, ascending.
    #[must_use]
    pub fn owner_rooms(&self, owner: Owner) -> Vec<RoomId> {
        self.access
            .links
            .iter()
            .filter(|(_, link)| link.owner == owner)
            .map(|(room, _)| *room)
            .collect()
    }

    /// Sets the most each owner's linked rooms store together (the server's start and every
    /// settings change); an owner not listed has no limit. Lowering one deletes nothing. A change
    /// is told every connection at the next tick.
    pub fn set_owner_quotas(&mut self, quotas: BTreeMap<Owner, Bytes>) {
        if self.access.quotas != quotas {
            self.owner_quotas_changed();
        }
        self.access.quotas = quotas;
    }

    /// Replaces the login rule and closes every connection it refuses: a protocol 4 connection
    /// gets `Refused{reason}` first, one of protocol 1 to 3 `Refused{protocol}`, a pairing or
    /// backup connection is closed. An unowned connection admitted while a new grace runs is told
    /// its end (`Grace`).
    pub fn set_gate(&mut self, gate: Gate, now: Millis) -> Vec<RelayOutput> {
        self.writing = None;
        self.deleting_rooms.clear();
        self.access.clear_linking();
        let before = self.access.gate.login;
        let names_before = std::mem::take(&mut self.access.gate.names);
        let grace_was_running = self.access.grace_running(now).is_some();
        self.access.sweep_at = sweep_of(&gate, now);
        self.access.gate = gate;
        let mut out = Vec::new();
        self.refresh_owners(now, false, &mut out);
        self.recheck(now, &mut out);
        if before != self.access.gate.login {
            self.regrace(now, grace_was_running, &mut out);
        }
        self.owner_names_changed(&names_before, &mut out);
        self.flush_channels(&mut out);
        out
    }

    /// The hub redeemed `connection`'s `Ticket`: `owner` is the account it stands for, `None`
    /// when the relay does not know it, it was used or it expired (`login-required`, which counts
    /// as a failed proof of the source). An owner that may not act is `account-disabled`. The
    /// connection stays fresh, its next frame routes; a `Ticket` anywhere but first is
    /// `protocol`.
    pub fn ticket(
        &mut self,
        connection: ConnectionId,
        owner: Option<Owner>,
        now: Millis,
    ) -> Vec<RelayOutput> {
        self.writing = None;
        self.deleting_rooms.clear();
        self.access.clear_linking();
        let mut out = Vec::new();
        if let Some((reason, _)) = self.refusing.remove(&connection) {
            self.refuse(connection, reason, &mut out);
            return out;
        }
        let fresh = matches!(self.connections.get(&connection), Some(Stage::Fresh));
        if !fresh
            || self.access.tickets.contains_key(&connection)
            || self.access.groups.contains_key(&connection)
        {
            if self.connections.contains_key(&connection) {
                self.refuse(connection, RefusalReason::Protocol, &mut out);
            }
            return out;
        }
        match owner {
            None => {
                if let Some(limits) = self.limits.as_mut() {
                    limits.failed_proof(connection, now);
                }
                self.refuse(connection, RefusalReason::LoginRequired, &mut out);
            }
            Some(owner) if !self.access.enabled(owner) => {
                self.refuse(connection, RefusalReason::AccountDisabled, &mut out);
            }
            Some(owner) => {
                self.access.tickets.insert(connection, owner);
                self.access.owners.insert(connection, owner);
            }
        }
        out
    }

    /// The account of the ticket `connection` presented, which a backup connection acts for.
    #[must_use]
    pub fn ticket_owner(&self, connection: ConnectionId) -> Option<Owner> {
        self.access.tickets.get(&connection).copied()
    }

    /// Whether `connection` may write a backup now: a required cloud asks for an owner after the
    /// grace (reading one is never asked, criterion 29). The hub closes a refused one without a
    /// frame.
    #[must_use]
    pub fn backup_write_allowed(&self, connection: ConnectionId, now: Millis) -> bool {
        match self.access.owners.get(&connection) {
            Some(owner) => self.access.enabled(*owner),
            None => !self.access.unowned_refused(now),
        }
    }

    /// The `Grace` of a connection just admitted without an owner while the grace runs: right
    /// after its `Welcome`.
    pub(super) fn grace_after_welcome(
        &self,
        connection: ConnectionId,
        now: Millis,
        out: &mut Vec<RelayOutput>,
    ) {
        let Some(end) = self.access.grace_running(now) else {
            return;
        };
        if !self.is_protocol_4(connection) || self.access.owners.contains_key(&connection) {
            return;
        }
        let welcome = out.iter().position(|o| {
            matches!(
                o,
                RelayOutput::Send { connection: c, frame: RelayFrame::Welcome { .. } }
                    if *c == connection
            )
        });
        let at = welcome.map_or(out.len(), |i| i + 1);
        out.insert(
            at,
            RelayOutput::Send {
                connection,
                frame: RelayFrame::Grace { end },
            },
        );
    }

    /// The first tick at or after the grace's end checks the open connections once.
    pub(super) fn grace_sweep(&mut self, now: Millis, out: &mut Vec<RelayOutput>) {
        if self.access.sweep_at.is_some_and(|at| now >= at) {
            self.access.sweep_at = None;
            self.recheck(now, out);
        }
    }

    /// Tells the admitted protocol 4 connections without an owner the grace's end; when the gate
    /// left a running grace (login no longer `required`) the end is 0, which they take as none.
    fn regrace(&mut self, now: Millis, was_running: bool, out: &mut Vec<RelayOutput>) {
        let end = match self.access.grace_running(now) {
            Some(end) => end,
            None if was_running => 0,
            None => return,
        };
        for (&connection, stage) in &self.connections {
            if matches!(stage, Stage::Admitted { .. })
                && self.is_protocol_4(connection)
                && !self.access.owners.contains_key(&connection)
            {
                out.push(RelayOutput::Send {
                    connection,
                    frame: RelayFrame::Grace { end },
                });
            }
        }
    }

    /// Checks every open connection against the gate and closes what it refuses.
    fn recheck(&mut self, now: Millis, out: &mut Vec<RelayOutput>) {
        let open: Vec<ConnectionId> = self.connections.keys().copied().collect();
        for connection in open {
            if let Some(reason) = self.standing_refusal(connection, now) {
                self.refuse(connection, reason, out);
            }
        }
        let handed: Vec<ConnectionId> = self
            .access
            .owners
            .iter()
            .filter(|(c, owner)| !self.connections.contains_key(c) && !self.access.enabled(**owner))
            .map(|(c, _)| *c)
            .collect();
        for connection in handed {
            out.push(RelayOutput::Close { connection });
            out.extend(self.disconnect(connection));
        }
    }

    /// Why an open connection may no longer stay, by the rules of `Hello` and `Proof`.
    pub(super) fn standing_refusal(
        &self,
        connection: ConnectionId,
        now: Millis,
    ) -> Option<RefusalReason> {
        if self.refusing.contains_key(&connection) {
            return None;
        }
        let stage = self.connections.get(&connection)?;
        let owner = self.access.owners.get(&connection).copied();
        // A room whose account is being deleted says so; a device of such an account in another
        // account's room is only told the account may not act.
        if let Stage::Admitted { room, .. } | Stage::Proven { room, .. } = *stage
            && let Some(reason) = self.access.linked_refusal(room)
        {
            return Some(reason);
        }
        if owner.is_some_and(|owner| !self.access.enabled(owner)) {
            return Some(RefusalReason::AccountDisabled);
        }
        if self.access.requires_login() && self.protocols.get(&connection).is_some_and(|p| *p < 4) {
            return Some(RefusalReason::Protocol);
        }
        let room = match *stage {
            Stage::Admitted { room, .. } | Stage::Proven { room, .. } => room,
            Stage::Fresh | Stage::Challenged { .. } => return None,
        };
        self.access.proof_refusal(room, owner, now).err()
    }
}

/// When the open connections must be checked once more: at the grace's end, if it lies ahead.
fn sweep_of(gate: &Gate, now: Millis) -> Option<Millis> {
    match gate.login {
        Login::Required { grace_end } if now < grace_end => Some(grace_end),
        _ => None,
    }
}
