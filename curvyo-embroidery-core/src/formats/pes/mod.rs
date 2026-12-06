//! Brother PES in the table: its writer and reader.

pub(crate) mod pec_read;
pub(crate) mod pec_thumbnail;
pub(crate) mod pec_write;
pub(crate) mod read;
pub(crate) mod write;

use super::{FileFormat, WriteInput};
use write::write_pes;

pub(super) const FACTS: FileFormat = FileFormat {
    key: "pes",
    label: "PES",
    file_type: "Brother PES",
    maker: "Brother",
    first_record_version: 11,
    write: Some(|i: &WriteInput| Ok(write_pes(i.label, i.stitches, i.threads))),
    read: Some(read::read),
};
