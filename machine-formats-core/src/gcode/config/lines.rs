//! Reads the header and footer lines of a section and refuses a line that holds a line break.

use serde::{Deserialize, Deserializer};

fn read<'de, D: Deserializer<'de>>(d: D, field: &str) -> Result<Vec<String>, D::Error> {
    let lines = Vec::<String>::deserialize(d)?;
    match lines.iter().position(|l| l.contains(['\n', '\r'])) {
        Some(i) => Err(serde::de::Error::custom(format!(
            "{field}[{i}] holds a line break; one line is one entry"
        ))),
        None => Ok(lines),
    }
}

pub(super) fn spindle_header<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    read(d, "spindle.header")
}

pub(super) fn spindle_footer<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    read(d, "spindle.footer")
}

pub(super) fn laser_header<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    read(d, "laser.header")
}

pub(super) fn laser_footer<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    read(d, "laser.footer")
}
