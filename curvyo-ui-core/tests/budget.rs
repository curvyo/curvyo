//! The tests of this crate that measure time, in one test binary: the nightly filter of
//! `.config/nextest.toml` leaves it out by its name (`docs/guides/test-suite.md`).
//!
//! Each file is a module. `#[path]` keeps a file's own `mod x;` pointing into `tests/`.
//! A helper module (`support`, `cpu_time`) is loaded by each file that uses it.
#![allow(clippy::duplicate_mod)]

#[path = "acceptance_0019_budgets_tester.rs"]
mod acceptance_0019_budgets_tester;
#[path = "acceptance_0019_stretch_budgets_tester.rs"]
mod acceptance_0019_stretch_budgets_tester;
#[path = "glyph_search_budget.rs"]
mod glyph_search_budget;
#[path = "library_budget.rs"]
mod library_budget;
#[path = "mirror_budgets.rs"]
mod mirror_budgets;
#[path = "multi_object_transform_budgets.rs"]
mod multi_object_transform_budgets;
#[path = "svg_text_budget.rs"]
mod svg_text_budget;
#[path = "text_on_path_budgets.rs"]
mod text_on_path_budgets;
