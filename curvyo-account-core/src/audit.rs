//! The audit log's lines (ADR k68q note 2026-12-14 decision 1): one event per line, keys in a
//! fixed order, every value a hex id, an address, a configured id or a fixed word.

use std::net::IpAddr;

use crate::ids::{AccountId, ProviderId, Reference};
use crate::links_file::{LinkKind, RoomRef};
use crate::refused::Reason;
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
    /// The admin socket changed a setting.
    SettingsSet {
        /// Which.
        key: SettingKey,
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
}

/// The line of `event` at `time`, with its final newline.
#[must_use]
pub fn line(time: UnixTime, event: &Event) -> String {
    let head = format!("{} event=", time.utc_text());
    let tail = match event {
        Event::Signin {
            account,
            provider,
            source,
        } => format!("signin account={account} provider={provider} source={source}"),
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
        Event::SettingsSet { key } => format!("settings-set key={}", key.word()),
        Event::RoomLinked {
            account,
            room,
            kind,
        } => format!(
            "room-linked account={account} room={room} kind={}",
            kind.word()
        ),
        Event::AccountDisabled { account, by } => {
            format!("account-disabled account={account} by={by}")
        }
        Event::AccountEnabled { account, by } => {
            format!("account-enabled account={account} by={by}")
        }
        Event::AccountQuota { account, by } => {
            format!("account-quota account={account} by={by}")
        }
    };
    format!("{head}{tail}\n")
}
