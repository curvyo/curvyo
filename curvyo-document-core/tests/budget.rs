//! The tests of this crate that measure time, in one test binary: the nightly filter of
//! `.config/nextest.toml` leaves it out by its name (`docs/guides/test-suite.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "arc_curve_budget.rs"]
mod arc_curve_budget;
#[path = "clone_budget.rs"]
mod clone_budget;
#[path = "compound_write_cost.rs"]
mod compound_write_cost;
#[path = "dimension_budget.rs"]
mod dimension_budget;
#[path = "history_preview_budgets.rs"]
mod history_preview_budgets;
#[path = "object_history_budgets.rs"]
mod object_history_budgets;
#[path = "undo_budgets.rs"]
mod undo_budgets;
