//! The cloud's instance settings and the text of its `accounts.json`, as pure functions over
//! values and strings (ADR 1zr0 decision 1 and its note of 2026-12-13, ADR k68q note 2026-12-13).
//!
//! Pure and wasm-compatible (`CLAUDE.md` §6): no file, clock, randomness or thread. The server
//! reads and writes the files; this crate says what the settings, accounts and sessions are, which
//! sign-ins are allowed and what the files' text is, byte for byte.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod account;
mod accounts_file;
mod admin_rule;
pub mod app_code;
pub mod app_signin;
pub mod audit;
pub mod callback;
pub mod claims;
pub mod confirmed;
mod ids;
pub mod jwks;
pub mod links_file;
pub mod refused;
mod session;
mod sessions_file;
mod settings;
pub mod signin;
pub mod start_over;
pub mod throttle;
mod ticket;
mod time;
pub mod transaction;

pub use account::{ACCOUNTS_MAX, Account, AccountStatus, Accounts, AccountsError};
pub use accounts_file::{ACCOUNTS_FORMAT, AccountsFile, AccountsFileError, decode, encode};
pub use admin_rule::{AdminName, AdminNames};
pub use ids::{
    AccountId, PROVIDER_ID_MAX, ProviderId, REFERENCE_ALPHABET, Reference, Secret, SessionToken,
    Source, TokenHash, TransactionId,
};
pub use session::{
    ADMIN_WINDOW, AdminState, LAST_USE_STEP, SESSION_ABSOLUTE, SESSION_IDLE,
    SESSIONS_PER_ACCOUNT_MAX, Session, SessionKind, Sessions,
};
pub use sessions_file::{
    SESSIONS_FORMAT, SessionsFileError, decode as decode_sessions, encode as encode_sessions,
};
pub use settings::{
    Bytes, Effective, GRACE_DAYS_DEFAULT, GRACE_DAYS_MAX, InstanceSettings, Login, LoginOff,
    QUOTA_MIN, ROOM_QUOTA_DEFAULT, SettingKey, SettingValue, SettingsError, effective_login,
};
pub use ticket::{TICKET_LIFETIME, TICKETS_MAX, TICKETS_PER_ACCOUNT_MAX, Tickets, TicketsFull};
pub use time::{Day, Seconds, UnixTime};
