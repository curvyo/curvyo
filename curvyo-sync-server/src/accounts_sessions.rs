//! The accounts task's session list and revoke for one account (ADR k68q note 2026-12-15), the
//! mirror of `api_sessions.rs`.

use std::net::IpAddr;

use curvyo_account_core::audit::Event;
use curvyo_account_core::{SessionKind, SessionToken, TokenHash};
use tokio::sync::oneshot::Sender;

use crate::accounts_store;
use crate::accounts_task::AccountsTask;
use crate::clock;

/// How many hex digits of a stored hash name a session in the list.
const ID_DIGITS: usize = 16;

/// One row of the session list.
pub(crate) struct SessionRow {
    /// The first 16 hex digits of the stored hash (not secret, not the whole hash).
    pub(crate) id: String,
    pub(crate) kind: SessionKind,
    pub(crate) created: u64,
    pub(crate) last_use: u64,
    pub(crate) current: bool,
}

/// A request to end one of the caller's account's sessions.
pub(crate) struct Revoke {
    pub(crate) token: SessionToken,
    pub(crate) kind: SessionKind,
    pub(crate) id: String,
    pub(crate) source: IpAddr,
    pub(crate) reply: Sender<RevokeAnswer>,
}

/// The answer to a revoke.
pub(crate) enum RevokeAnswer {
    /// The session ended; `current` when it was the caller's own.
    Revoked { current: bool },
    /// The caller has no such session.
    Unknown,
    /// The caller's own session is not live.
    SignedOut,
    /// The change could not be recorded.
    Failed,
}

impl AccountsTask {
    /// The live sessions of the caller's account, newest first; `None` when the caller's session
    /// is not live.
    pub(crate) fn sessions_list(
        &mut self,
        token: &SessionToken,
        kind: SessionKind,
    ) -> Option<Vec<SessionRow>> {
        let (_, account) = self.me(token, kind)?;
        let own = token.hash();
        let mut rows: Vec<(u64, TokenHash, SessionRow)> = self
            .sessions
            .of(&account, clock::now())
            .map(|s| {
                let row = SessionRow {
                    id: id_of(&s.hash),
                    kind: s.kind,
                    created: s.created.0,
                    last_use: s.last_use.0,
                    current: s.hash == own,
                };
                (s.created.0, s.hash, row)
            })
            .collect();
        rows.sort_by_key(|(created, hash, _)| std::cmp::Reverse((*created, *hash)));
        Some(rows.into_iter().map(|(_, _, row)| row).collect())
    }

    /// Ends the session `id` among the caller's account's sessions.
    pub(crate) fn revoke(&mut self, revoke: Revoke) {
        let Revoke {
            token,
            kind,
            id,
            source,
            reply,
        } = revoke;
        let _ = reply.send(self.revoked(&token, kind, &id, source));
    }

    fn revoked(
        &mut self,
        token: &SessionToken,
        kind: SessionKind,
        id: &str,
        source: IpAddr,
    ) -> RevokeAnswer {
        let Some((_, account)) = self.me(token, kind) else {
            return RevokeAnswer::SignedOut;
        };
        let now = clock::now();
        let Some((hash, ended)) = self
            .sessions
            .of(&account, now)
            .find(|s| id_of(&s.hash) == id)
            .map(|s| (s.hash, s.kind))
        else {
            return RevokeAnswer::Unknown;
        };
        let event = Event::SessionRevoked {
            account,
            source,
            kind: ended,
        };
        if !self.audit(&event) {
            return RevokeAnswer::Failed;
        }
        let mut sessions = self.sessions.clone();
        sessions.remove(&hash);
        sessions.drop_ended(now);
        if let Err(e) = accounts_store::save_sessions(&self.setup.data, &sessions) {
            self.log.error(
                "sessions-write-failed",
                &format!("the sessions file could not be written: {e}"),
            );
            return RevokeAnswer::Failed;
        }
        self.sessions = sessions;
        RevokeAnswer::Revoked {
            current: hash == token.hash(),
        }
    }
}

fn id_of(hash: &TokenHash) -> String {
    hash.to_string().chars().take(ID_DIGITS).collect()
}
