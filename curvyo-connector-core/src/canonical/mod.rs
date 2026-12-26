//! Takes a canonical job at the connector: text in, the controller's own job out with its block table
//! (`specs/bkdk-canonical-machine-interface` slice 1, ADR 3vpj decisions 3 to 7).

mod blocks;
mod intake;

pub use crate::assembly::sha256_hex;

pub use blocks::{BLOCKS_FORMAT, Blocks};
pub use intake::{
    CanonicalFacts, Canonized, Held, Refused, StoredConfig, canonize, dialect_keys, formats,
};
pub use machine_formats_core::gcode::canonical::Family;

/// The versions of the canonical text this connector reads: the `<v>` of the E1 line.
pub const CANONICAL_VERSIONS: [u32; 1] = [machine_formats_core::gcode::canonical::VERSION];
