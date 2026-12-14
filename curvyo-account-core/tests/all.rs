//! The integration tests of this crate in one test binary (`docs/guides/build-performance.md`).

#[path = "accounts_file.rs"]
mod accounts_file;
#[path = "jwks_refused_audit.rs"]
mod jwks_refused_audit;
#[path = "links_file.rs"]
mod links_file;
#[path = "sessions.rs"]
mod sessions;
#[path = "settings.rs"]
mod settings;
#[path = "signin_rules.rs"]
mod signin_rules;
#[path = "throttle.rs"]
mod throttle;
#[path = "ticket.rs"]
mod ticket;
#[path = "time_ids.rs"]
mod time_ids;
