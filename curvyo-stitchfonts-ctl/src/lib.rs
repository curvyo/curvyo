//! The stitch font converter (ADR 0100 decision 1, `specs/0160-embroidery` slice 15): turns
//! Ink/Stitch font folders into Curvyo's stitch font catalogue, bytes in and bytes out.

#![forbid(unsafe_code)]
#![cfg_attr(
    test,
    allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)
)]

pub mod check;
pub mod convert;
pub mod entry;
pub mod gate;
pub mod mapping;
pub mod outline;
pub mod raster;
pub mod review;
pub mod specimen;
pub mod stitch_preview;
pub mod table;
pub mod ttf;
mod ttf_layout;
mod ttf_tables;
