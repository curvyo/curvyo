//! The machine writers: a typed program in, the text of one controller's dialect out
//! (`specs/bkdk-canonical-machine-interface`, ADR g155).

#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)
)]

pub mod embroidery;
pub mod gcode;
pub mod laser;
pub mod plotter;
pub mod units;

/// The crate's version: `0.1.0` while it is a workspace member, equal to its tag without the `v`
/// after the cut (S1-C38).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
