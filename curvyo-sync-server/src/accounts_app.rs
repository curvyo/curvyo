//! The accounts task's redeem of a desktop's one-time code for a session of kind `app` (ADR k68q
//! note 2026-12-15).

use std::net::IpAddr;

use curvyo_account_core::audit::{Event, Failure};
use curvyo_account_core::{AccountId, Secret, Session, SessionKind, SessionToken};
use tokio::sync::oneshot::Sender;

use crate::accounts_store;
use crate::accounts_task::AccountsTask;
use crate::clock;
use crate::entropy;

/// A desktop redeems a one-time code.
pub(crate) struct Redeem {
    pub(crate) source: IpAddr,
    /// The code's text as sent; a request that was not the right shape sends empty texts.
    pub(crate) code: String,
    /// The verifier's text as sent.
    pub(crate) verifier: String,
    pub(crate) reply: Sender<RedeemAnswer>,
}

/// The answer to a redeem.
pub(crate) enum RedeemAnswer {
    /// The new session's token.
    Token(SessionToken),
    /// The one answer of every failure.
    Invalid,
    /// The source is blocked: wait this many seconds.
    Blocked(u64),
}

impl AccountsTask {
    /// Redeems a code: the throttle's gate first, then the code (used up whatever follows), its
    /// verifier and the account; a session of kind `app` on success.
    pub(crate) fn redeem(&mut self, redeem: Redeem) {
        let Redeem {
            source,
            code,
            verifier,
            reply,
        } = redeem;
        let now = clock::now();
        if let Some(wait) = self.blocked(source, now) {
            let _ = reply.send(RedeemAnswer::Blocked(wait));
            return;
        }
        let found = self
            .app_codes
            .redeem(&code, &verifier, now)
            .and_then(|id| self.file.accounts.get(&id))
            .filter(|a| a.enabled())
            .map(|a| (a.id, a.provider.clone()));
        let Some((account, provider)) = found else {
            self.failed(source, None, Failure::Code, true);
            let _ = reply.send(RedeemAnswer::Invalid);
            return;
        };
        let answer = match self.store_app_session(account, &provider, source) {
            Some(token) => RedeemAnswer::Token(token),
            None => RedeemAnswer::Invalid,
        };
        let _ = reply.send(answer);
    }

    /// Makes and stores the session of a redeemed code; its audit line comes first.
    fn store_app_session(
        &mut self,
        account: AccountId,
        provider: &curvyo_account_core::ProviderId,
        source: IpAddr,
    ) -> Option<SessionToken> {
        let now = clock::now();
        let token = Secret(entropy::bytes()?);
        let session = Session::new(token.hash(), account, SessionKind::App, now, false);
        let event = Event::SigninApp {
            account,
            provider: provider.clone(),
            source,
        };
        if !self.audit(&event) {
            return None;
        }
        let mut sessions = self.sessions.clone();
        sessions.drop_ended(now);
        sessions.insert(session, now);
        if let Err(e) = accounts_store::save_sessions(&self.setup.data, &sessions) {
            self.log.error(
                "signin-write-failed",
                &format!("a sign-in could not be stored: {e}"),
            );
            self.failed(source, Some(provider.clone()), Failure::Store, false);
            return None;
        }
        self.sessions = sessions;
        Some(token)
    }
}
