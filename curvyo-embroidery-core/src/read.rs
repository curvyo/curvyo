//! The embroidery file readers: one per format in `machine-formats-core`, reached by the
//! stored format (`specs/0160-embroidery` criteria 134, 138, 139, 143, `adrs.md` EM44).

pub use machine_formats_core::embroidery::{
    DstRead, EmbroideryRead, FALLBACK_THREADS, ReadBlock, ReadThread, read_dst,
};

use crate::formats::OutputFormat;

/// The file `bytes` read as `format`. A file that is not the format or is damaged gives what was
/// read before the damage, possibly nothing.
#[must_use]
pub fn read(format: OutputFormat, bytes: &[u8]) -> EmbroideryRead {
    format.facts().format.read(bytes)
}
