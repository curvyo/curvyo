//! The serde spelling of a section's dialect key, `mill-*` or `laser-*`.

use serde::{Deserialize, Deserializer, Serializer};

/// The `mill-*` key of a spindle dialect.
pub(super) mod mill {
    use super::{Deserialize, Deserializer, Serializer};
    use crate::gcode::Dialect;

    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's `with` passes the field by reference
    pub fn serialize<S: Serializer>(dialect: &Dialect, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(dialect.key())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Dialect, D::Error> {
        let key = String::deserialize(d)?;
        Dialect::parse(&key).ok_or_else(|| {
            serde::de::Error::custom(format!("{key} is not a mill-* dialect this version knows"))
        })
    }
}

/// The `laser-*` key of a laser dialect.
pub(super) mod laser {
    use super::{Deserialize, Deserializer, Serializer};
    use crate::laser::Dialect;

    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's `with` passes the field by reference
    pub fn serialize<S: Serializer>(dialect: &Dialect, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(dialect.key())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Dialect, D::Error> {
        let key = String::deserialize(d)?;
        Dialect::parse(&key).ok_or_else(|| {
            serde::de::Error::custom(format!("{key} is not a laser-* dialect this version knows"))
        })
    }
}
