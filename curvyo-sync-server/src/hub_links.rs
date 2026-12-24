//! The hub's side of accounts (ADR zway and k68q notes 2026-12-14): the tickets it holds, the
//! relay's login gate, the links file it owns, and the numbers it gives the accounts task.
//!
//! The rule of this module: **the hub never waits on the accounts task.** The accounts task asks
//! the hub (a gate to put in force, a count, a room list) and the hub answers from what it holds;
//! it learns of a ticket's account from the HTTP handler, which asked the accounts task first.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use curvyo_account_core::audit::{self, Event};
use curvyo_account_core::links_file::{BackupLink, BackupRef, Link, LinkKind, LinksFile, RoomRef};
use curvyo_account_core::{AccountId, TokenHash, UnixTime};
use curvyo_crypto_core::BackupId;
use curvyo_sync_core::{Backups, Bytes, Gate, Millis, Owner, Relay, RoomId, RoomLink, StoreOp};
use tokio::sync::oneshot;

use super::{Hub, HubError};
use crate::accounts_store;
use crate::admin_wire_accounts::RoomCounts;
use crate::clock;
use crate::links_store;
use crate::login_gate::{account_of, owner_of};
use crate::store::StoreError;

/// What an account's linked rooms add up to, for `/api/account`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AccountUsage {
    /// The linked rooms, old ones included.
    pub(crate) rooms: u64,
    /// The bytes they store (the account's storage, old rooms included).
    pub(crate) bytes: u64,
    /// The account's current device group room.
    pub(crate) linked_group: Option<RoomId>,
    /// The current backup records listed under the account: id and size, ascending by id. They
    /// are not charged to the quota.
    pub(crate) backups: Vec<(BackupId, u64)>,
    /// The account's old cloud space; `None` when it has no old link.
    pub(crate) old: Option<OldUsage>,
}

/// What an account's old cloud space adds up to (criterion 32d point 3): numbers, no names, no
/// room ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OldUsage {
    /// The old rooms.
    pub(crate) rooms: u64,
    /// The bytes they store.
    pub(crate) bytes: u64,
    /// The newest modification time over the old rooms' files, Unix seconds; 0 when unknown.
    pub(crate) last_write: u64,
    /// The old backup records.
    pub(crate) backups: u64,
    /// The old device groups' rooms: a browser in one of them is still the account's (UX review
    /// b4b M1). The account's own ids, shown to the account only.
    pub(crate) groups: Vec<RoomId>,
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
    /// A connector's room: online since when, or offline; none for any other room.
    pub(crate) connector: Option<crate::admin_wire::ConnectorSeen>,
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

    /// The rooms and bytes of `account`, its current group room, its current backups and its
    /// old cloud space.
    pub(super) fn account_usage(&self, account: AccountId) -> AccountUsage {
        let owner = owner_of(account);
        let rooms = self.relay.owner_rooms(owner);
        let linked_group = self
            .relay
            .links()
            .iter()
            .find(|(_, link)| link.owner == owner && link.group && !link.old)
            .map(|(room, _)| *room);
        AccountUsage {
            rooms: rooms.len() as u64,
            bytes: self.bytes_of(&rooms),
            linked_group,
            backups: self.backups.current_listed(owner),
            old: self.old_usage(owner),
        }
    }

    /// What `rooms` store together.
    pub(super) fn bytes_of(&self, rooms: &[RoomId]) -> u64 {
        rooms
            .iter()
            .filter_map(|room| self.relay.room(room))
            .map(|log| log.stored_bytes().0)
            .sum()
    }

    /// The numbers of `owner`'s old cloud space; `None` when it has no old link.
    fn old_usage(&self, owner: Owner) -> Option<OldUsage> {
        let rooms = self.relay.old_rooms(owner);
        let backups = self.backups.old_listed(owner).len() as u64;
        if rooms.is_empty() && backups == 0 {
            return None;
        }
        Some(OldUsage {
            rooms: rooms.len() as u64,
            bytes: self.bytes_of(&rooms),
            last_write: rooms
                .iter()
                .filter_map(|room| self.store.last_activity(*room))
                .max()
                .unwrap_or(0),
            backups,
            groups: self.relay.old_group_rooms(owner),
        })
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
                    connector: crate::admin_wire::ConnectorSeen::of(
                        self.relay.connector_presence(&room),
                    ),
                })
            })
            .collect();
        views.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.room.cmp(&b.room)));
        views
    }

    /// Writes `accounts/links.json` for the relay's link table: the audit line of each new link
    /// first, then the file (synced before it returns). `written_links` is what the file holds.
    /// A link whose `old` mark alone changed gets no line (Start over writes its own).
    pub(super) fn write_links(&mut self) -> Result<(), StoreError> {
        let current = self.relay.links().clone();
        let current_backups = self.backups.links().clone();
        let data = self.store.root().to_owned();
        let same = |a: &RoomLink, b: &RoomLink| {
            a.owner == b.owner && a.group == b.group && a.machine == b.machine
        };
        for (room, link) in &current {
            if !self.written_links.get(room).is_some_and(|w| same(w, link)) {
                audit_link(&data, *room, *link)?;
            }
        }
        for (backup, owner) in &current_backups {
            if self.written_backup_links.get(backup) != Some(owner) {
                audit_backup_link(&data, *backup, *owner)?;
            }
        }
        links_store::save_links(&data, &links_file_of(&self.relay, &self.backups))?;
        self.written_links = current;
        self.written_backup_links = current_backups;
        self.written_backup_old = self.backups.old().clone();
        Ok(())
    }

    /// Deletes every backup record linked to `account`, then writes the links once (step 4 of
    /// `accounts_delete.rs`); how many were deleted, `None` when a file or the links could not be
    /// written. A crash between the two leaves links of absent files, which the next start drops;
    /// a crash before leaves the rest linked, and the resumed deletion deletes them.
    pub(super) fn delete_backups(&mut self, account: AccountId) -> Option<u64> {
        let ops = self.backups.drop_owner(owner_of(account));
        self.drop_backups(&ops)
    }

    /// Carries out the drops of backup records (each file, then the links once); how many records
    /// were dropped, `None` when a write failed (the backups are read again from the files).
    pub(super) fn drop_backups(&mut self, ops: &[StoreOp]) -> Option<u64> {
        let count = ops
            .iter()
            .filter(|op| matches!(op, StoreOp::DropBackup { .. }))
            .count() as u64;
        for op in ops {
            if let Err(error) = self.apply_store(op) {
                self.log.error(
                    "backup-remove-failed",
                    &format!("a deleted backup could not be removed: {}", error.cause()),
                );
                self.log.event(
                    crate::log::Level::Debug,
                    "backup-remove-failed",
                    &[("detail", &error.to_string())],
                );
                self.reload_backups();
                return None;
            }
        }
        Some(count)
    }

    /// Reads the backups from their files again with the links the file holds.
    pub(super) fn reload_backups(&mut self) {
        if let Ok(stored) = self.store.backups() {
            self.backups = Backups::restore(stored)
                .with_links(self.written_backup_links.clone())
                .with_old(self.written_backup_old.clone());
        }
    }
}

/// The links as the file lists them.
fn records(links: &BTreeMap<RoomId, RoomLink>) -> Vec<Link> {
    links
        .iter()
        .map(|(room, link)| Link {
            room: RoomRef(room.0),
            account: account_of(link.owner),
            kind: kind_of(*link),
            old: link.old,
        })
        .collect()
}

/// Everything `accounts/links.json` holds for the relay's links and the backups' links.
pub(crate) fn links_file_of(relay: &Relay, backups: &Backups) -> LinksFile {
    LinksFile {
        rooms: records(relay.links()),
        backups: backups
            .links()
            .iter()
            .map(|(id, owner)| BackupLink {
                backup: BackupRef(id.0),
                account: account_of(*owner),
                old: backups.old().contains(id),
            })
            .collect(),
    }
}

/// What a link makes of its room.
fn kind_of(link: RoomLink) -> LinkKind {
    if link.group {
        LinkKind::Group
    } else if link.machine {
        LinkKind::Machine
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

/// Appends the `backup-linked` line of one link: the account and the record's id.
fn audit_backup_link(data: &Path, backup: BackupId, owner: Owner) -> Result<(), StoreError> {
    let event = Event::BackupLinked {
        account: account_of(owner),
        backup: BackupRef(backup.0),
    };
    accounts_store::append_audit(data, &audit::line(clock::now(), &event))
}

/// The hub's clock in whole seconds, for ticket expiry.
pub(super) fn seconds() -> UnixTime {
    let Millis(ms) = clock::millis();
    UnixTime(ms / 1_000)
}
