//! Tajima DST in the table: its writer and reader.

pub(crate) mod read;
pub(crate) mod write;

use super::{FileFormat, WriteInput};
use write::write_dst;

pub(super) const FACTS: FileFormat = FileFormat {
    key: "dst",
    label: "DST",
    file_type: "Tajima DST",
    maker: "Tajima",
    first_record_version: 9,
    write: Some(|i: &WriteInput| write_dst(i.label, i.stitches)),
    read: Some(read::read),
};
