//! The accounts task's decision on a verified sign-in (ADR k68q note 2026-12-14 decisions 3, 4 and
//! 5, note 2026-12-15): the policy, the account, and the files written for a session or a code.
//!
//! Every change that is also an audited event appends its audit line first and changes nothing
//! when that fails; a change is built on a copy and put in force only after its files are written.

use std::net::IpAddr;

use curvyo_account_core::audit::{Event, Failure};
use curvyo_account_core::claims;
use curvyo_account_core::refused::Reason;
use curvyo_account_core::signin::{self, Decision};
use curvyo_account_core::{
    Account, AccountId, AccountStatus, ProviderId, Secret, Session, SessionKind, TokenHash,
    UnixTime,
};

use crate::accounts_signin::{SignIn, SignInAnswer};
use crate::accounts_store;
use crate::accounts_task::AccountsTask;
use crate::clock;
use crate::entropy;

/// What the policy decided for a verified sign-in.
struct Chosen {
    id: AccountId,
    created: bool,
    named: bool,
    identity: claims::Identity,
}

impl AccountsTask {
    /// The policy's decision for a verified sign-in: the account, whether it is new, whether an
    /// `[[admin]]` entry names the person; or the answer that ends the sign-in (a refusal).
    fn choose(&mut self, sign_in: &SignIn) -> Result<Chosen, SignInAnswer> {
        let SignIn {
            provider,
            issuer,
            filters,
            claims,
            source,
            ..
        } = sign_in;
        let provider = provider.clone();
        let identity = match claims::identity(claims, filters) {
            Ok(identity) => identity,
            Err(reason) => {
                let name =
                    claims::display_name(claims.preferred_username.as_deref(), &claims.subject);
                return Err(self.refuse(provider, name, claims.subject.clone(), reason, *source));
            }
        };
        let named = self
            .setup
            .admins
            .names(&provider, &identity.subject, &identity.groups);
        let decision = signin::decide(
            &self.file.accounts,
            issuer,
            &identity.subject,
            named,
            self.file.settings.create_on_first_login,
        );
        let (id, created) = match decision {
            Decision::Refuse(reason) => {
                let (name, subject) = (identity.display_name, identity.subject);
                return Err(self.refuse(provider, name, subject, reason, *source));
            }
            Decision::Existing(id) => (id, false),
            Decision::Create => match entropy::bytes::<16>() {
                Some(bytes) => (AccountId(bytes), true),
                None => return Err(SignInAnswer::Incomplete),
            },
        };
        Ok(Chosen {
            id,
            created,
            named,
            identity,
        })
    }

    /// A verified sign-in: the decision, then its writes (audit, accounts, sessions).
    pub(crate) fn verified(&mut self, sign_in: SignIn) -> SignInAnswer {
        let now = clock::now();
        let chosen = match self.choose(&sign_in) {
            Ok(chosen) => chosen,
            Err(answer) => return answer,
        };
        let SignIn {
            provider,
            issuer,
            source,
            replaces,
            app,
            ..
        } = sign_in;
        let Some(token) = entropy::bytes::<32>().map(Secret) else {
            return SignInAnswer::Incomplete;
        };
        let Chosen {
            id,
            created,
            named,
            identity,
        } = chosen;
        let account = created.then(|| Account {
            id,
            provider: provider.clone(),
            issuer,
            subject: identity.subject,
            display_name: identity.display_name,
            created: now.day(),
            last_sign_in: now.day(),
            quota: None,
            status: AccountStatus::Enabled,
        });
        // A desktop's sign-in stores no session here: it gets one when it redeems its code.
        let session = app
            .is_none()
            .then(|| Session::new(token.hash(), id, SessionKind::Browser, now, named));
        if self.store_sign_in(
            account.as_ref(),
            (id, session, replaces),
            &provider,
            source,
            now,
        ) {
            match app {
                None => SignInAnswer::Signed(token),
                Some(challenge) => match self.app_codes.issue(&token, id, challenge, now) {
                    Ok(()) => SignInAnswer::Code(token),
                    Err(_) => SignInAnswer::Incomplete,
                },
            }
        } else {
            self.audit(&Event::SigninFailed {
                provider: Some(provider),
                source,
                reason: Failure::Store,
            });
            SignInAnswer::Incomplete
        }
    }

    /// Writes a sign-in in the order of the data format: audit lines, accounts, sessions; the
    /// state in memory changes only when all three went through.
    fn store_sign_in(
        &mut self,
        account: Option<&Account>,
        (id, session, replaces): (AccountId, Option<Session>, Option<TokenHash>),
        provider: &ProviderId,
        source: IpAddr,
        now: UnixTime,
    ) -> bool {
        let mut accounts = self.file.accounts.clone();
        if let Some(new) = account {
            if accounts.insert(new.clone()).is_err() {
                return false;
            }
        } else {
            accounts.signed_in(&id, now.day());
        }
        let mut sessions = self.sessions.clone();
        let signed_in = session.is_some();
        if let Some(session) = session {
            sessions.drop_ended(now);
            // The browser's earlier session ends with the new one (one browser, one session).
            if let Some(old) = replaces {
                sessions.remove(&old);
            }
            sessions.insert(session, now);
        }
        let mut events = Vec::new();
        if account.is_some() {
            events.push(Event::AccountCreated {
                account: id,
                provider: provider.clone(),
                source,
            });
        }
        if signed_in {
            events.push(Event::Signin {
                account: id,
                provider: provider.clone(),
                source,
            });
        }
        if !events.iter().all(|event| self.audit(event)) {
            return false;
        }
        let file = curvyo_account_core::AccountsFile {
            settings: self.file.settings,
            accounts,
        };
        let saved = accounts_store::save_file(&self.setup.data, &file)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                if signed_in {
                    accounts_store::save_sessions(&self.setup.data, &sessions)
                        .map_err(|e| e.to_string())
                } else {
                    Ok(())
                }
            });
        if let Err(e) = saved {
            self.log.error(
                "signin-write-failed",
                &format!("a sign-in could not be stored: {e}"),
            );
            return false;
        }
        self.file = file;
        self.sessions = sessions;
        if account.is_some() {
            // A new account may act (a ticket of it, a device group linked to it) from now on.
            self.put_gate();
        }
        true
    }

    /// Lists a refused sign-in under a fresh reference and audits it.
    fn refuse(
        &mut self,
        provider: ProviderId,
        display_name: String,
        subject: String,
        reason: Reason,
        source: IpAddr,
    ) -> SignInAnswer {
        let mut draw = || entropy::bytes::<3>().unwrap_or_default();
        let reference = self.refused.record(
            clock::now(),
            (provider.clone(), display_name, subject),
            reason,
            &mut draw,
        );
        self.audit(&Event::SigninRefused {
            provider,
            source,
            reason,
            reference,
        });
        SignInAnswer::Refused(reference)
    }
}
