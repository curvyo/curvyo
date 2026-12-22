//! The sign-in transactions in memory: single use, short lived, at most 10,000 at once.

use std::collections::BTreeMap;

use crate::ids::{AccountId, ProviderId, Secret, TokenHash, TransactionId};
use crate::time::{Seconds, UnixTime};

/// A transaction lives 10 minutes (ADR k68q decision 8 item 2).
pub const TRANSACTION_LIFETIME: Seconds = Seconds(600);
/// The most transactions at once.
pub const TRANSACTIONS_MAX: usize = 10_000;

/// What the person's sign-in is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// An ordinary sign-in.
    SignIn,
    /// The fresh sign-in that confirms the deletion of this account: the authorization request
    /// asks the provider to sign the person in again, and the callback checks `auth_time` and the
    /// identity before anything is deleted.
    Delete(AccountId),
    /// The fresh sign-in that confirms Start over for this account (criterion 32d): checked as
    /// [`Intent::Delete`], then the account's links become its old cloud space.
    StartOver(AccountId),
    /// The fresh sign-in that confirms deleting this account's old cloud space (criterion 32d):
    /// checked as [`Intent::Delete`].
    DeleteOld(AccountId),
    /// The fresh sign-in that confirms Start in this browser for this account (criterion 133b):
    /// checked as [`Intent::Delete`]; the callback changes nothing, the browser then founds.
    Found(AccountId),
    /// The sign-in of a desktop app: the callback sends the browser back to `127.0.0.1:<port>`
    /// with the app's `state` and a one-time code that only the verifier of `challenge` redeems.
    App {
        /// The app's loopback port.
        port: u16,
        /// The app's own `state`, returned to it unchanged.
        state: [u8; 32],
        /// The S256 challenge of the app's verifier.
        challenge: [u8; 32],
    },
}

impl Intent {
    /// The account of a sign-in that must be fresh (a login within the last 300 s, ADR k68q
    /// decision 8 item 6): a deletion, a Start over, the deletion of the old cloud space or a
    /// Start in this browser.
    #[must_use]
    pub fn fresh_account(self) -> Option<AccountId> {
        match self {
            Self::Delete(account)
            | Self::StartOver(account)
            | Self::DeleteOld(account)
            | Self::Found(account) => Some(account),
            Self::SignIn | Self::App { .. } => None,
        }
    }
}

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
    /// The session the browser held when it started the sign-in: an ordinary sign-in replaces it
    /// when the new one is stored, a fresh act only names it as the one that confirmed.
    pub session: Option<TokenHash>,
    /// What the sign-in is for.
    pub intent: Intent,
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

    /// What the transaction of `id` is for, without using it up; `None` when it is missing or
    /// expired.
    #[must_use]
    pub fn intent(&self, id: &TransactionId, now: UnixTime) -> Option<Intent> {
        let found = self.by_id.get(&id.hash())?;
        (now.since(found.created) < TRANSACTION_LIFETIME).then_some(found.intent)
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
