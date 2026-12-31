//! The machine connector's transport (ADR 0035): TLS 1.3 with a pinned key, pairing by SPAKE2, the
//! connector server with the fake controller or GRBL over serial, and the client the desktop app
//! uses. Native only; the protocol itself is `curvyo-connector-core`.

#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::assert_is_empty)
)]

pub mod admin_log;
pub(crate) mod announce;
pub mod avahi;
pub mod chained_log;
pub(crate) mod claims;
pub mod client;
pub mod clients;
pub mod cloud;
pub mod config_file;
pub mod connector;
pub mod controller;
pub mod controller_link;
pub mod controllers;
pub mod duet;
mod entry_file;
pub mod fake_controller;
mod fake_jog;
pub mod file_settings;
pub mod frames;
pub mod gpgl;
pub mod grbl;
pub mod hex;
pub mod hooks;
pub mod hpgl;
pub mod hub;
pub mod hub_log;
pub mod identity;
pub mod job_log;
pub mod job_send;
pub mod job_store;
pub mod linuxcnc;
pub mod local_setup;
pub mod log_tail;
pub mod machine_dir;
pub mod maintenance;
mod notices;
pub mod pairing;
pub mod pairing_code;
pub mod pin_verifier;
mod poll_stream;
pub mod ports;
pub mod record;
mod record_calls;
mod record_store;
pub mod running_file;
pub mod send_tracked;
#[cfg(feature = "serial")]
pub mod serial_link;
pub mod server;
mod server_accept;
pub mod server_tls;
mod service_store;
mod service_tick;
mod session;
pub mod settings_file;
pub mod slots;
pub mod smoothie;
pub mod spake;
pub mod spki;
mod start_machines;
pub mod state_dir;
pub mod status_limit;
mod supervisor;
pub mod tcp_link;
pub mod token;
#[cfg(feature = "usb")]
pub mod usb_link;
pub mod watch;

pub use uuid::Uuid;

/// Runs the connector's own link thread and hub against a real `linuxcncrsh` (`specs/bkdk` step 6);
/// ignored, started by hand with `CURVYO_SIM_RSH` (see `docs/guides/connector-without-a-machine.md`).
#[cfg(test)]
mod sim_linuxcnc;
