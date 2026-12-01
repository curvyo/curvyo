//! The stored `entry.<key>` register of one item in one operation (`specs/0139` criteria 19 to
//! 22, `specs/0160` criteria 106, 107, adrs EM28): per outline reference a set start point, a
//! fixed direction or both; each family applies its own rule to what it reads.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::own_tabs::{PathFraction, RecordDamage};

/// The fixed direction of a path (`0139` criterion 20); Automatic has no record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// From its first stored point.
    AsDrawn,
    /// From its last stored point.
    Reversed,
}

impl Direction {
    /// The stored text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AsDrawn => "as_drawn",
            Self::Reversed => "reversed",
        }
    }

    /// The direction of a stored text.
    #[must_use]
    pub fn of_str(text: &str) -> Option<Self> {
        match text {
            "as_drawn" => Some(Self::AsDrawn),
            "reversed" => Some(Self::Reversed),
            _ => None,
        }
    }
}

/// One outline's entry: at least one of a start point and a direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Entry {
    /// A closed outline's set start point.
    pub start: Option<PathFraction>,
    /// A fixed direction.
    pub direction: Option<Direction>,
}

impl Entry {
    /// The entry of `start` and `direction`, `None` when both are Automatic.
    #[must_use]
    pub const fn new(start: Option<PathFraction>, direction: Option<Direction>) -> Option<Self> {
        if start.is_none() && direction.is_none() {
            None
        } else {
            Some(Self { start, direction })
        }
    }
}

/// The entries of one item in one operation, by outline reference. A missing outline is
/// Automatic.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EntryRegister(BTreeMap<String, Entry>);

const FIELD_START: &str = "start";
const FIELD_DIRECTION: &str = "direction";

impl EntryRegister {
    /// The entry of the outline `reference`, `None` when it is Automatic.
    #[must_use]
    pub fn get(&self, reference: &str) -> Option<Entry> {
        self.0.get(reference).copied()
    }

    /// Sets (`Some`) or clears (`None`, Automatic) the entry of the outline `reference`.
    pub fn set(&mut self, reference: String, entry: Option<Entry>) {
        match entry {
            Some(entry) => {
                self.0.insert(reference, entry);
            }
            None => {
                self.0.remove(&reference);
            }
        }
    }

    /// Every outline reference with its entry, in reference order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Entry)> {
        self.0.iter().map(|(r, e)| (r.as_str(), *e))
    }

    /// Whether every outline is Automatic (the register goes).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The stored register.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut map = Map::new();
        for (reference, entry) in &self.0 {
            let mut fields = Map::new();
            if let Some(at) = entry.start {
                fields.insert(FIELD_START.to_owned(), Value::from(at.ppb()));
            }
            if let Some(d) = entry.direction {
                fields.insert(FIELD_DIRECTION.to_owned(), Value::from(d.as_str()));
            }
            map.insert(reference.clone(), Value::Object(fields));
        }
        Value::Object(map)
    }
}

/// Reads a stored `entry.<key>` register.
///
/// # Errors
/// The damage of a register that does not read.
pub fn read_entry_register(value: &Value) -> Result<EntryRegister, RecordDamage> {
    let map = value.as_object().ok_or(RecordDamage::NotAMap)?;
    let mut out = BTreeMap::new();
    for (reference, entry) in map {
        let entry = entry.as_object().ok_or(RecordDamage::NotAMap)?;
        if entry
            .keys()
            .any(|k| k != FIELD_START && k != FIELD_DIRECTION)
        {
            return Err(RecordDamage::UnknownField);
        }
        let start = entry
            .get(FIELD_START)
            .map(|start| {
                let ppb = start.as_u64().ok_or(RecordDamage::WrongType)?;
                PathFraction::new(ppb).ok_or(RecordDamage::BadFraction)
            })
            .transpose()?;
        let direction = entry
            .get(FIELD_DIRECTION)
            .map(|direction| {
                let text = direction.as_str().ok_or(RecordDamage::WrongType)?;
                Direction::of_str(text).ok_or(RecordDamage::BadValue)
            })
            .transpose()?;
        let read = Entry::new(start, direction).ok_or(RecordDamage::UnknownField)?;
        out.insert(reference.clone(), read);
    }
    Ok(EntryRegister(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_start_and_a_direction_together_read_back_equal() {
        let mut entries = EntryRegister::default();
        let start = PathFraction::new(125);
        entries.set("0".to_owned(), Entry::new(start, Some(Direction::Reversed)));
        entries.set("g:1".to_owned(), Entry::new(None, Some(Direction::AsDrawn)));
        let value = entries.to_value();
        assert_eq!(
            value,
            json!({ "0": { "start": 125, "direction": "reversed" }, "g:1": { "direction": "as_drawn" } })
        );
        assert_eq!(read_entry_register(&value), Ok(entries.clone()));
        entries.set("0".to_owned(), None);
        entries.set("g:1".to_owned(), Entry::new(None, None));
        assert!(entries.is_empty());
    }

    #[test]
    fn a_damaged_register_names_its_damage() {
        let read = |v: Value| read_entry_register(&v);
        assert_eq!(read(json!(3)), Err(RecordDamage::NotAMap));
        assert_eq!(read(json!({ "0": {} })), Err(RecordDamage::UnknownField));
        assert_eq!(
            read(json!({ "0": { "end": 1 } })),
            Err(RecordDamage::UnknownField)
        );
        assert_eq!(
            read(json!({ "0": { "start": 1_500_000_000_u64 } })),
            Err(RecordDamage::BadFraction)
        );
        assert_eq!(
            read(json!({ "0": { "direction": "sideways" } })),
            Err(RecordDamage::BadValue)
        );
    }
}
