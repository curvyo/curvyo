//! A fill item's Start and End markers in one operation (`specs/0160` criterion 108, adrs EM29):
//! the stored `fill_ends.<key>` register `{ start?: { u, v }, end?: { u, v } }`, each marker a
//! share of the item's bounding box as an own centre is.

use serde_json::{Map, Value};

use crate::own_centres::{CentreDamage, OwnCentre, read_own_centre};

const FIELD_START: &str = "start";
const FIELD_END: &str = "end";

/// A fill's markers; at least one is set while the register exists.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FillEnds {
    /// Where the fill begins, `None` for Automatic.
    pub start: Option<OwnCentre>,
    /// Where it ends, `None` for Automatic.
    pub end: Option<OwnCentre>,
}

impl FillEnds {
    /// Whether both are Automatic (the register goes).
    #[must_use]
    pub const fn is_automatic(self) -> bool {
        self.start.is_none() && self.end.is_none()
    }

    /// The stored register.
    #[must_use]
    pub fn to_map(self) -> Map<String, Value> {
        let mut map = Map::new();
        for (field, at) in [(FIELD_START, self.start), (FIELD_END, self.end)] {
            if let Some(at) = at {
                map.insert(field.to_owned(), Value::Object(at.to_map()));
            }
        }
        map
    }
}

/// Reads a stored `fill_ends.<key>` register.
///
/// # Errors
/// The damage of a register that does not read; an empty map is a field that is missing.
pub fn read_fill_ends(value: &Value) -> Result<FillEnds, CentreDamage> {
    let map = value.as_object().ok_or(CentreDamage::NotAMap)?;
    if map.keys().any(|k| k != FIELD_START && k != FIELD_END) {
        return Err(CentreDamage::UnknownField);
    }
    let read = |field: &str| map.get(field).map(read_own_centre).transpose();
    let ends = FillEnds {
        start: read(FIELD_START)?,
        end: read(FIELD_END)?,
    };
    if ends.is_automatic() {
        return Err(CentreDamage::WrongType);
    }
    Ok(ends)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn markers_read_back_equal_and_damage_is_named() {
        let ends = FillEnds {
            start: OwnCentre::new(0.0, 1.0),
            end: None,
        };
        let value = Value::Object(ends.to_map());
        assert_eq!(value, json!({ "start": { "u": 0.0, "v": 1.0 } }));
        assert_eq!(read_fill_ends(&value), Ok(ends));
        assert_eq!(read_fill_ends(&json!(1)), Err(CentreDamage::NotAMap));
        assert_eq!(read_fill_ends(&json!({})), Err(CentreDamage::WrongType));
        assert_eq!(
            read_fill_ends(&json!({ "middle": {} })),
            Err(CentreDamage::UnknownField)
        );
        assert_eq!(
            read_fill_ends(&json!({ "end": { "u": 2.0, "v": 0.5 } })),
            Err(CentreDamage::OutsideBox)
        );
    }
}
