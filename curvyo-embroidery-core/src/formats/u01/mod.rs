//! Barudan U01 in the table: its writer and reader.

pub(crate) mod read;
pub(crate) mod write;

use super::{FileFormat, WriteInput};
use write::write_u01;

pub(super) const FACTS: FileFormat = FileFormat {
    key: "u01",
    label: "U01",
    file_type: "Barudan U01",
    maker: "Barudan",
    first_record_version: 12,
    write: Some(|i: &WriteInput| Ok(write_u01(i.stitches))),
    read: Some(read::read),
};
