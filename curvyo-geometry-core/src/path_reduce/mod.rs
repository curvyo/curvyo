//! The removal order of Smart simplify: one sequence of node removals per path whose prefixes are
//! the results at each amount (`specs/0172-node-edit-overhaul` slice 4, ADR 0110 decisions 3 to 5).

// Short names are the maths of a fit; indices and counts are far below 2^52.
#![allow(clippy::many_single_char_names, clippy::cast_precision_loss)]

mod job;
mod order;
pub(crate) mod span_fit;
mod span_grid;

#[allow(unused_imports)] // used by `run_refit` (0172 5b.5)
pub(crate) use job::stretch_deviation;
pub use job::{ReductionJob, ReductionOptions, reduce_order};
pub use order::ReductionOrder;
