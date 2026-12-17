//! The relay's backup records, a passkey's or a recovery code's (ADR 0040 decision 13, ADR zway
//! decision 4): sealed records under opaque ids, read by id, written only with the write key the
//! first put pinned, each write signed over a fresh challenge so a captured write cannot be replayed.
//!
//! A backup connection sends one request and is closed after the answer. The relay never opens a
//! record: it holds the id, the write key, the bytes and their size.
//!
//! A `BackupLink` (ADR zway decision 5) ties a record to the account of the ticket the connection
//! presented first: the pinned write key signs the account, the id and this connection's nonce.
//! The link is plain data (an id and an owner), never touches the record's bytes, is not charged
//! to a quota, is kept by a later put and dropped by a delete. Reading needs no login (the app
//! sends no ticket on a read) and an id that is not stored and one that is not linked to anyone
//! are answered alike.
//!
//! A link may belong to the account's old cloud space (criterion 32d): it stays listed under the
//! account until that space is deleted, and a `BackupLink` of the same account leaves it old.

use std::collections::{BTreeMap, BTreeSet};

use curvyo_crypto_core::{BackupId, BackupOp, MemberId, verify_backup_link, verify_backup_write};

use super::gate::Owner;
use super::{RelayOutput, StoreOp};
use crate::frame::{ClientFrame, ConnectionId, FrameError, RefusalReason, RelayFrame};

/// The largest backup record the relay keeps: 4 KiB, far above backup record v1 (Proposal).
pub const BACKUP_RECORD_MAX: usize = 4096;

/// The most records one account links (Proposal, ADR zway note 2026-12-15): 64 times the record
/// cap is far below any quota, so linked records are not charged to one.
pub const BACKUPS_PER_ACCOUNT_MAX: usize = 64;

/// One stored backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBackup {
    /// The opaque id.
    pub id: BackupId,
    /// The write key the first put pinned.
    pub write_key: MemberId,
    /// The sealed record.
    pub record: Vec<u8>,
}

/// Every backup of one relay and the writes waiting for their signed frame.
#[derive(Debug, Default)]
pub struct Backups {
    stored: BTreeMap<BackupId, StoredBackup>,
    /// The account each linked record is listed under.
    links: BTreeMap<BackupId, Owner>,
    /// The linked records of an old cloud space (always linked).
    old: BTreeSet<BackupId>,
    /// A write's id and the challenge nonce it must sign, by connection.
    writes: BTreeMap<ConnectionId, (BackupId, [u8; 32])>,
}

impl Backups {
    /// The relay's backups as the store read them at start.
    #[must_use]
    pub fn restore(stored: Vec<StoredBackup>) -> Self {
        Self {
            stored: stored.into_iter().map(|b| (b.id, b)).collect(),
            links: BTreeMap::new(),
            old: BTreeSet::new(),
            writes: BTreeMap::new(),
        }
    }

    /// The same backups with the links the server stored; a link of a record that is not stored
    /// is dropped, and so is the old mark of a record no longer linked.
    #[must_use]
    pub fn with_links(mut self, links: impl IntoIterator<Item = (BackupId, Owner)>) -> Self {
        self.links = links
            .into_iter()
            .filter(|(id, _)| self.stored.contains_key(id))
            .collect();
        self.old.retain(|id| self.links.contains_key(id));
        self
    }

    /// The same backups with these linked records marked old (the server's file); an id that is
    /// not linked is ignored.
    #[must_use]
    pub fn with_old(mut self, old: impl IntoIterator<Item = BackupId>) -> Self {
        self.old = old
            .into_iter()
            .filter(|id| self.links.contains_key(id))
            .collect();
        self
    }

    /// Every link, by record id: what the server writes to `accounts/links.json`.
    #[must_use]
    pub fn links(&self) -> &BTreeMap<BackupId, Owner> {
        &self.links
    }

    /// The linked records that belong to an old cloud space.
    #[must_use]
    pub fn old(&self) -> &BTreeSet<BackupId> {
        &self.old
    }

    /// Every record linked to `owner`, old ones included, with their sizes in bytes, ascending by
    /// id: what the account's deletion deletes.
    #[must_use]
    pub fn listed(&self, owner: Owner) -> Vec<(BackupId, u64)> {
        self.listed_where(owner, |_| true)
    }

    /// The records linked to `owner` that are not old, with their sizes, ascending by id.
    #[must_use]
    pub fn current_listed(&self, owner: Owner) -> Vec<(BackupId, u64)> {
        self.listed_where(owner, |id| !self.old.contains(id))
    }

    /// The records linked to `owner` for which `keep` holds, with their sizes.
    fn listed_where(&self, owner: Owner, keep: impl Fn(&BackupId) -> bool) -> Vec<(BackupId, u64)> {
        self.links
            .iter()
            .filter(|(id, linked)| **linked == owner && keep(id))
            .filter_map(|(id, _)| Some((*id, self.stored.get(id)?.record.len() as u64)))
            .collect()
    }

    /// Drops every record linked to `owner` (its account is deleted); the store ops to carry out
    /// (the record files, then the link table once).
    pub fn drop_owner(&mut self, owner: Owner) -> Vec<StoreOp> {
        let ids: Vec<BackupId> = self
            .links
            .iter()
            .filter(|(_, linked)| **linked == owner)
            .map(|(id, _)| *id)
            .collect();
        let mut ops = Vec::with_capacity(ids.len() + 1);
        for id in ids {
            self.stored.remove(&id);
            self.links.remove(&id);
            self.old.remove(&id);
            ops.push(StoreOp::DropBackup { id });
        }
        if !ops.is_empty() {
            ops.push(StoreOp::BackupLinks);
        }
        ops
    }

    /// The number of stored backups.
    #[must_use]
    pub fn count(&self) -> usize {
        self.stored.len()
    }

    /// Handles one message of a backup connection without an owner; see [`Self::receive_as`].
    pub fn receive(
        &mut self,
        connection: ConnectionId,
        bytes: &[u8],
        entropy: [u8; 32],
    ) -> Vec<RelayOutput> {
        self.receive_as(connection, None, bytes, entropy)
    }

    /// Handles one message of a backup connection whose redeemed ticket stands for `owner`;
    /// `entropy` is the challenge nonce if this message opens a write.
    pub fn receive_as(
        &mut self,
        connection: ConnectionId,
        owner: Option<Owner>,
        bytes: &[u8],
        entropy: [u8; 32],
    ) -> Vec<RelayOutput> {
        let mut out = Vec::new();
        let frame = match ClientFrame::decode(bytes) {
            Ok(frame) => frame,
            Err(FrameError::TooLarge) => return self.refuse(connection, RefusalReason::TooLarge),
            Err(FrameError::Malformed) => return self.refuse(connection, RefusalReason::Protocol),
        };
        let write = self.writes.remove(&connection);
        let verdict = match (write, frame) {
            (None, ClientFrame::BackupGet { id }) => match self.stored.get(&id) {
                Some(found) => {
                    let record = found.record.clone();
                    finish(connection, RelayFrame::BackupRecord { record }, &mut out);
                    Ok(())
                }
                None => Err(RefusalReason::Unknown),
            },
            (None, ClientFrame::BackupBegin { id }) => {
                self.writes.insert(connection, (id, entropy));
                out.push(RelayOutput::Send {
                    connection,
                    frame: RelayFrame::Challenge { nonce: entropy },
                });
                Ok(())
            }
            (
                Some((id, nonce)),
                ClientFrame::BackupPut {
                    write_key,
                    signature,
                    record,
                },
            ) => self
                .put(id, &nonce, write_key, &signature, record)
                .map(|op| {
                    out.push(RelayOutput::Store(op));
                    finish(connection, RelayFrame::BackupDone, &mut out);
                }),
            (Some((id, nonce)), ClientFrame::BackupDelete { signature }) => {
                self.delete(id, &nonce, &signature).map(|ops| {
                    out.extend(ops.into_iter().map(RelayOutput::Store));
                    finish(connection, RelayFrame::BackupDone, &mut out);
                })
            }
            (Some((id, nonce)), ClientFrame::BackupLink { signature }) => {
                self.link(owner, id, &nonce, &signature).map(|changed| {
                    if changed {
                        out.push(RelayOutput::Store(StoreOp::BackupLinks));
                    }
                    finish(connection, RelayFrame::BackupDone, &mut out);
                })
            }
            _ => Err(RefusalReason::Protocol),
        };
        match verdict {
            Ok(()) => out,
            Err(reason) => self.refuse(connection, reason),
        }
    }

    /// Forgets a closed connection's pending write.
    pub fn disconnect(&mut self, connection: ConnectionId) {
        self.writes.remove(&connection);
    }

    /// Checks and keeps a put; the store op to carry out.
    fn put(
        &mut self,
        id: BackupId,
        nonce: &[u8; 32],
        write_key: MemberId,
        signature: &[u8; 64],
        record: Vec<u8>,
    ) -> Result<StoreOp, RefusalReason> {
        if record.len() > BACKUP_RECORD_MAX {
            return Err(RefusalReason::TooLarge);
        }
        if self
            .stored
            .get(&id)
            .is_some_and(|b| b.write_key != write_key)
        {
            return Err(RefusalReason::Forbidden);
        }
        verify_backup_write(&write_key, BackupOp::Put, id, nonce, &record, signature)
            .map_err(|_| RefusalReason::Forbidden)?;
        let stored = StoredBackup {
            id,
            write_key,
            record,
        };
        self.stored.insert(id, stored.clone());
        Ok(StoreOp::Backup(stored))
    }

    /// Checks and carries out a link; whether the link table changed. No owner is
    /// `login-required` (before the id is looked at, so it tells nothing about it), an id not
    /// stored `unknown`, a signature that is not the pinned key's over this owner, id and
    /// connection `forbidden`; a link of another account moves the record to the new owner, as a
    /// current link; a record already linked to this owner (old or not) is left as it is.
    fn link(
        &mut self,
        owner: Option<Owner>,
        id: BackupId,
        nonce: &[u8; 32],
        signature: &[u8; 64],
    ) -> Result<bool, RefusalReason> {
        let owner = owner.ok_or(RefusalReason::LoginRequired)?;
        let stored = self.stored.get(&id).ok_or(RefusalReason::Unknown)?;
        verify_backup_link(&stored.write_key, &owner.0, id, nonce, signature)
            .map_err(|_| RefusalReason::Forbidden)?;
        if self.links.get(&id) == Some(&owner) {
            return Ok(false);
        }
        let held = self
            .links
            .values()
            .filter(|linked| **linked == owner)
            .count();
        if held >= BACKUPS_PER_ACCOUNT_MAX {
            return Err(RefusalReason::TooLarge);
        }
        self.links.insert(id, owner);
        self.old.remove(&id);
        Ok(true)
    }

    /// Checks and carries out a delete; the store ops to carry out (the link goes with the
    /// record).
    fn delete(
        &mut self,
        id: BackupId,
        nonce: &[u8; 32],
        signature: &[u8; 64],
    ) -> Result<Vec<StoreOp>, RefusalReason> {
        let stored = self.stored.get(&id).ok_or(RefusalReason::Unknown)?;
        verify_backup_write(
            &stored.write_key,
            BackupOp::Delete,
            id,
            nonce,
            &[],
            signature,
        )
        .map_err(|_| RefusalReason::Forbidden)?;
        self.stored.remove(&id);
        self.old.remove(&id);
        let mut ops = vec![StoreOp::DropBackup { id }];
        if self.links.remove(&id).is_some() {
            ops.push(StoreOp::BackupLinks);
        }
        Ok(ops)
    }

    fn refuse(&mut self, connection: ConnectionId, reason: RefusalReason) -> Vec<RelayOutput> {
        self.writes.remove(&connection);
        vec![
            RelayOutput::Send {
                connection,
                frame: RelayFrame::Refused { reason },
            },
            RelayOutput::Close { connection },
        ]
    }

    /// Marks every current backup link of `owner` old; how many it marked.
    pub fn start_over(&mut self, owner: Owner) -> u64 {
        let current: Vec<BackupId> = self
            .links
            .iter()
            .filter(|(id, linked)| **linked == owner && !self.old.contains(id))
            .map(|(id, _)| *id)
            .collect();
        let marked = current.len() as u64;
        self.old.extend(current);
        marked
    }

    /// The records of `owner`'s old cloud space with their sizes in bytes, ascending by id.
    #[must_use]
    pub fn old_listed(&self, owner: Owner) -> Vec<(BackupId, u64)> {
        self.listed_where(owner, |id| self.old.contains(id))
    }

    /// Drops every record of `owner`'s old cloud space; the store ops to carry out (the record
    /// files, then the link table once).
    pub fn drop_old(&mut self, owner: Owner) -> Vec<StoreOp> {
        let ids: Vec<BackupId> = self
            .old_listed(owner)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        let mut ops = Vec::with_capacity(ids.len() + 1);
        for id in ids {
            self.stored.remove(&id);
            self.links.remove(&id);
            self.old.remove(&id);
            ops.push(StoreOp::DropBackup { id });
        }
        if !ops.is_empty() {
            ops.push(StoreOp::BackupLinks);
        }
        ops
    }
}

/// The answer to a backup request, then the close.
fn finish(connection: ConnectionId, frame: RelayFrame, out: &mut Vec<RelayOutput>) {
    out.push(RelayOutput::Send { connection, frame });
    out.push(RelayOutput::Close { connection });
}
