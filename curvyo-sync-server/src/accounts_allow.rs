//! "Allow" (ADR k68q note 2026-12-14 decision 4 and (b2)): an admin turns a refused sign-in of
//! the last 24 hours into an account, by its reference.
//!
//! Only a refusal for want of an account qualifies: a provider's e-mail domain or group filter,
//! a disabled account and a full cloud are not overridden here. The identity gets its account
//! once; the listed refusals of that identity go with it.

use curvyo_account_core::audit::{Actor, Event};
use curvyo_account_core::refused::{Reason, Refusal};
use curvyo_account_core::{
    Account, AccountId, AccountStatus, AccountsError, AccountsFile, ProviderId, Reference, UnixTime,
};

use crate::accounts_store;
use crate::accounts_task::AccountsTask;
use crate::admin_wire::ErrorWord;
use crate::clock;
use crate::entropy;

/// The account an Allow created.
pub(crate) struct Created {
    pub(crate) account: AccountId,
    pub(crate) name: String,
    pub(crate) provider: ProviderId,
}

impl AccountsTask {
    /// Creates the account of the refusal listed under `reference`: the audit line first, then
    /// `accounts.json`; nothing changes when either cannot be written.
    pub(crate) fn allow(&mut self, reference: Reference, by: Actor) -> Result<Created, ErrorWord> {
        let now = clock::now();
        let (refusal, issuer) = self.allowable(reference, now)?;
        let id = entropy::bytes::<16>()
            .map(AccountId)
            .ok_or(ErrorWord::Store)?;
        let account = Account {
            id,
            provider: refusal.provider.clone(),
            issuer,
            subject: refusal.subject.clone(),
            display_name: refusal.display_name.clone(),
            created: now.day(),
            // The file format has no "never": until the first sign-in `last_sign_in` is
            // `created` (security document §7.1).
            last_sign_in: now.day(),
            quota: None,
            status: AccountStatus::Enabled,
        };
        let mut accounts = self.file.accounts.clone();
        match accounts.insert(account) {
            Ok(()) => {}
            Err(AccountsError::Full) => return Err(ErrorWord::Full),
            Err(AccountsError::Duplicate) => {
                // The identity has an account by now: nothing is left to allow.
                self.refused
                    .remove_identity(&refusal.provider, &refusal.subject);
                return Err(ErrorWord::UnknownRef);
            }
        }
        let event = Event::AccountAllowed {
            account: id,
            provider: refusal.provider.clone(),
            reference,
            by,
        };
        let file = AccountsFile {
            settings: self.file.settings,
            accounts,
        };
        if !self.audit(&event) || accounts_store::save_file(&self.setup.data, &file).is_err() {
            self.log.error(
                "account-write-failed",
                "an account could not be created for Allow",
            );
            return Err(ErrorWord::Store);
        }
        self.file = file;
        self.refused
            .remove_identity(&refusal.provider, &refusal.subject);
        // The new account may act (a ticket of it, a device group linked to it) from now on.
        self.put_gate();
        Ok(Created {
            account: id,
            name: refusal.display_name,
            provider: refusal.provider,
        })
    }

    /// The listed refusal of `reference` and the configured issuer of its provider, when it is
    /// one Allow may answer: a refusal for want of an account, from a provider still configured.
    fn allowable(
        &self,
        reference: Reference,
        now: UnixTime,
    ) -> Result<(Refusal, String), ErrorWord> {
        let refusal = self
            .refused
            .find(&reference, now)
            .cloned()
            .ok_or(ErrorWord::UnknownRef)?;
        match refusal.reason {
            Reason::NoAccount => {}
            Reason::EmailDomain | Reason::Group => return Err(ErrorWord::Filtered),
            Reason::Disabled => return Err(ErrorWord::DisabledAccount),
            Reason::Full => return Err(ErrorWord::Full),
        }
        // The provider may be gone from the configuration since the refusal.
        let issuer = self
            .setup
            .registry
            .config(&refusal.provider)
            .map(|config| config.issuer.clone())
            .ok_or(ErrorWord::UnknownRef)?;
        Ok((refusal, issuer))
    }
}
