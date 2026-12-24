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

mod accounts_admin;
mod accounts_allow;
mod accounts_app;
mod accounts_browser;
mod accounts_delete;
mod accounts_lines;
mod accounts_old_space;
mod accounts_session;
mod accounts_sessions;
mod accounts_signin;
mod accounts_store;
mod accounts_task;
mod accounts_verified;
#[cfg(unix)]
mod admin_backup;
#[cfg(unix)]
mod admin_command;
#[cfg(unix)]
mod admin_socket;
mod admin_text;
mod admin_text_accounts;
mod admin_wire;
mod admin_wire_account_acts;
mod admin_wire_accounts;
mod admin_wire_pages;
mod announce;
mod api;
mod api_admin;
mod api_app;
mod api_confirmed;
mod api_delete;
mod api_fresh;
mod api_oidc;
mod api_old_space;
mod api_sessions;
mod api_ticket;
mod backup_file;
mod clock;
mod config;
mod config_accounts;
mod config_file;
mod config_metrics;
mod cookies;
mod data_backup;
mod data_dir;
mod entropy;
mod forwarded;
mod headers;
mod health;
mod healthcheck;
mod hub;
mod links_store;
mod log;
mod log_compaction;
mod login_gate;
mod metrics;
mod oidc;
mod oidc_http;
mod oidc_registry;
mod outbox;
mod public_url;
mod room_files;
mod room_scan;
mod routes;
mod server;
mod snapshot_file;
mod socket;
mod store;
mod stream_files;
mod web;
mod web_response;
mod well_known;

pub use accounts_store::{
    ACCOUNTS_DIR, ACCOUNTS_FILE, AUDIT_FILE, SESSIONS_FILE, SettingsStoreError, load_settings,
    quotas_of, save_settings,
};
#[cfg(unix)]
pub use admin_command::{ADMIN_USAGE, run as admin};
#[cfg(unix)]
pub use admin_socket::ADMIN_SOCKET;
pub use announce::Bus;
pub use config::{
    CONFIG_VARIABLE, Config, ConfigError, DEFAULT_DATA, DEFAULT_LISTEN, USAGE, help,
    settings_table, variable,
};
pub use config_accounts::{ClientSecret, OidcProvider, check_trust_root_variables};
pub use config_metrics::{MetricsConfig, MetricsToken};
pub use data_dir::{DATA_FORMAT, DataDir, DataDirError, LOCK, MARKER, Opened};
pub use forwarded::{BadProxy, TrustedProxy, client_address};
pub use healthcheck::healthcheck;
pub use hub::HubError;
pub use log::{Level, Log};
pub use public_url::{BadPublicUrl, PublicUrl};
pub use server::{Server, ServerError};
pub use store::{StoreError, room_hex};
