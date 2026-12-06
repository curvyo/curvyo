//! Janome JEF in the table: its writer and reader.

pub(crate) mod hoops;
pub(crate) mod read;
pub(crate) mod write;

use super::{FileFormat, WriteInput};
use write::write_jef;

pub(super) const FACTS: FileFormat = FileFormat {
    key: "jef",
    label: "JEF",
    file_type: "Janome JEF",
    maker: "Janome",
    first_record_version: 11,
    write: Some(|i: &WriteInput| Ok(write_jef(i.stitches, i.threads))),
    read: Some(read::read),
};
