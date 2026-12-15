//! The browser sessions: what a session record is, when it lives, and when it holds admin rights.

use std::collections::BTreeMap;

use crate::ids::{AccountId, TokenHash};
use crate::time::{Seconds, UnixTime};

/// A session ends after 7 days without use (criterion 26).
pub const SESSION_IDLE: Seconds = Seconds(604_800);
/// A session ends 30 days after its sign-in whatever its use (criterion 26).
pub const SESSION_ABSOLUTE: Seconds = Seconds(2_592_000);
/// The last use is stored rounded down to this step, so the file is rewritten at most once an
/// hour per active session.
pub const LAST_USE_STEP: Seconds = Seconds(3_600);
/// A sign-in that the `[[admin]]` names match gives admin rights for this long (ADR k68q
/// decision 3).
pub const ADMIN_WINDOW: Seconds = Seconds(43_200);
/// The most live sessions of one account; at the next, the oldest goes **(Proposal)**.
pub const SESSIONS_PER_ACCOUNT_MAX: usize = 100;

/// What a session is for: the channel its token travels in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    /// A browser's cookie.
    Browser,
    /// A desktop app's bearer token; never holds admin rights (ADR k68q note 2026-12-15).
    App,
}

impl SessionKind {
    /// The word of `sessions.json`, `/api/sessions` and the audit log.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::App => "app",
        }
    }

    /// The kind of a word; `None` for any other.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "browser" => Some(Self::Browser),
            "app" => Some(Self::App),
            _ => None,
        }
    }
}

/// What a session's admin rights are (`/api/me`'s `admin` word).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdminState {
    /// It holds admin rights now.
    Active,
    /// It had them and they ended (the window, a restart, a removed name): signing in again
    /// renews them.
    Renew,
    /// It never had them.
    None,
}

impl AdminState {
    /// The word of `/api/me`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Renew => "renew",
            Self::None => "none",
        }
    }
}

/// One session: stored by the SHA-256 of its token, never the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// The SHA-256 of the token's 32 bytes.
    pub hash: TokenHash,
    /// Whose it is.
    pub account: AccountId,
    /// What it is for.
    pub kind: SessionKind,
    /// When the person signed in.
    pub created: UnixTime,
    /// The latest use, rounded down to [`LAST_USE_STEP`].
    pub last_use: UnixTime,
    /// The end of the admin rights this sign-in gave; none without.
    pub admin_until: Option<UnixTime>,
}

impl Session {
    /// A session of `kind` signed in at `now`; with `admin` a browser session holds admin rights
    /// for [`ADMIN_WINDOW`]; an app session never does.
    #[must_use]
    pub fn new(
        hash: TokenHash,
        account: AccountId,
        kind: SessionKind,
        now: UnixTime,
        admin: bool,
    ) -> Self {
        Self {
            hash,
            account,
            kind,
            created: now,
            last_use: now.floor(LAST_USE_STEP),
            admin_until: (admin && kind == SessionKind::Browser).then(|| now.plus(ADMIN_WINDOW)),
        }
    }

    /// Whether it has not ended by idleness or by age.
    #[must_use]
    pub fn live(&self, now: UnixTime) -> bool {
        now.since(self.last_use) < SESSION_IDLE && now.since(self.created) < SESSION_ABSOLUTE
    }

    /// Records a use at `now`; `true` when the stored last use moved (the file is to be written).
    pub fn touch(&mut self, now: UnixTime) -> bool {
        let rounded = now.floor(LAST_USE_STEP);
        let moved = rounded > self.last_use;
        if moved {
            self.last_use = rounded;
        }
        moved
    }

    /// The admin rights of the session at `now` in a process that started at `started`.
    #[must_use]
    pub fn admin_state(&self, now: UnixTime, started: UnixTime) -> AdminState {
        if self.admin(now, started) {
            AdminState::Active
        } else if self.admin_until.is_some() {
            AdminState::Renew
        } else {
            AdminState::None
        }
    }

    /// Whether it holds admin rights at `now` in a process that started at `started`: the window
    /// has not ended and its sign-in was in this process, so a restart drops every right and a
    /// name removed from the config file is gone without trusting a stored time alone.
    #[must_use]
    pub fn admin(&self, now: UnixTime, started: UnixTime) -> bool {
        self.admin_until.is_some_and(|until| {
            now < until
                && until
                    .0
                    .checked_sub(ADMIN_WINDOW.0)
                    .is_some_and(|signed_in| signed_in >= started.0)
        })
    }
}

/// The sessions of a cloud, by token hash.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sessions {
    by_hash: BTreeMap<TokenHash, Session>,
}

impl Sessions {
    /// Adds `session`; when its account then holds more than [`SESSIONS_PER_ACCOUNT_MAX`] live
    /// sessions the oldest goes. Returns the hashes removed.
    pub fn insert(&mut self, session: Session, now: UnixTime) -> Vec<TokenHash> {
        let account = session.account;
        self.by_hash.insert(session.hash, session);
        let mut mine: Vec<(UnixTime, TokenHash)> = self
            .by_hash
            .values()
            .filter(|s| s.account == account && s.live(now))
            .map(|s| (s.created, s.hash))
            .collect();
        mine.sort();
        let surplus = mine.len().saturating_sub(SESSIONS_PER_ACCOUNT_MAX);
        let gone: Vec<TokenHash> = mine.into_iter().take(surplus).map(|(_, h)| h).collect();
        for hash in &gone {
            self.by_hash.remove(hash);
        }
        gone
    }

    /// Adds a session read from the file, without the per-account limit; `false` when its hash is
    /// already there.
    pub fn restore(&mut self, session: Session) -> bool {
        self.by_hash.insert(session.hash, session).is_none()
    }

    /// The live session with `hash`.
    #[must_use]
    pub fn live(&self, hash: &TokenHash, now: UnixTime) -> Option<&Session> {
        self.by_hash.get(hash).filter(|s| s.live(now))
    }

    /// The session with `hash`, live or not, to touch it.
    pub fn get_mut(&mut self, hash: &TokenHash) -> Option<&mut Session> {
        self.by_hash.get_mut(hash)
    }

    /// Removes one session; `true` when it existed.
    pub fn remove(&mut self, hash: &TokenHash) -> bool {
        self.by_hash.remove(hash).is_some()
    }

    /// Removes every session of `account`; how many went.
    pub fn remove_account(&mut self, account: &AccountId) -> usize {
        let before = self.by_hash.len();
        self.by_hash.retain(|_, s| s.account != *account);
        before - self.by_hash.len()
    }

    /// Drops the sessions that ended; how many went.
    pub fn drop_ended(&mut self, now: UnixTime) -> usize {
        let before = self.by_hash.len();
        self.by_hash.retain(|_, s| s.live(now));
        before - self.by_hash.len()
    }

    /// Drops the sessions of every account for which `keep` says no; how many went.
    pub fn retain_accounts(&mut self, keep: impl Fn(&AccountId) -> bool) -> usize {
        let before = self.by_hash.len();
        self.by_hash.retain(|_, s| keep(&s.account));
        before - self.by_hash.len()
    }

    /// Ends the admin rights of every session that held them, as of `started`: their end becomes
    /// the start time, so none is active (a right needs a sign-in after the start) and `/api/me`
    /// still says `renew`. How many changed. A server calls it at start, so a restart drops every
    /// right whatever the clock says.
    pub fn end_admin_rights(&mut self, started: UnixTime) -> usize {
        let mut ended = 0;
        for session in self.by_hash.values_mut() {
            if session.admin_until.is_some_and(|until| until != started) {
                session.admin_until = Some(started);
                ended += 1;
            }
        }
        ended
    }

    /// The live sessions of `account`.
    #[must_use]
    pub fn count(&self, account: &AccountId, now: UnixTime) -> usize {
        self.of(account, now).count()
    }

    /// The live sessions of `account`.
    pub fn of<'a>(
        &'a self,
        account: &'a AccountId,
        now: UnixTime,
    ) -> impl Iterator<Item = &'a Session> {
        self.by_hash
            .values()
            .filter(move |s| s.account == *account && s.live(now))
    }

    /// Every session, by hash.
    pub fn iter(&self) -> impl Iterator<Item = &Session> {
        self.by_hash.values()
    }

    /// Whether there is none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_hash.is_empty()
    }

    /// How many there are, live or not.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_hash.len()
    }
}
