//! The self-hostable Curvyo relay (ADR 0031 decision 11): a WebSocket and file-store shell
//! around the sans-I/O relay of `curvyo-sync-core`.
//!
//! It decrypts nothing and parses no document: it stores the sealed envelopes and keyring
//! entries the relay rules accept, in one data directory, and passes frames between the devices
//! of a room. The library exists so the integration tests can start the server in-process; the
//! binary in `main.rs` only reads its configuration and waits for SIGTERM or SIGINT, or runs the
//! `healthcheck` subcommand.

#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod accounts_store;
#[cfg(unix)]
mod admin_command;
#[cfg(unix)]
mod admin_socket;
mod admin_text;
mod admin_wire;
mod announce;
mod backup_file;
mod config;
mod config_file;
mod data_dir;
mod forwarded;
mod headers;
mod health;
mod healthcheck;
mod hub;
mod log;
mod outbox;
mod public_url;
mod room_files;
mod room_scan;
mod routes;
mod server;
mod snapshot_file;
mod socket;
mod store;
mod web;
mod web_response;
mod well_known;

pub use accounts_store::{
    ACCOUNTS_DIR, ACCOUNTS_FILE, SettingsStoreError, load_settings, quotas_of, save_settings,
};
#[cfg(unix)]
pub use admin_command::{ADMIN_USAGE, run as admin};
#[cfg(unix)]
pub use admin_socket::ADMIN_SOCKET;
pub use announce::Bus;
pub use config::{
    CONFIG_VARIABLE, Config, ConfigError, DEFAULT_DATA, DEFAULT_LISTEN, USAGE, variable,
};
pub use data_dir::{DATA_FORMAT, DataDir, DataDirError, LOCK, MARKER, Opened};
pub use forwarded::{BadProxy, TrustedProxy, client_address};
pub use healthcheck::healthcheck;
pub use hub::HubError;
pub use log::Log;
pub use public_url::{BadPublicUrl, PublicUrl};
pub use server::{Server, ServerError};
pub use store::{StoreError, room_hex};
