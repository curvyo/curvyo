//! The tests of this crate that measure time, in one test binary: the nightly filter of
//! `.config/nextest.toml` leaves it out by its name (`docs/guides/test-suite.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "boolean_performance.rs"]
mod boolean_performance;
#[path = "pattern_cpu_time.rs"]
mod pattern_cpu_time;
#[path = "variable_stroke_cpu_budget.rs"]
mod variable_stroke_cpu_budget;
