//! The audit log's lines (ADR k68q note 2026-12-14 decision 1): one event per line, keys in a
//! fixed order, every value a hex id, an address, a configured id or a fixed word.

use std::net::IpAddr;

use crate::ids::{AccountId, ProviderId, Reference};
use crate::links_file::{BackupRef, LinkKind, RoomRef};
use crate::refused::Reason;
use crate::session::SessionKind;
use crate::settings::SettingKey;
use crate::time::UnixTime;

/// Why a sign-in failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The transaction cookie or its record is missing, used or expired.
    NoTransaction,
    /// The `state` is wrong.
    State,
    /// The `iss` parameter is wrong or missing.
    Issuer,
    /// The provider answered with an `error` parameter.
    ProviderError,
    /// The token endpoint refused the code.
    Token,
    /// The ID token did not pass a check.
    IdToken,
    /// The account or session files could not be written.
    Store,
    /// A desktop's redeem of a one-time code was refused (unknown, used, expired, wrong verifier,
    /// malformed or the account no longer enabled; one word for all).
    Code,
}

impl Failure {
    /// The audit word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::NoTransaction => "no-transaction",
            Self::State => "state",
            Self::Issuer => "issuer",
            Self::ProviderError => "provider-error",
            Self::Token => "token",
            Self::IdToken => "id-token",
            Self::Store => "store",
            Self::Code => "code",
        }
    }
}

/// Which limit was reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// Too many sign-in starts.
    Starts,
    /// Too many failed callbacks.
    Callbacks,
}

/// Who did something that is not a sign-in: the operator at the admin socket, or an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    /// The operator, over the admin socket.
    Operator,
    /// An account (b2b: an admin in the browser).
    Account(AccountId),
}

impl std::fmt::Display for Actor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Operator => f.write_str("operator"),
            Self::Account(id) => write!(f, "{id}"),
        }
    }
}

/// One event of the audit log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A person signed in.
    Signin {
        /// The account.
        account: AccountId,
        /// The provider.
        provider: ProviderId,
        /// The client address.
        source: IpAddr,
    },
    /// A desktop app redeemed a one-time code and got a session of kind `app`.
    SigninApp {
        /// The account.
        account: AccountId,
        /// The provider.
        provider: ProviderId,
        /// The client address.
        source: IpAddr,
    },
    /// A person ended one of the account's sessions from the sessions list.
    SessionRevoked {
        /// The account.
        account: AccountId,
        /// The client address.
        source: IpAddr,
        /// The kind of the session that ended.
        kind: SessionKind,
    },
    /// A sign-in created an account.
    AccountCreated {
        /// The account.
        account: AccountId,
        /// The provider.
        provider: ProviderId,
        /// The client address.
        source: IpAddr,
    },
    /// A sign-in was refused.
    SigninRefused {
        /// The provider.
        provider: ProviderId,
        /// The client address.
        source: IpAddr,
        /// Why.
        reason: Reason,
        /// What the person was shown.
        reference: Reference,
    },
    /// A sign-in failed.
    SigninFailed {
        /// The provider, when the transaction named one.
        provider: Option<ProviderId>,
        /// The client address.
        source: IpAddr,
        /// Why.
        reason: Failure,
    },
    /// An address reached a limit.
    SigninThrottled {
        /// The client address.
        source: IpAddr,
        /// Which limit.
        reason: Limit,
    },
    /// A person signed out.
    Signout {
        /// The account.
        account: AccountId,
        /// The client address.
        source: IpAddr,
    },
    /// A person signed out everywhere.
    SignoutEverywhere {
        /// The account.
        account: AccountId,
        /// The client address.
        source: IpAddr,
    },
    /// The admin socket or an admin in the browser changed a setting.
    SettingsSet {
        /// Which.
        key: SettingKey,
        /// Who changed it.
        by: Actor,
    },
    /// A room was linked to an account (or a room link became the group link).
    RoomLinked {
        /// The account.
        account: AccountId,
        /// The room.
        room: RoomRef,
        /// What kind of link.
        kind: LinkKind,
    },
    /// A backup record was linked to an account (or moved to it): its id, nothing of its content.
    BackupLinked {
        /// The account.
        account: AccountId,
        /// The record's id.
        backup: BackupRef,
    },
    /// An account was disabled.
    AccountDisabled {
        /// The account.
        account: AccountId,
        /// Who did it.
        by: Actor,
    },
    /// An account was enabled again.
    AccountEnabled {
        /// The account.
        account: AccountId,
        /// Who did it.
        by: Actor,
    },
    /// An account's quota changed.
    AccountQuota {
        /// The account.
        account: AccountId,
        /// Who did it.
        by: Actor,
    },
    /// An account's deletion began (the first step; a crash after it is finished at the next
    /// start).
    AccountDeleted {
        /// The account.
        account: AccountId,
        /// Who did it.
        by: Actor,
    },
    /// A deletion the person asked for was refused after the fresh sign-in.
    AccountDeleteRefused {
        /// The account the deletion was for.
        account: AccountId,
        /// The provider the person signed in with.
        provider: ProviderId,
        /// The client address.
        source: IpAddr,
        /// Why.
        reason: DeleteRefusal,
    },
    /// A person started over (criterion 32d): every link the account held became its old cloud
    /// space; written before the links file.
    StartedOver {
        /// The account.
        account: AccountId,
        /// The room links marked old.
        rooms: u64,
        /// The backup links marked old.
        backups: u64,
    },
    /// The deletion of an account's old cloud space began (its first step).
    OldSpaceDeleted {
        /// The account.
        account: AccountId,
        /// The old rooms to delete.
        rooms: u64,
        /// The old backup records to delete.
        backups: u64,
    },
    /// A Start over, a deletion of the old cloud space or a Start in this browser was refused after
    /// the fresh sign-in.
    FreshSigninRefused {
        /// Which act.
        act: FreshAct,
        /// The account the act was for.
        account: AccountId,
        /// The provider the person signed in with.
        provider: ProviderId,
        /// The client address.
        source: IpAddr,
        /// Why.
        reason: DeleteRefusal,
    },
    /// An admin allowed a refused sign-in: its identity got an account.
    AccountAllowed {
        /// The new account.
        account: AccountId,
        /// The provider.
        provider: ProviderId,
        /// The reference the person was shown.
        reference: Reference,
        /// Who did it.
        by: Actor,
    },
}

/// An act on the account's cloud space that needs a fresh sign-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreshAct {
    /// Start over with an empty cloud space.
    StartOver,
    /// Delete old cloud space.
    DeleteOld,
    /// Start in this browser.
    Found,
}

impl FreshAct {
    /// The audit word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::StartOver => "start-over",
            Self::DeleteOld => "delete-old",
            Self::Found => "found",
        }
    }
}

/// Why a person's deletion of their own account (or a fresh act) was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteRefusal {
    /// The ID token's `auth_time` is missing or not within the last 300 s.
    NotFresh,
    /// The person signed in as another identity than the account's.
    OtherAccount,
}

impl DeleteRefusal {
    /// The audit word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::NotFresh => "not-fresh",
            Self::OtherAccount => "other-account",
        }
    }
}

/// The line of `event` at `time`, with its final newline.
#[must_use]
#[allow(clippy::too_many_lines)] // one flat arm per event: the table of the log's lines
pub fn line(time: UnixTime, event: &Event) -> String {
    let head = format!("{} event=", time.utc_text());
    let tail = match event {
        Event::Signin {
            account,
            provider,
            source,
        } => format!("signin account={account} provider={provider} source={source}"),
        Event::SigninApp {
            account,
            provider,
            source,
        } => format!("signin account={account} provider={provider} source={source} kind=app"),
        Event::SessionRevoked {
            account,
            source,
            kind,
        } => format!(
            "session-revoked account={account} source={source} kind={}",
            kind.word()
        ),
        Event::AccountCreated {
            account,
            provider,
            source,
        } => format!("account-created account={account} provider={provider} source={source}"),
        Event::SigninRefused {
            provider,
            source,
            reason,
            reference,
        } => format!(
            "signin-refused provider={provider} source={source} reason={} ref={reference}",
            reason.word()
        ),
        Event::SigninFailed {
            provider,
            source,
            reason,
        } => format!(
            "signin-failed provider={} source={source} reason={}",
            provider.as_ref().map_or("-", ProviderId::as_str),
            reason.word()
        ),
        Event::SigninThrottled { source, reason } => format!(
            "signin-throttled source={source} reason={}",
            match reason {
                Limit::Starts => "starts",
                Limit::Callbacks => "callbacks",
            }
        ),
        Event::Signout { account, source } => format!("signout account={account} source={source}"),
        Event::SignoutEverywhere { account, source } => {
            format!("signout-everywhere account={account} source={source}")
        }
        Event::SettingsSet { key, by } => format!("settings-set key={} by={by}", key.word()),
        Event::RoomLinked {
            account,
            room,
            kind,
        } => format!(
            "room-linked account={account} room={room} kind={}",
            kind.word()
        ),
        Event::BackupLinked { account, backup } => {
            format!("backup-linked account={account} backup={backup}")
        }
        Event::AccountDisabled { account, by } => {
            format!("account-disabled account={account} by={by}")
        }
        Event::AccountEnabled { account, by } => {
            format!("account-enabled account={account} by={by}")
        }
        Event::AccountQuota { account, by } => {
            format!("account-quota account={account} by={by}")
        }
        Event::AccountDeleted { account, by } => {
            format!("account-deleted account={account} by={by}")
        }
        Event::AccountDeleteRefused {
            account,
            provider,
            source,
            reason,
        } => format!(
            "account-delete-refused account={account} provider={provider} source={source} reason={}",
            reason.word()
        ),
        Event::StartedOver {
            account,
            rooms,
            backups,
        } => format!("start-over account={account} rooms={rooms} backups={backups}"),
        Event::OldSpaceDeleted {
            account,
            rooms,
            backups,
        } => format!("old-space-deleted account={account} rooms={rooms} backups={backups}"),
        Event::FreshSigninRefused {
            act,
            account,
            provider,
            source,
            reason,
        } => format!(
            "fresh-signin-refused act={} account={account} provider={provider} source={source} reason={}",
            act.word(),
            reason.word()
        ),
        Event::AccountAllowed {
            account,
            provider,
            reference,
            by,
        } => {
            format!("account-allowed account={account} provider={provider} ref={reference} by={by}")
        }
    };
    format!("{head}{tail}\n")
}
