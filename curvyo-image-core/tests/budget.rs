//! The tests of this crate that measure time, in one test binary: the nightly filter of
//! `.config/nextest.toml` leaves it out by its name (`docs/guides/test-suite.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "adjust_budgets.rs"]
mod adjust_budgets;
#[path = "budgets.rs"]
mod budgets;
