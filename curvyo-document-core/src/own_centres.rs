//! The own Circular centre of one item in one operation (`specs/0160` criteria 84, 92, adrs E7):
//! the stored `centres.<key>` register `{ u, v }`, the centre as a share of the item's bounding
//! box from its left and top edges.

use serde_json::{Map, Value, json};

const FIELD_U: &str = "u";
const FIELD_V: &str = "v";
/// Stored shares are rounded to this many parts (a micrometre on a metre-wide item).
const PARTS: f64 = 1_000_000.0;

/// An own centre: `u` across and `v` down the item's bounding box, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OwnCentre {
    u: f64,
    v: f64,
}

/// Why a stored `centres.<key>` register does not read: the item takes its centroid, the
/// register is kept unchanged and the page shows the damaged-values notice (criterion 92).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CentreDamage {
    /// Not a map.
    NotAMap,
    /// A field this build does not know.
    UnknownField,
    /// A missing field or a value that is not a number.
    WrongType,
    /// A share outside 0 to 1: the centre lies outside the bounding box.
    OutsideBox,
}

impl OwnCentre {
    /// The centre at `u` across and `v` down, `None` outside 0 to 1 or not finite.
    #[must_use]
    pub fn new(u: f64, v: f64) -> Option<Self> {
        let share = |x: f64| (0.0..=1.0).contains(&x);
        (share(u) && share(v)).then(|| Self {
            u: (u * PARTS).round() / PARTS,
            v: (v * PARTS).round() / PARTS,
        })
    }

    /// The centre nearest `u` and `v` inside the bounding box (a drag past its edge stops there);
    /// a share that is not finite reads as the middle.
    #[must_use]
    pub fn clamped(u: f64, v: f64) -> Self {
        let share = |x: f64| {
            if x.is_finite() {
                x.clamp(0.0, 1.0)
            } else {
                0.5
            }
        };
        Self {
            u: (share(u) * PARTS).round() / PARTS,
            v: (share(v) * PARTS).round() / PARTS,
        }
    }

    /// The share across the bounding box, from its left edge.
    #[must_use]
    pub const fn u(self) -> f64 {
        self.u
    }

    /// The share down the bounding box, from its top edge.
    #[must_use]
    pub const fn v(self) -> f64 {
        self.v
    }

    /// The stored register.
    #[must_use]
    pub fn to_map(self) -> Map<String, Value> {
        let mut map = Map::new();
        map.insert(FIELD_U.to_owned(), json!(self.u));
        map.insert(FIELD_V.to_owned(), json!(self.v));
        map
    }
}

/// Reads a stored `centres.<key>` register.
///
/// # Errors
/// The damage of a register that does not read.
pub fn read_own_centre(value: &Value) -> Result<OwnCentre, CentreDamage> {
    let map = value.as_object().ok_or(CentreDamage::NotAMap)?;
    if map.keys().any(|k| k != FIELD_U && k != FIELD_V) {
        return Err(CentreDamage::UnknownField);
    }
    let share = |field: &str| {
        map.get(field)
            .and_then(Value::as_f64)
            .ok_or(CentreDamage::WrongType)
    };
    OwnCentre::new(share(FIELD_U)?, share(FIELD_V)?).ok_or(CentreDamage::OutsideBox)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_centre_reads_back_equal() {
        let centre = OwnCentre::new(0.25, 1.0).unwrap();
        let value = Value::Object(centre.to_map());
        assert_eq!(value, json!({ "u": 0.25, "v": 1.0 }));
        assert_eq!(read_own_centre(&value), Ok(centre));
        assert_eq!(
            OwnCentre::clamped(-3.0, 1.5),
            OwnCentre::new(0.0, 1.0).unwrap()
        );
        assert_eq!(OwnCentre::clamped(f64::NAN, 0.5).u(), 0.5);
        assert_eq!(OwnCentre::new(1.0 / 3.0, 0.0).unwrap().u(), 0.333_333);
    }

    #[test]
    fn a_damaged_centre_names_its_damage() {
        let read = |v: Value| read_own_centre(&v);
        assert_eq!(read(json!([0.5])), Err(CentreDamage::NotAMap));
        assert_eq!(
            read(json!({ "u": 0.5, "v": 0.5, "w": 1 })),
            Err(CentreDamage::UnknownField)
        );
        assert_eq!(read(json!({ "u": 0.5 })), Err(CentreDamage::WrongType));
        assert_eq!(
            read(json!({ "u": "a", "v": 0.5 })),
            Err(CentreDamage::WrongType)
        );
        assert_eq!(
            read(json!({ "u": 1.5, "v": 0.5 })),
            Err(CentreDamage::OutsideBox)
        );
        assert_eq!(
            read(json!({ "u": 0.5, "v": -0.1 })),
            Err(CentreDamage::OutsideBox)
        );
    }
}
