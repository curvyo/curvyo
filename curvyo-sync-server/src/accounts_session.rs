//! The accounts task's sessions in use (ADR k68q note 2026-12-14 decisions 5 and 9): which account a
//! cookie names and what it shows, and sign-out of one session or all of an account's.

use std::net::IpAddr;

use curvyo_account_core::audit::Event;
use curvyo_account_core::{AccountId, SessionKind, SessionToken};

use crate::accounts_signin::MeInfo;
use crate::accounts_store;
use crate::accounts_task::AccountsTask;
use crate::clock;

impl AccountsTask {
    /// What a live session of an enabled account shows, and its account; the session's last use
    /// is touched (the file is written at most once an hour per session).
    pub(crate) fn me(
        &mut self,
        token: &SessionToken,
        kind: SessionKind,
    ) -> Option<(MeInfo, AccountId)> {
        let now = clock::now();
        let hash = token.hash();
        let (account, admin) = {
            let session = self.sessions.live(&hash, now).filter(|s| s.kind == kind)?;
            (session.account, session.admin_state(now, self.started))
        };
        let account = self.file.accounts.get(&account).filter(|a| a.enabled())?;
        let info = MeInfo {
            display_name: account.display_name.clone(),
            provider: account.provider.clone(),
            admin,
        };
        let id = account.id;
        let moved = self
            .sessions
            .get_mut(&hash)
            .is_some_and(|session| session.touch(now));
        if moved {
            // The file never keeps what has ended (security document, `sessions.json`).
            self.sessions.drop_ended(now);
        }
        if moved && let Err(e) = accounts_store::save_sessions(&self.setup.data, &self.sessions) {
            self.log.error(
                "sessions-write-failed",
                &format!("the sessions file could not be written: {e}"),
            );
        }
        Some((info, id))
    }

    /// Ends one session, or all of its account's; `false` when it could not be recorded. A
    /// token that names no live session ends nothing and is not an error.
    pub(crate) fn sign_out(
        &mut self,
        (token, kind): &(SessionToken, SessionKind),
        everywhere: bool,
        source: IpAddr,
    ) -> bool {
        let now = clock::now();
        let hash = token.hash();
        let Some(account) = self
            .sessions
            .live(&hash, now)
            .filter(|s| s.kind == *kind)
            .map(|s| s.account)
        else {
            return true;
        };
        let event = if everywhere {
            Event::SignoutEverywhere { account, source }
        } else {
            Event::Signout { account, source }
        };
        if !self.audit(&event) {
            return false;
        }
        let mut sessions = self.sessions.clone();
        if everywhere {
            sessions.remove_account(&account);
        } else {
            sessions.remove(&hash);
        }
        sessions.drop_ended(now);
        if let Err(e) = accounts_store::save_sessions(&self.setup.data, &sessions) {
            self.log.error(
                "sessions-write-failed",
                &format!("the sessions file could not be written: {e}"),
            );
            return false;
        }
        self.sessions = sessions;
        true
    }
}
