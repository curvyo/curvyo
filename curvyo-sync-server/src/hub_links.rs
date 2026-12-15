//! The hub's side of accounts (ADR zway and k68q notes 2026-12-14): the tickets it holds, the
//! relay's login gate, the links file it owns, and the numbers it gives the accounts task.
//!
//! The rule of this module: **the hub never waits on the accounts task.** The accounts task asks
//! the hub (a gate to put in force, a count, a room list) and the hub answers from what it holds;
//! it learns of a ticket's account from the HTTP handler, which asked the accounts task first.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use curvyo_account_core::audit::{self, Event};
use curvyo_account_core::links_file::{Link, LinkKind, RoomRef};
use curvyo_account_core::{AccountId, TokenHash, UnixTime};
use curvyo_sync_core::{Bytes, Gate, Millis, Owner, RoomId, RoomLink};
use tokio::sync::oneshot;

use super::{Hub, HubError};
use crate::accounts_store;
use crate::admin_wire_accounts::RoomCounts;
use crate::clock;
use crate::links_store;
use crate::login_gate::{account_of, owner_of};
use crate::store::StoreError;

/// What an account's linked rooms add up to, for `/api/account`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AccountUsage {
    /// The linked rooms.
    pub(crate) rooms: u64,
    /// The bytes they store.
    pub(crate) bytes: u64,
    /// The account's device group room.
    pub(crate) linked_group: Option<RoomId>,
}

/// One linked room as the disable warning shows it (no name of a document or device exists on the
/// server).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RoomView {
    pub(crate) room: RoomId,
    pub(crate) bytes: u64,
    /// The newest modification time of the room's files, Unix seconds; 0 when unknown.
    pub(crate) last_write: u64,
    /// The current members of the room's keyring.
    pub(crate) members: u64,
    /// The connections admitted to it now.
    pub(crate) online: u64,
    /// The other accounts whose device group room lists a member of this room.
    pub(crate) sharing: Vec<AccountId>,
    /// The members of its keyring that no linked device group room lists.
    pub(crate) without_account: u64,
}

impl Hub {
    /// Holds a ticket for `account`; `false` when the table is full.
    pub(super) fn issue_ticket(&mut self, hash: TokenHash, account: AccountId) -> bool {
        self.tickets.issue(hash, account, seconds()).is_ok()
    }

    /// Puts a new login gate in force: tickets of accounts that may not act go, the relay closes
    /// every connection the gate refuses, and `done` says it is in force.
    pub(super) fn set_gate(
        &mut self,
        gate: Gate,
        quotas: BTreeMap<Owner, Bytes>,
        done: oneshot::Sender<()>,
    ) -> Result<(), HubError> {
        self.tickets
            .retain(|account| gate.enabled.contains(&owner_of(*account)));
        self.relay.set_owner_quotas(quotas);
        let out = self.relay.set_gate(gate, clock::millis());
        self.carry_out(out)?;
        let _ = done.send(());
        Ok(())
    }

    /// The rooms and bytes of `account`, and its group room.
    pub(super) fn account_usage(&self, account: AccountId) -> AccountUsage {
        let owner = owner_of(account);
        let rooms = self.relay.owner_rooms(owner);
        let bytes = rooms
            .iter()
            .filter_map(|room| self.relay.room(room))
            .map(|log| log.stored_bytes().0)
            .sum();
        let linked_group = self
            .relay
            .links()
            .iter()
            .find(|(_, link)| link.owner == owner && link.group)
            .map(|(room, _)| *room);
        AccountUsage {
            rooms: rooms.len() as u64,
            bytes,
            linked_group,
        }
    }

    /// How many rooms there are and how many have no account.
    pub(super) fn room_counts(&self) -> RoomCounts {
        let links = self.relay.links();
        let mut counts = RoomCounts {
            total: 0,
            unlinked: 0,
            unlinked_bytes: 0,
        };
        for room in self.relay.room_ids() {
            counts.total += 1;
            if !links.contains_key(&room) {
                counts.unlinked += 1;
                counts.unlinked_bytes += self.relay.room(&room).map_or(0, |l| l.stored_bytes().0);
            }
        }
        counts
    }

    /// The ids of the rooms linked to `account`, ascending: what its deletion deletes.
    pub(super) fn owner_room_ids(&self, account: AccountId) -> Vec<RoomId> {
        self.relay.owner_rooms(owner_of(account))
    }

    /// What every account's linked rooms add up to: (rooms, bytes) by account.
    pub(super) fn account_totals(&self) -> BTreeMap<AccountId, (u64, u64)> {
        let mut totals: BTreeMap<AccountId, (u64, u64)> = BTreeMap::new();
        for (room, link) in self.relay.links() {
            let bytes = self.relay.room(room).map_or(0, |log| log.stored_bytes().0);
            let entry = totals.entry(account_of(link.owner)).or_default();
            entry.0 += 1;
            entry.1 += bytes;
        }
        totals
    }

    /// The rooms linked to `account`, biggest first, for the disable warning.
    pub(super) fn account_rooms(&self, account: AccountId) -> Vec<RoomView> {
        let owner = owner_of(account);
        let in_a_group: Vec<_> = self
            .relay
            .links()
            .iter()
            .filter(|(_, link)| link.group)
            .filter_map(|(group, _)| self.relay.room(group))
            .flat_map(|g| g.keyring().participants().into_iter().map(|p| p.identity))
            .collect();
        let mut views: Vec<RoomView> = self
            .relay
            .owner_rooms(owner)
            .into_iter()
            .filter_map(|room| {
                let log = self.relay.room(&room)?;
                let members: Vec<_> = log
                    .keyring()
                    .participants()
                    .into_iter()
                    .map(|p| p.identity)
                    .collect();
                let sharing: BTreeSet<Owner> = self
                    .relay
                    .links()
                    .iter()
                    .filter(|(_, link)| link.group && link.owner != owner)
                    .filter(|(group, _)| {
                        self.relay.room(group).is_some_and(|g| {
                            g.keyring()
                                .participants()
                                .iter()
                                .any(|p| members.contains(&p.identity))
                        })
                    })
                    .map(|(_, link)| link.owner)
                    .collect();
                Some(RoomView {
                    room,
                    bytes: log.stored_bytes().0,
                    last_write: self.store.last_activity(room).unwrap_or(0),
                    members: members.len() as u64,
                    online: log.online().len() as u64,
                    sharing: sharing.into_iter().map(account_of).collect(),
                    without_account: members
                        .iter()
                        .filter(|member| !in_a_group.contains(member))
                        .count() as u64,
                })
            })
            .collect();
        views.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.room.cmp(&b.room)));
        views
    }

    /// Writes `accounts/links.json` for the relay's link table: the audit line of each new link
    /// first, then the file (synced before it returns). `written_links` is what the file holds.
    pub(super) fn write_links(&mut self) -> Result<(), StoreError> {
        let current = self.relay.links().clone();
        let data = self.store.root().to_owned();
        for (room, link) in &current {
            if self.written_links.get(room) != Some(link) {
                audit_link(&data, *room, *link)?;
            }
        }
        links_store::save_links(&data, &records(&current))?;
        self.written_links = current;
        Ok(())
    }
}

/// The links as the file lists them.
pub(crate) fn records(links: &BTreeMap<RoomId, RoomLink>) -> Vec<Link> {
    links
        .iter()
        .map(|(room, link)| Link {
            room: RoomRef(room.0),
            account: account_of(link.owner),
            kind: kind_of(*link),
        })
        .collect()
}

/// What a link makes of its room.
fn kind_of(link: RoomLink) -> LinkKind {
    if link.group {
        LinkKind::Group
    } else {
        LinkKind::Room
    }
}

/// Appends the `room-linked` line of one link.
fn audit_link(data: &Path, room: RoomId, link: RoomLink) -> Result<(), StoreError> {
    let event = Event::RoomLinked {
        account: account_of(link.owner),
        room: RoomRef(room.0),
        kind: kind_of(link),
    };
    accounts_store::append_audit(data, &audit::line(clock::now(), &event))
}

/// The hub's clock in whole seconds, for ticket expiry.
pub(super) fn seconds() -> UnixTime {
    let Millis(ms) = clock::millis();
    UnixTime(ms / 1_000)
}
