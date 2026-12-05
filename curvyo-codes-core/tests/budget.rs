//! The tests of this crate that measure time, in one test binary: the nightly filter of
//! `.config/nextest.toml` leaves it out by its name (`docs/guides/test-suite.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
#![allow(clippy::duplicate_mod)]

#[path = "batch_cpu_time.rs"]
mod batch_cpu_time;
#[path = "content_cpu_time.rs"]
mod content_cpu_time;
