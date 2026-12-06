//! Melco EXP in the table: its writer and reader.

pub(crate) mod read;
pub(crate) mod write;

use super::{FileFormat, WriteInput};
use write::write_exp;

pub(super) const FACTS: FileFormat = FileFormat {
    key: "exp",
    label: "EXP",
    file_type: "Melco EXP",
    maker: "Melco",
    first_record_version: 11,
    write: Some(|i: &WriteInput| Ok(write_exp(i.stitches))),
    read: Some(read::read),
};
