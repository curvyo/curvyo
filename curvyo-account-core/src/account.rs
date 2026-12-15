//! The account records and their table, found by id and by (issuer, subject).

use std::collections::BTreeMap;

use crate::ids::{AccountId, ProviderId};
use crate::settings::Bytes;
use crate::time::Day;

/// The most accounts one cloud holds (ADR k68q note 2026-12-14 decision 4); one more is refused
/// with the reason `full`.
pub const ACCOUNTS_MAX: usize = 10_000;

/// Whether an account may act (ADR k68q note 2026-12-14 (b2)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccountStatus {
    /// It signs in and its devices sync.
    #[default]
    Enabled,
    /// The admin disabled it: no sign-in, no ticket, its devices and rooms are refused.
    Disabled,
    /// Its deletion began and is not finished (slice b2b writes it); it never counts as enabled.
    Deleting,
}

impl AccountStatus {
    /// The word of the file.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
            Self::Deleting => "deleting",
        }
    }

    /// The status of a file's word.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        [Self::Enabled, Self::Disabled, Self::Deleting]
            .into_iter()
            .find(|s| s.word() == word)
    }
}

/// One account: nothing but what the sign-in needs (no e-mail, group, picture or provider token).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The 16 random bytes that name it.
    pub id: AccountId,
    /// The `[[oidc]]` entry the person signed in with at first.
    pub provider: ProviderId,
    /// The provider's issuer, as configured.
    pub issuer: String,
    /// The provider's `sub` claim.
    pub subject: String,
    /// The name shown, set once at the first sign-in.
    pub display_name: String,
    /// The day of the first sign-in.
    pub created: Day,
    /// The day of the latest sign-in.
    pub last_sign_in: Day,
    /// The most its linked rooms store together; none is unlimited (at least `QUOTA_MIN`).
    pub quota: Option<Bytes>,
    /// Whether it may act.
    pub status: AccountStatus,
}

impl Account {
    /// Whether the account may sign in and its devices may act.
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.status == AccountStatus::Enabled
    }
}

/// Why an account is not added to the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AccountsError {
    /// The table holds [`ACCOUNTS_MAX`] accounts.
    #[error("the cloud holds as many accounts as it may")]
    Full,
    /// An account with that id or that (issuer, subject) exists.
    #[error("an account with that id or identity exists")]
    Duplicate,
}

/// The accounts of a cloud.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Accounts {
    by_id: BTreeMap<AccountId, Account>,
    by_identity: BTreeMap<(String, String), AccountId>,
}

impl Accounts {
    /// How many accounts there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Whether there is none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// Adds `account`.
    ///
    /// # Errors
    /// [`AccountsError::Full`] at [`ACCOUNTS_MAX`]; [`AccountsError::Duplicate`] when the id or
    /// the identity is taken.
    pub fn insert(&mut self, account: Account) -> Result<(), AccountsError> {
        let identity = (account.issuer.clone(), account.subject.clone());
        if self.by_id.contains_key(&account.id) || self.by_identity.contains_key(&identity) {
            return Err(AccountsError::Duplicate);
        }
        if self.by_id.len() >= ACCOUNTS_MAX {
            return Err(AccountsError::Full);
        }
        self.by_identity.insert(identity, account.id);
        self.by_id.insert(account.id, account);
        Ok(())
    }

    /// The account with `id`.
    #[must_use]
    pub fn get(&self, id: &AccountId) -> Option<&Account> {
        self.by_id.get(id)
    }

    /// The account of the identity (`issuer`, `subject`): two providers with the same person's
    /// e-mail are two identities, so two accounts.
    #[must_use]
    pub fn find(&self, issuer: &str, subject: &str) -> Option<&Account> {
        let id = self
            .by_identity
            .get(&(issuer.to_owned(), subject.to_owned()))?;
        self.by_id.get(id)
    }

    /// The account with `id`, to change its status or quota (its identity stays).
    pub fn get_mut(&mut self, id: &AccountId) -> Option<&mut Account> {
        self.by_id.get_mut(id)
    }

    /// Removes the account `id`; the account, if there was one.
    pub fn remove(&mut self, id: &AccountId) -> Option<Account> {
        let account = self.by_id.remove(id)?;
        self.by_identity
            .remove(&(account.issuer.clone(), account.subject.clone()));
        Some(account)
    }

    /// Sets the latest sign-in day of `id`; `false` when there is no such account.
    pub fn signed_in(&mut self, id: &AccountId, day: Day) -> bool {
        self.by_id
            .get_mut(id)
            .map(|a| a.last_sign_in = day)
            .is_some()
    }

    /// Every account, by id.
    pub fn iter(&self) -> impl Iterator<Item = &Account> {
        self.by_id.values()
    }
}
