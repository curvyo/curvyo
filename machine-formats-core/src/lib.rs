//! SPIKE (spec bkdk stage 1): the typed canonical program and the writers that turn it into
//! machine text, with no dependency on any Curvyo crate.
#![forbid(unsafe_code)]

pub mod cnc;
pub mod laser;
pub mod program;
pub mod restart;
pub mod text;
pub mod units;
