//! The relay tickets (ADR zway note 2026-12-14, ADR k68q note 2026-12-14 (b2)): 32 random bytes
//! that stand for an account for 60 seconds and one relay connection.
//!
//! Only the SHA-256 of the 32 bytes is kept, in memory; a restart forgets every ticket. The bytes
//! and the time are passed in; a ticket is used up by the first look at it, whatever follows.

use std::collections::{BTreeMap, VecDeque};

use crate::ids::{AccountId, TokenHash};
use crate::time::{Seconds, UnixTime};

/// A ticket is good for this long after it was issued.
pub const TICKET_LIFETIME: Seconds = Seconds(60);
/// The most tickets held at once; one more is refused with [`TicketsFull`].
pub const TICKETS_MAX: usize = 65_536;
/// The most tickets of one account; at the next, its oldest goes.
pub const TICKETS_PER_ACCOUNT_MAX: usize = 64;

/// The table holds [`TICKETS_MAX`] tickets that have not expired.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the cloud holds as many tickets as it may")]
pub struct TicketsFull;

#[derive(Debug, Clone, Copy)]
struct Entry {
    account: AccountId,
    expires: UnixTime,
}

/// The tickets in force.
#[derive(Debug, Default)]
pub struct Tickets {
    by_hash: BTreeMap<TokenHash, Entry>,
    /// Each account's hashes, oldest first.
    by_account: BTreeMap<AccountId, VecDeque<TokenHash>>,
}

impl Tickets {
    /// How many tickets are held, expired ones included until they are looked at or dropped.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_hash.len()
    }

    /// Whether there is none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_hash.is_empty()
    }

    /// Holds the ticket with `hash` for `account` from `now` on. Expired tickets go first; when
    /// the account holds [`TICKETS_PER_ACCOUNT_MAX`] its oldest goes.
    ///
    /// # Errors
    /// [`TicketsFull`] when [`TICKETS_MAX`] tickets are held that have not expired.
    pub fn issue(
        &mut self,
        hash: TokenHash,
        account: AccountId,
        now: UnixTime,
    ) -> Result<(), TicketsFull> {
        if self.by_hash.len() >= TICKETS_MAX {
            self.drop_expired(now);
        }
        if self.by_hash.len() >= TICKETS_MAX {
            return Err(TicketsFull);
        }
        let mine = self.by_account.entry(account).or_default();
        while mine.len() >= TICKETS_PER_ACCOUNT_MAX {
            if let Some(oldest) = mine.pop_front() {
                self.by_hash.remove(&oldest);
            }
        }
        mine.push_back(hash);
        self.by_hash.insert(
            hash,
            Entry {
                account,
                expires: now.plus(TICKET_LIFETIME),
            },
        );
        Ok(())
    }

    /// The account the ticket with `hash` stands for, if it was issued, is unused and has not
    /// expired at `now`. The ticket is used up either way.
    pub fn redeem(&mut self, hash: &TokenHash, now: UnixTime) -> Option<AccountId> {
        let entry = self.by_hash.remove(hash)?;
        if let Some(mine) = self.by_account.get_mut(&entry.account) {
            mine.retain(|h| h != hash);
            if mine.is_empty() {
                self.by_account.remove(&entry.account);
            }
        }
        (now < entry.expires).then_some(entry.account)
    }

    /// Drops the tickets of every account for which `keep` says no (a disabled or deleted one).
    pub fn retain(&mut self, keep: impl Fn(&AccountId) -> bool) {
        self.by_hash.retain(|_, entry| keep(&entry.account));
        self.by_account.retain(|account, _| keep(account));
    }

    /// Drops the tickets that expired by `now`; how many went.
    pub fn drop_expired(&mut self, now: UnixTime) -> usize {
        let before = self.by_hash.len();
        self.by_hash.retain(|_, entry| now < entry.expires);
        let by_hash = &self.by_hash;
        self.by_account.retain(|_, mine| {
            mine.retain(|h| by_hash.contains_key(h));
            !mine.is_empty()
        });
        before - self.by_hash.len()
    }
}
