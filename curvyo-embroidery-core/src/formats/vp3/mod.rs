//! Pfaff VP3 in the table: its writer and reader.

pub(crate) mod read;
pub(crate) mod write;

use super::{FileFormat, WriteInput};
use write::write_vp3;

pub(super) const FACTS: FileFormat = FileFormat {
    key: "vp3",
    label: "VP3",
    file_type: "Pfaff VP3",
    maker: "Pfaff",
    first_record_version: 12,
    write: Some(|i: &WriteInput| Ok(write_vp3(i.stitches, i.threads, i.names))),
    read: Some(read::read),
};
