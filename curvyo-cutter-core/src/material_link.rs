//! An operation's link to a cutter material (`specs/0159-cutting-plotter` criteria 59, 65,
//! `adrs.md` L5, PL24): `op_settings.material` with the set last seen and the typed overrides,
//! and the numbers the operation runs with.

use serde_json::{Map, Value};

use crate::material::{CutterSet, MaterialSpeed};
use crate::numbers::{Passes, PressurePct, SpeedMmS};
use crate::operation::{CutterSettings, Field, KEY_PASSES, KEY_PRESSURE, KEY_SPEED};

/// The `op_settings` key of the link.
pub const KEY_MATERIAL: &str = "material";

/// The numbers of a set, as the link keeps them last seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeenSet {
    /// Pressure.
    pub pressure: PressurePct,
    /// Speed, as the record holds it.
    pub speed: MaterialSpeed,
    /// Passes.
    pub passes: Passes,
}

impl SeenSet {
    /// The numbers of `set`.
    #[must_use]
    pub const fn of(set: &CutterSet) -> Self {
        Self {
            pressure: set.pressure,
            speed: set.speed,
            passes: set.passes,
        }
    }
}

/// The link of one operation (criterion 59).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialLink {
    /// The material's id.
    pub id: String,
    /// Its name when the numbers were last taken.
    pub name: String,
    /// The record's `modified` then.
    pub modified: i64,
    /// The set of the operation's tool last seen; `None` when the material had none.
    pub seen: Option<SeenSet>,
    /// The fields typed while linked, in the order of their stored keys.
    pub overrides: Vec<Field>,
}

/// The stored key of an overridable field.
const fn field_key(field: Field) -> &'static str {
    match field {
        Field::Pressure => KEY_PRESSURE,
        Field::Speed => KEY_SPEED,
        Field::Passes => KEY_PASSES,
    }
}

impl MaterialLink {
    /// The link a pick makes: no overrides (a pick clears them, `adrs.md` L5).
    #[must_use]
    pub fn picked(id: &str, name: &str, modified: i64, set: Option<&CutterSet>) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            modified,
            seen: set.map(SeenSet::of),
            overrides: Vec::new(),
        }
    }

    /// Adds `field` to the overrides, kept in key order.
    pub fn override_field(&mut self, field: Field) {
        if !self.overrides.contains(&field) {
            self.overrides.push(field);
            self.overrides.sort_by_key(|f| field_key(*f));
        }
    }

    /// The link stored in `op_settings`, and whether it was damaged (read as no link). Absent
    /// reads as `None` without damage.
    #[must_use]
    pub fn read(settings: &Map<String, Value>) -> (Option<Self>, bool) {
        let Some(value) = settings.get(KEY_MATERIAL) else {
            return (None, false);
        };
        let link = (|| {
            let map = value.as_object()?;
            let text = |key: &str| map.get(key)?.as_str().map(str::to_owned);
            let seen = match map.get("set") {
                None => None,
                Some(set) => {
                    let set = set.as_object()?;
                    let n = |key: &str| set.get(key).and_then(Value::as_u64);
                    Some(SeenSet {
                        pressure: PressurePct::new(n(KEY_PRESSURE)?)?,
                        speed: MaterialSpeed::new(n(KEY_SPEED)?)?,
                        passes: Passes::new(n(KEY_PASSES)?)?,
                    })
                }
            };
            let overrides = match map.get("overrides") {
                None => Vec::new(),
                Some(list) => list
                    .as_array()?
                    .iter()
                    .map(|key| key.as_str().and_then(Field::parse))
                    .collect::<Option<Vec<Field>>>()?,
            };
            Some(Self {
                id: text("id")?,
                name: text("name")?,
                modified: map.get("modified")?.as_i64()?,
                seen,
                overrides,
            })
        })();
        let damaged = link.is_none();
        (link, damaged)
    }

    /// The stored value.
    #[must_use]
    pub fn write(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".into(), Value::from(self.id.clone()));
        map.insert("name".into(), Value::from(self.name.clone()));
        map.insert("modified".into(), Value::from(self.modified));
        if let Some(seen) = self.seen {
            let mut set = Map::new();
            set.insert(KEY_PRESSURE.into(), Value::from(seen.pressure.get()));
            set.insert(KEY_SPEED.into(), Value::from(seen.speed.get()));
            set.insert(KEY_PASSES.into(), Value::from(seen.passes.get()));
            map.insert("set".into(), Value::Object(set));
        }
        if !self.overrides.is_empty() {
            map.insert(
                "overrides".into(),
                Value::Array(
                    self.overrides
                        .iter()
                        .map(|f| Value::from(field_key(*f)))
                        .collect(),
                ),
            );
        }
        Value::Object(map)
    }
}

/// The numbers an operation runs with (criterion 59): each field from `set` unless overridden
/// or the set is absent, then the operation's own; Speed clamped to the machine's `max_speed`.
#[must_use]
pub fn linked_settings(
    own: CutterSettings,
    set: Option<SeenSet>,
    overrides: &[Field],
    max_speed: SpeedMmS,
) -> CutterSettings {
    let Some(set) = set else {
        return own;
    };
    let takes = |field| !overrides.contains(&field);
    CutterSettings {
        pressure: if takes(Field::Pressure) {
            set.pressure
        } else {
            own.pressure
        },
        speed: if takes(Field::Speed) {
            set.speed.on_machine(max_speed)
        } else {
            own.speed
        },
        passes: if takes(Field::Passes) {
            set.passes
        } else {
            own.passes
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material::{MaterialTool, SetSource};

    fn vinyl() -> CutterSet {
        CutterSet {
            tool: MaterialTool::DragKnife,
            pressure: PressurePct::new(40).unwrap(),
            speed: MaterialSpeed::new(20).unwrap(),
            passes: Passes::ONE,
            source: SetSource::Typed,
        }
    }

    /// Criteria 59 and 65: the link reads back; a typed Passes stays the operation's own.
    #[test]
    fn c59_the_link_round_trips_and_an_override_keeps_its_own_number() {
        let mut link = MaterialLink::picked("m1", "Vinyl", 7, Some(&vinyl()));
        link.override_field(Field::Passes);
        let mut settings = Map::new();
        settings.insert(KEY_MATERIAL.into(), link.write());
        assert_eq!(MaterialLink::read(&settings), (Some(link.clone()), false));
        let own = CutterSettings {
            pressure: PressurePct::new(10).unwrap(),
            speed: SpeedMmS::new(100).unwrap(),
            passes: Passes::new(2).unwrap(),
        };
        let max = SpeedMmS::new(800).unwrap();
        let run = linked_settings(own, link.seen, &link.overrides, max);
        assert_eq!(
            (run.pressure.get(), run.speed.get(), run.passes.get()),
            (40, 20, 2)
        );
        assert_eq!(linked_settings(own, None, &[], max), own);
        settings.insert(KEY_MATERIAL.into(), Value::from("x"));
        assert_eq!(MaterialLink::read(&settings), (None, true));
    }
}
