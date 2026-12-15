//! The one-time codes of a desktop sign-in, in memory: single use, 60 seconds, at most 10,000.

use std::collections::BTreeMap;

use crate::ids::{AccountId, Secret, TokenHash};
use crate::time::{Seconds, UnixTime};

/// A code lives 60 seconds (ADR k68q note 2026-12-15 decision 5).
pub const APP_CODE_LIFETIME: Seconds = Seconds(60);
/// The most codes held at once (the same as the most transactions).
pub const APP_CODES_MAX: usize = 10_000;

/// The cloud already holds [`APP_CODES_MAX`] live codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("too many desktop sign-ins are under way")]
pub struct TooManyCodes;

#[derive(Debug)]
struct Entry {
    account: AccountId,
    challenge: [u8; 32],
    expires: UnixTime,
}

/// The codes, named by the SHA-256 of their 32 raw bytes; the code itself is never kept.
#[derive(Debug, Default)]
pub struct AppCodes {
    by_hash: BTreeMap<TokenHash, Entry>,
}

impl AppCodes {
    /// Keeps `code` for `account` until `now` plus [`APP_CODE_LIFETIME`], redeemable only with the
    /// verifier whose S256 challenge is `challenge`; the expired ones are dropped first.
    ///
    /// # Errors
    /// [`TooManyCodes`] at [`APP_CODES_MAX`].
    pub fn issue(
        &mut self,
        code: &Secret,
        account: AccountId,
        challenge: [u8; 32],
        now: UnixTime,
    ) -> Result<(), TooManyCodes> {
        self.by_hash.retain(|_, e| now < e.expires);
        if self.by_hash.len() >= APP_CODES_MAX {
            return Err(TooManyCodes);
        }
        self.by_hash.insert(
            code.hash(),
            Entry {
                account,
                challenge,
                expires: now.plus(APP_CODE_LIFETIME),
            },
        );
        Ok(())
    }

    /// The account of the code `code_text` when it is unused, unexpired and `verifier_text`
    /// (the ASCII text, RFC 7636 section 4.2) matches its challenge. The code is used up at the
    /// first lookup whatever follows. `None` for every failure, alike.
    pub fn redeem(
        &mut self,
        code_text: &str,
        verifier_text: &str,
        now: UnixTime,
    ) -> Option<AccountId> {
        let code = Secret::from_text(code_text)?;
        let entry = self.by_hash.remove(&code.hash())?;
        let verifier_ok = Secret::from_text(verifier_text).is_some()
            && crate::app_signin::s256(verifier_text) == entry.challenge;
        (now < entry.expires && verifier_ok).then_some(entry.account)
    }

    /// How many are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_hash.len()
    }

    /// Whether none is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_hash.is_empty()
    }
}
