//! The tests of this crate that measure, in one test binary: the nightly filter of
//! `.config/nextest.toml` leaves it out by its name (`docs/guides/test-suite.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
#![allow(clippy::duplicate_mod)]

#[path = "server_idle_budget.rs"]
mod server_idle_budget;
