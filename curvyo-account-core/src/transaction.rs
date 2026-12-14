//! The sign-in transactions in memory: single use, short lived, at most 10,000 at once.

use std::collections::BTreeMap;

use crate::ids::{ProviderId, Secret, TokenHash, TransactionId};
use crate::time::{Seconds, UnixTime};

/// A transaction lives 10 minutes (ADR k68q decision 8 item 2).
pub const TRANSACTION_LIFETIME: Seconds = Seconds(600);
/// The most transactions at once.
pub const TRANSACTIONS_MAX: usize = 10_000;

/// What the callback needs of the sign-in that was started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    /// The provider the person was sent to.
    pub provider: ProviderId,
    /// The `state` sent to it.
    pub state: Secret,
    /// The nonce sent to it.
    pub nonce: Secret,
    /// The PKCE verifier whose S256 challenge was sent.
    pub verifier: Secret,
    /// When it was started.
    pub created: UnixTime,
    /// The session the browser held when it started the sign-in; it ends when the new one is stored.
    pub replaces: Option<TokenHash>,
}

/// The cloud already holds [`TRANSACTIONS_MAX`] live transactions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("too many sign-ins are under way")]
pub struct TooMany;

/// The transactions, named by the digest of the id in the cookie.
#[derive(Debug, Default)]
pub struct Transactions {
    by_id: BTreeMap<TokenHash, Transaction>,
}

impl Transactions {
    /// Starts `transaction` under `id`, after dropping the expired ones.
    ///
    /// # Errors
    /// [`TooMany`] at [`TRANSACTIONS_MAX`].
    pub fn insert(
        &mut self,
        id: &TransactionId,
        transaction: Transaction,
        now: UnixTime,
    ) -> Result<(), TooMany> {
        self.by_id
            .retain(|_, t| now.since(t.created) < TRANSACTION_LIFETIME);
        if self.by_id.len() >= TRANSACTIONS_MAX {
            return Err(TooMany);
        }
        self.by_id.insert(id.hash(), transaction);
        Ok(())
    }

    /// Takes the transaction of `id`: it is removed whatever follows (single use). `None` when it
    /// is missing, used or expired.
    pub fn take(&mut self, id: &TransactionId, now: UnixTime) -> Option<Transaction> {
        let found = self.by_id.remove(&id.hash())?;
        (now.since(found.created) < TRANSACTION_LIFETIME).then_some(found)
    }

    /// How many are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Whether none is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }
}
