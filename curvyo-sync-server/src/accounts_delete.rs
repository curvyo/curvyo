//! Deleting an account (ADR k68q note 2026-12-14 (b2) decision 5, ADR zway note 2026-12-14),
//! for the admin in the browser, the operator at the socket and the person themself.
//!
//! The order, which a crash can interrupt after any step:
//!
//! 1. the audit line `account-deleted` (a crash here changed nothing: deleting again writes a
//!    second line);
//! 2. `accounts.json` with the status `deleting`, then `sessions.json` without the account's
//!    sessions;
//! 3. the gate without the account: the hub closes its ticketed connections, those of its rooms
//!    and those of the device group it links, and drops its tickets;
//! 4. each linked room is deleted by the hub (the tombstone is that room's commit point; its link
//!    goes with it), then every backup record linked to the account (its file; the links file
//!    once, after the last file);
//! 5. with nothing failed, `accounts.json` without the account.
//!
//! A start finds every `deleting` account and does steps 3 to 5 again once the hub runs
//! (`account <id>: deletion finished`); a room that could not be deleted leaves the account
//! `deleting` and listed, and Delete tries again.

use std::net::IpAddr;

use curvyo_account_core::audit::{Actor, DeleteRefusal, Event};
use curvyo_account_core::links_file::BackupRef;
use curvyo_account_core::{
    AccountId, AccountStatus, AccountsFile, ProviderId, SessionKind, SessionToken,
};
use curvyo_sync_core::RoomId;
use tokio::sync::oneshot::{self, Sender};

use crate::accounts_store;
use crate::accounts_task::AccountsTask;
use crate::admin_wire::{ErrorWord, LinkedBackup, Reply, Request};
use crate::hub::ToHub;

/// What a deletion did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Deleted {
    /// The rooms deleted.
    pub(crate) rooms: u64,
    /// The bytes they stored.
    pub(crate) bytes: u64,
    /// The linked backup records deleted.
    pub(crate) backups: u64,
    /// The rooms (or the backups, as one) that could not be deleted; the account stays while there are any.
    pub(crate) failed: u64,
    /// Whether the account's record is gone.
    pub(crate) removed: bool,
}

impl Deleted {
    /// Nothing is left of the account.
    pub(crate) fn complete(self) -> bool {
        self.removed && self.failed == 0
    }

    /// What is left undone: the rooms that failed, or one when only the record stayed.
    pub(crate) fn unfinished(self) -> u64 {
        self.failed.max(u64::from(!self.removed))
    }
}

/// What the start of a person's deletion finds.
pub(crate) enum DeleteStart {
    /// No live session of an enabled account.
    SignedOut,
    /// The typed name is not the display name.
    Name,
    /// Send the person to the provider for a fresh sign-in.
    Go {
        account: AccountId,
        provider: ProviderId,
    },
}

/// How a person's deletion ended after the fresh sign-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeleteAnswer {
    Deleted,
    OtherAccount,
    NotFresh,
    /// Something could not be stored or deleted; the account may remain `deleting`.
    Failed,
}

/// What a fresh sign-in says about an act on an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fresh {
    /// The account is not enabled: nothing is done.
    Disabled,
    /// A fresh sign-in of the account's own identity: the act goes ahead.
    Confirmed,
    /// Refused: `auth_time` not fresh, or another identity than the account's.
    Refused(DeleteRefusal),
}

/// The fresh sign-in's identity: (issuer, subject); `None` when `auth_time` was not fresh.
pub(crate) type Who = Option<(String, String)>;

/// A person's request to delete their own account, to be answered on `reply`.
pub(crate) struct Confirm {
    pub(crate) account: AccountId,
    pub(crate) provider: ProviderId,
    pub(crate) source: IpAddr,
    pub(crate) who: Who,
    pub(crate) reply: Sender<DeleteAnswer>,
}

impl AccountsTask {
    /// Steps 1 to 5 for `id`, which exists. `Err` when step 1 or 2 could not be written: nothing
    /// was deleted.
    pub(crate) fn delete_account(
        &mut self,
        id: AccountId,
        by: Actor,
    ) -> Result<Deleted, ErrorWord> {
        if !self.audit(&Event::AccountDeleted { account: id, by }) {
            return Err(ErrorWord::Store);
        }
        self.mark_deleting(id)?;
        self.put_gate();
        Ok(self.finish_deletion(id))
    }

    /// Step 2.
    fn mark_deleting(&mut self, id: AccountId) -> Result<(), ErrorWord> {
        let mut accounts = self.file.accounts.clone();
        match accounts.get_mut(&id) {
            Some(account) => account.status = AccountStatus::Deleting,
            None => return Err(ErrorWord::UnknownAccount),
        }
        let mut sessions = self.sessions.clone();
        sessions.remove_account(&id);
        let file = AccountsFile {
            settings: self.file.settings,
            accounts,
        };
        if let Err(e) = accounts_store::save_file(&self.setup.data, &file) {
            self.log.error(
                "accounts-write-failed",
                &format!("an account could not be marked as deleting: {e}"),
            );
            return Err(ErrorWord::Store);
        }
        self.file = file;
        // The status is on disk: the account is on its way out, whatever follows. A session of a
        // `deleting` account never signs anybody in (`me` wants an enabled account), so a sessions
        // file that cannot be written now leaves inert records, which the next start drops.
        self.sessions = sessions;
        if let Err(e) = accounts_store::save_sessions(&self.setup.data, &self.sessions) {
            self.log.warn(
                "sessions-write-failed",
                &format!(
                    "the sessions file could not be written; the deleted account's sessions stay \
                 inert until the next start: {e}"
                ),
            );
        }
        Ok(())
    }

    /// Steps 4 and 5; also what a start does for an account found `deleting`.
    pub(crate) fn finish_deletion(&mut self, id: AccountId) -> Deleted {
        let mut done = Deleted {
            rooms: 0,
            bytes: 0,
            backups: 0,
            failed: 0,
            removed: false,
        };
        let Some(rooms) = self.owner_rooms(id) else {
            // The hub is gone: nothing can be said to be deleted.
            done.failed = 1;
            return done;
        };
        for room in rooms {
            match self.delete_room(room) {
                Some(Reply::Deleted { bytes }) => {
                    done.rooms += 1;
                    done.bytes += bytes;
                }
                // Gone already: an earlier, interrupted deletion got to it.
                Some(Reply::Error(ErrorWord::UnknownRoom)) => {}
                _ => done.failed += 1,
            }
        }
        match self.delete_backups(id) {
            Some(count) => done.backups = count,
            None => done.failed += 1,
        }
        if done.failed == 0 {
            done.removed = self.remove_account(id);
        }
        done
    }

    /// Step 5: the account's record goes; `false` when the file could not be written.
    fn remove_account(&mut self, id: AccountId) -> bool {
        let mut accounts = self.file.accounts.clone();
        accounts.remove(&id);
        let file = AccountsFile {
            settings: self.file.settings,
            accounts,
        };
        if let Err(e) = accounts_store::save_file(&self.setup.data, &file) {
            self.log.error(
                "accounts-write-failed",
                &format!("an account could not be removed: {e}"),
            );
            return false;
        }
        self.file = file;
        true
    }

    fn owner_rooms(&self, account: AccountId) -> Option<Vec<RoomId>> {
        let (reply, answer) = oneshot::channel();
        self.hub.send(ToHub::OwnerRooms { account, reply }).ok()?;
        answer.blocking_recv().ok()
    }

    /// Step 4's backups: the hub deletes the records linked to `account` and writes the links.
    fn delete_backups(&self, account: AccountId) -> Option<u64> {
        let (reply, answer) = oneshot::channel();
        self.hub
            .send(ToHub::DeleteBackups { account, reply })
            .ok()?;
        answer.blocking_recv().ok()?
    }

    /// The backup records linked to `account` as the operator's view lists them.
    pub(crate) fn account_backups(&self, account: AccountId) -> Vec<LinkedBackup> {
        let (reply, answer) = oneshot::channel();
        if self
            .hub
            .send(ToHub::AccountBackups { account, reply })
            .is_err()
        {
            return Vec::new();
        }
        answer
            .blocking_recv()
            .unwrap_or_default()
            .into_iter()
            .map(|(id, bytes)| LinkedBackup {
                id: BackupRef(id.0).to_string(),
                bytes,
            })
            .collect()
    }

    /// The hub deletes `room` as the operator's `delete-room` does: its tombstone is the commit
    /// point, its link goes with it.
    pub(crate) fn delete_room(&self, room: RoomId) -> Option<Reply> {
        let (reply, answer) = oneshot::channel();
        self.hub
            .send(ToHub::Admin {
                request: Request::DeleteRoom(room),
                reply,
            })
            .ok()?;
        answer.blocking_recv().ok()
    }

    /// At start, once the hub runs: every account found `deleting` is finished.
    pub(crate) fn resume_deletions(&mut self) {
        let pending: Vec<AccountId> = self
            .file
            .accounts
            .iter()
            .filter(|a| a.status == AccountStatus::Deleting)
            .map(|a| a.id)
            .collect();
        if pending.is_empty() {
            return;
        }
        self.put_gate();
        for id in pending {
            let done = self.finish_deletion(id);
            if done.complete() {
                self.log.info(
                    "account-deleted",
                    &format!("account {id}: deletion finished"),
                );
            } else {
                self.log.warn(
                    "account-deletion-unfinished",
                    &format!(
                        "account {id}: deletion not finished, {} left undone; delete the account \
                     again",
                        done.unfinished()
                    ),
                );
            }
        }
    }

    /// The operator's `admin delete-account`: the account must exist.
    pub(crate) fn operator_delete(&mut self, id: AccountId) -> Reply {
        let Some(name) = self.file.accounts.get(&id).map(|a| a.display_name.clone()) else {
            return Reply::Error(ErrorWord::UnknownAccount);
        };
        match self.delete_account(id, Actor::Operator) {
            Ok(done) => Reply::AccountDeleted {
                account: id.to_string(),
                name,
                rooms: done.rooms,
                bytes: done.bytes,
                backups: done.backups,
                failed: done.unfinished(),
            },
            Err(word) => Reply::Error(word),
        }
    }

    /// The operator's dry run: the rooms the deletion would delete.
    pub(crate) fn operator_rooms(&self, id: AccountId) -> Reply {
        match self.file.accounts.get(&id) {
            Some(a) => Reply::AccountRooms {
                account: id.to_string(),
                name: a.display_name.clone(),
                rooms: self.account_rooms(id),
                backups: self.account_backups(id),
            },
            None => Reply::Error(ErrorWord::UnknownAccount),
        }
    }

    /// The start of a person's own deletion: a live session of an enabled account and the typed
    /// display name.
    pub(crate) fn delete_start(&mut self, token: &SessionToken, typed: &str) -> DeleteStart {
        let Some((info, account)) = self.me(token, SessionKind::Browser) else {
            return DeleteStart::SignedOut;
        };
        if typed != info.display_name {
            return DeleteStart::Name;
        }
        DeleteStart::Go {
            account,
            provider: info.provider,
        }
    }

    /// The fresh sign-in came back: delete only when it is fresh and the account's own identity.
    pub(crate) fn delete_confirmed(&mut self, confirm: Confirm) {
        let Confirm {
            account,
            provider,
            source,
            who,
            reply,
        } = confirm;
        let _ = reply.send(self.confirmed(account, provider, source, who));
    }

    fn confirmed(
        &mut self,
        id: AccountId,
        provider: ProviderId,
        source: IpAddr,
        who: Who,
    ) -> DeleteAnswer {
        let reason = match self.fresh_refusal(id, who) {
            Fresh::Disabled => return DeleteAnswer::Failed,
            Fresh::Confirmed => None,
            Fresh::Refused(reason) => Some(reason),
        };
        if let Some(reason) = reason {
            self.audit(&Event::AccountDeleteRefused {
                account: id,
                provider,
                source,
                reason,
            });
            return match reason {
                DeleteRefusal::NotFresh => DeleteAnswer::NotFresh,
                DeleteRefusal::OtherAccount => DeleteAnswer::OtherAccount,
            };
        }
        match self.delete_account(id, Actor::Account(id)) {
            Ok(done) if done.complete() => DeleteAnswer::Deleted,
            _ => DeleteAnswer::Failed,
        }
    }

    /// Whether a fresh sign-in of `who` confirms an act on `id`.
    pub(crate) fn fresh_refusal(&self, id: AccountId, who: Who) -> Fresh {
        let Some(account) = self.file.accounts.get(&id).filter(|a| a.enabled()) else {
            return Fresh::Disabled;
        };
        match who {
            None => Fresh::Refused(DeleteRefusal::NotFresh),
            Some((issuer, subject)) if account.issuer != issuer || account.subject != subject => {
                Fresh::Refused(DeleteRefusal::OtherAccount)
            }
            Some(_) => Fresh::Confirmed,
        }
    }
}
