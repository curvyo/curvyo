//! The hub's side of an account's old cloud space (criterion 32d, architect b4b pass 3.2, 3.3).
//!
//! It marks the links, lists the old rooms, deletes the old backup records.
//!
//! Start over appends `start-over account=<id> rooms=<n> backups=<n>` first, then marks every
//! current link of the account old and writes `accounts/links.json` once; a failed write puts back
//! what the file holds, so nothing changed. The old rooms themselves are deleted one by one by
//! the accounts task through `Request::DeleteRoom`, as an account deletion does.

use curvyo_account_core::AccountId;
use curvyo_account_core::audit::{self, Event};
use curvyo_sync_core::RoomId;
use tokio::sync::oneshot;

use super::Hub;
use crate::accounts_store;
use crate::clock;
use crate::login_gate::owner_of;

/// What the accounts task asks of the hub about an account's old cloud space.
pub(crate) enum OldSpaceAsk {
    /// Start over: answers the room and backup links marked old, `None` when the audit line or
    /// the links file could not be written (nothing changed).
    StartOver {
        /// The account.
        account: AccountId,
        /// The answer.
        reply: oneshot::Sender<Option<(u64, u64)>>,
    },
    /// The old space's rooms and how many backup records it holds.
    Rooms {
        /// The account.
        account: AccountId,
        /// The answer.
        reply: oneshot::Sender<OldSpaceRooms>,
    },
    /// Deletes the old space's backup records (each file, then the links once); how many,
    /// `None` when a write failed.
    DeleteBackups {
        /// The account.
        account: AccountId,
        /// The answer.
        reply: oneshot::Sender<Option<u64>>,
    },
}

/// The rooms of an account's old cloud space and the number of its backup records.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct OldSpaceRooms {
    /// The old rooms, device groups first, then ascending.
    pub(crate) rooms: Vec<RoomId>,
    /// The old backup records.
    pub(crate) backups: u64,
}

impl Hub {
    /// Answers one question about an account's old cloud space.
    pub(super) fn old_space(&mut self, ask: OldSpaceAsk) {
        // A closed reply channel is a request that gave up; what was done stands.
        match ask {
            OldSpaceAsk::StartOver { account, reply } => {
                let _ = reply.send(self.start_over(account));
            }
            OldSpaceAsk::Rooms { account, reply } => {
                let owner = owner_of(account);
                let _ = reply.send(OldSpaceRooms {
                    rooms: self.relay.old_rooms_groups_first(owner),
                    backups: self.backups.old_listed(owner).len() as u64,
                });
            }
            OldSpaceAsk::DeleteBackups { account, reply } => {
                let ops = self.backups.drop_old(owner_of(account));
                let _ = reply.send(self.drop_backups(&ops));
            }
        }
    }

    /// Steps 2 and 3 of Start over: the line, the marks, the file. With nothing current to mark
    /// nothing is written and the answer is `(0, 0)`.
    fn start_over(&mut self, account: AccountId) -> Option<(u64, u64)> {
        let owner = owner_of(account);
        let rooms = self
            .relay
            .links()
            .values()
            .filter(|link| link.owner == owner && !link.old)
            .count() as u64;
        let backups = self.backups.current_listed(owner).len() as u64;
        if rooms == 0 && backups == 0 {
            return Some((0, 0));
        }
        let event = Event::StartedOver {
            account,
            rooms,
            backups,
        };
        let line = audit::line(clock::now(), &event);
        if let Err(error) = accounts_store::append_audit(self.store.root(), &line) {
            self.log.error(
                "audit-write-failed",
                &format!("the audit log could not be written: {error}"),
            );
            return None;
        }
        self.relay.start_over(owner);
        self.backups.start_over(owner);
        if let Err(error) = self.write_links() {
            self.log.error(
                "start-over-write-failed",
                &format!("a start over could not be written, nothing changed: {error}"),
            );
            self.relay.replace_links(self.written_links.clone());
            self.backups = std::mem::take(&mut self.backups)
                .with_links(self.written_backup_links.clone())
                .with_old(self.written_backup_old.clone());
            return None;
        }
        Some((rooms, backups))
    }
}
