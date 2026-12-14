//! The decision of a verified sign-in: sign in to an account, create one, or refuse.

use crate::account::{ACCOUNTS_MAX, Accounts};
use crate::ids::AccountId;
use crate::refused::Reason;

/// What a verified identity that passed the provider's filters gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// The identity has this account.
    Existing(AccountId),
    /// The identity gets a new account.
    Create,
    /// The identity is refused.
    Refuse(Reason),
}

/// Decides for the identity (`issuer`, `subject`). An account that exists and is enabled signs in
/// whatever else holds, a disabled one is refused `disabled`; one is created when an `[[admin]]` entry names the identity (either form) or
/// `create_on_first_login` is on, and only below [`ACCOUNTS_MAX`]; every other identity is
/// refused `no-account`.
#[must_use]
pub fn decide(
    accounts: &Accounts,
    issuer: &str,
    subject: &str,
    named_admin: bool,
    create_on_first_login: bool,
) -> Decision {
    if let Some(account) = accounts.find(issuer, subject) {
        return if account.enabled() {
            Decision::Existing(account.id)
        } else {
            Decision::Refuse(Reason::Disabled)
        };
    }
    if !(named_admin || create_on_first_login) {
        return Decision::Refuse(Reason::NoAccount);
    }
    if accounts.len() >= ACCOUNTS_MAX {
        return Decision::Refuse(Reason::Full);
    }
    Decision::Create
}
