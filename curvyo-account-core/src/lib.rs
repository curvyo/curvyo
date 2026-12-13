//! The cloud's instance settings and the text of its `accounts.json`, as pure functions over
//! values and strings (ADR 1zr0 decision 1 and its note of 2026-12-13, ADR k68q note 2026-12-13).
//!
//! Pure and wasm-compatible (`CLAUDE.md` §6): no file, clock, randomness or thread. The server
//! reads and writes the file; this crate says what the settings are, what is valid, and what the
//! file's text is, byte for byte.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod accounts_file;
mod settings;

pub use accounts_file::{ACCOUNTS_FORMAT, AccountsFileError, decode, encode};
pub use settings::{
    Bytes, InstanceSettings, QUOTA_MIN, ROOM_QUOTA_DEFAULT, SettingKey, SettingsError,
};
