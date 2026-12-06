//! Singer XXX in the table: its writer and reader.

pub(crate) mod read;
pub(crate) mod write;

use super::{FileFormat, WriteInput};
use write::write_xxx;

pub(super) const FACTS: FileFormat = FileFormat {
    key: "xxx",
    label: "XXX",
    file_type: "Singer XXX",
    maker: "Singer",
    first_record_version: 12,
    write: Some(|i: &WriteInput| Ok(write_xxx(i.stitches, i.threads))),
    read: Some(read::read),
};
