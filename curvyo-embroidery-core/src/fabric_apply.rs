//! The settings an operation sews with on a page with a fabric (`specs/0160-embroidery` criteria
//! 97, 98, 103, `adrs.md` EM24): the pure resolution of an operation's own settings, its overrides
//! and the fabric's values, with the stored shapes of the page's fabric link and the overrides.

use serde_json::{Map, Value, json};

use crate::fabric::{CentiMm, FabricValues, Stabiliser};
use crate::fabric_builtins::WOVEN_COTTON;
use crate::operation::OpKind;
use crate::operation_settings::{EmbroiderySettings, Field};

/// The process register of the page's fabric, `x.curvyo.embroidery.fabric`: `{ id, name,
/// modified, values }` with the values last seen; absent for No fabric.
pub const FABRIC_REGISTER: &str = "fabric";
/// The `op_settings` key of an operation's overrides: the keys typed while a fabric applied.
pub const KEY_FABRIC_OVERRIDES: &str = "fabric_overrides";

/// Every field a fabric can set (criterion 98); a kind takes those it has.
const FABRIC_FIELDS: [Field; 8] = [
    Field::RowSpacing,
    Field::Underlay,
    Field::Expand,
    Field::ZigzagSpacing,
    Field::PullCompensation,
    Field::CentreWalk,
    Field::Contour,
    Field::ZigzagUnderlay,
];

/// The fields of `kind` a fabric sets (criterion 98): a fill's Row spacing, Underlay and Expand,
/// a satin's Zigzag spacing, the Satin column's Pull compensation and underlay switches; none for
/// a line stitch.
#[must_use]
pub fn fabric_fields(kind: OpKind) -> Vec<Field> {
    FABRIC_FIELDS
        .into_iter()
        .filter(|f| kind.fields().contains(f))
        .collect()
}

/// The stored value `fabric` gives `field`; `None` for a field no fabric sets.
#[must_use]
pub fn fabric_value(field: Field, fabric: &FabricValues) -> Option<Value> {
    let mm = |v: CentiMm| Some(json!(v.mm()));
    match field {
        Field::RowSpacing => mm(fabric.fill_density),
        Field::Expand | Field::PullCompensation => mm(fabric.pull_comp),
        Field::ZigzagSpacing => mm(fabric.satin_density),
        Field::Underlay => Some(json!(fabric.fill_underlay)),
        Field::CentreWalk => Some(json!(fabric.satin_underlay.centre_walk)),
        Field::Contour => Some(json!(fabric.satin_underlay.contour)),
        Field::ZigzagUnderlay => Some(json!(fabric.satin_underlay.zigzag)),
        _ => None,
    }
}

/// The settings an operation of `kind` sews with: its own settings with every field the fabric
/// sets that is not one of `overrides` taken from `fabric`; its own settings for No fabric.
#[must_use]
pub fn apply_fabric(
    kind: OpKind,
    own: EmbroiderySettings,
    overrides: &[Field],
    fabric: Option<&FabricValues>,
) -> EmbroiderySettings {
    let Some(fabric) = fabric else {
        return own;
    };
    fabric_fields(kind)
        .into_iter()
        .filter(|f| !overrides.contains(f))
        .fold(own, |settings, field| {
            fabric_value(field, fabric)
                .and_then(|value| settings.with_stored(field, &value))
                .unwrap_or(settings)
        })
}

/// The overrides of an operation of `kind` stored in `stored`; unknown keys are dropped.
#[must_use]
pub fn read_overrides(kind: OpKind, stored: &Map<String, Value>) -> Vec<Field> {
    let fields = fabric_fields(kind);
    stored
        .get(KEY_FABRIC_OVERRIDES)
        .and_then(Value::as_array)
        .map(|keys| {
            keys.iter()
                .filter_map(Value::as_str)
                .filter_map(|key| Field::of(kind, key))
                .filter(|f| fields.contains(f))
                .collect()
        })
        .unwrap_or_default()
}

/// Stores `overrides` in the `op_settings` map `map`, the key absent when there is none.
pub fn write_overrides(map: &mut Map<String, Value>, overrides: &[Field]) {
    if overrides.is_empty() {
        map.remove(KEY_FABRIC_OVERRIDES);
    } else {
        let keys: Vec<Value> = overrides.iter().map(|f| Value::from(f.key())).collect();
        map.insert(KEY_FABRIC_OVERRIDES.to_owned(), Value::Array(keys));
    }
}

/// The page's fabric link (criteria 97, 100, 103): the fabric's id and name, its `modified` and
/// the values last seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageFabric {
    /// The fabric's id (a built-in's fixed id or a record id).
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its `modified` when last seen.
    pub modified: i64,
    /// Its values when last seen.
    pub values: FabricValues,
}

impl PageFabric {
    /// The link of `id` with `name`, `modified` and `values`.
    #[must_use]
    pub fn new(id: &str, name: &str, modified: i64, values: FabricValues) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            modified,
            values,
        }
    }

    /// The stored register value.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let v = &self.values;
        json!({
            "id": self.id,
            "name": self.name,
            "modified": self.modified,
            "values": {
                "fill_density_mm": v.fill_density.mm(),
                "satin_density_mm": v.satin_density.mm(),
                "pull_comp_mm": v.pull_comp.mm(),
                "fill_underlay": v.fill_underlay,
                "centre_walk": v.satin_underlay.centre_walk,
                "contour": v.satin_underlay.contour,
                "zigzag": v.satin_underlay.zigzag,
                "stabiliser": v.stabiliser.key(),
                "topping": v.topping,
            },
        })
    }

    /// The link stored in `value` with how many of its values were damaged, each read as Woven
    /// cotton's (criterion 103); `None` when it names no fabric id.
    #[must_use]
    pub fn read(value: &Value) -> Option<(Self, usize)> {
        let id = value.get("id").and_then(Value::as_str)?;
        let name = value.get("name").and_then(Value::as_str).unwrap_or(id);
        let modified = value.get("modified").and_then(Value::as_i64).unwrap_or(0);
        let empty = Map::new();
        let stored = value
            .get("values")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        let mut values = WOVEN_COTTON.values;
        let mut damaged = 0;
        for key in ["fill_density_mm", "satin_density_mm", "pull_comp_mm"] {
            match stored.get(key).and_then(Value::as_f64) {
                Some(mm) => match values.with_length(key, mm) {
                    Ok(next) => values = next,
                    Err(_) => damaged += 1,
                },
                None => damaged += 1,
            }
        }
        for key in [
            "fill_underlay",
            "centre_walk",
            "contour",
            "zigzag",
            "topping",
        ] {
            match stored.get(key).and_then(Value::as_bool) {
                Some(on) => values = values.with_switch(key, on).unwrap_or(values),
                None => damaged += 1,
            }
        }
        match stored
            .get("stabiliser")
            .and_then(Value::as_str)
            .and_then(Stabiliser::parse)
        {
            Some(s) => values.stabiliser = s,
            None => damaged += 1,
        }
        Some((Self::new(id, name, modified, values), damaged))
    }
}

/// The Output group's line of a page with `fabric` (criterion 99): "Fabric: Knit (T-shirt).
/// Cut-away stabiliser." with ", topping" when on; a long name is cut with "…" so the line keeps
/// 70 characters.
#[must_use]
pub fn fabric_line(fabric: &PageFabric) -> String {
    let v = &fabric.values;
    let tail = match (v.stabiliser, v.topping) {
        (Stabiliser::None, false) => "No stabiliser.".to_owned(),
        (Stabiliser::None, true) => "No stabiliser, topping.".to_owned(),
        (s, false) => format!("{} stabiliser.", s.label()),
        (s, true) => format!("{} stabiliser, topping.", s.label()),
    };
    let room = 70 - "Fabric: . ".chars().count() - tail.chars().count();
    let name = if fabric.name.chars().count() > room {
        let cut: String = fabric.name.chars().take(room - 1).collect();
        format!("{cut}…")
    } else {
        fabric.name.clone()
    };
    format!("Fabric: {name}. {tail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fabric_builtins::{FABRIC_BUILTINS, KNIT, builtin_fabric};
    use crate::operation_settings::edit_setting;

    fn denim() -> FabricValues {
        builtin_fabric("denim").unwrap().values
    }

    /// Criterion 97's test: Knit on a Tatami and a Satin column sets Row spacing, Zigzag spacing,
    /// Pull compensation, the Tatami's underlay and the column's centre walk and zigzag.
    #[test]
    fn c97_knit_sets_the_tatami_and_the_satin_column() {
        let own = EmbroiderySettings::default();
        let tatami = apply_fabric(OpKind::Tatami, own, &[], Some(&KNIT.values));
        assert_eq!(tatami.value(Field::RowSpacing), json!(0.4));
        assert_eq!(tatami.value(Field::Expand), json!(0.3));
        assert_eq!(tatami.value(Field::Underlay), json!(true));
        let column = apply_fabric(OpKind::SatinColumn, own, &[], Some(&KNIT.values));
        assert_eq!(column.value(Field::ZigzagSpacing), json!(0.4));
        assert_eq!(column.value(Field::PullCompensation), json!(0.3));
        assert_eq!(column.value(Field::CentreWalk), json!(true));
        assert_eq!(column.value(Field::Contour), json!(false));
        assert_eq!(column.value(Field::ZigzagUnderlay), json!(true));
        assert_eq!(
            apply_fabric(OpKind::Tatami, own, &[], None),
            own,
            "No fabric"
        );
    }

    /// Criterion 98's table: which fields each kind takes; a line stitch takes nothing.
    #[test]
    fn c98_the_fields_each_kind_takes() {
        use Field::{Expand, RowSpacing, Underlay};
        assert_eq!(
            fabric_fields(OpKind::Tatami),
            [RowSpacing, Underlay, Expand]
        );
        assert_eq!(fabric_fields(OpKind::Gradient), [RowSpacing]);
        assert_eq!(fabric_fields(OpKind::Guided), [RowSpacing, Underlay]);
        assert_eq!(fabric_fields(OpKind::Meander), [Underlay, Expand]);
        assert_eq!(fabric_fields(OpKind::Satin), [Field::ZigzagSpacing]);
        assert_eq!(fabric_fields(OpKind::SatinColumn).len(), 5);
        for kind in [
            OpKind::Running,
            OpKind::Bean,
            OpKind::Zigzag,
            OpKind::Ripple,
        ] {
            assert!(fabric_fields(kind).is_empty(), "{kind:?}");
        }
    }

    /// Criterion 98's test: an override stays when the fabric changes; the other value follows.
    #[test]
    fn c98_an_override_keeps_its_own_value_across_fabrics() {
        let typed = edit_setting(
            OpKind::Tatami,
            EmbroiderySettings::default(),
            "row_spacing_mm",
            "0.3",
        )
        .unwrap();
        let overrides = [Field::RowSpacing];
        let on_denim = apply_fabric(OpKind::Tatami, typed, &overrides, Some(&denim()));
        assert_eq!(on_denim.value(Field::RowSpacing), json!(0.3));
        assert_eq!(on_denim.value(Field::Expand), json!(0.2));
        let reset = apply_fabric(OpKind::Tatami, typed, &[], Some(&denim()));
        assert_eq!(reset.value(Field::RowSpacing), json!(0.4));
    }

    #[test]
    fn c103_overrides_and_the_link_round_trip_and_damage_reads_as_default() {
        let mut map = Map::new();
        write_overrides(&mut map, &[Field::RowSpacing, Field::Expand]);
        map.insert(
            KEY_FABRIC_OVERRIDES.to_owned(),
            json!(["row_spacing_mm", "angle_deg", 7, "expand_mm"]),
        );
        assert_eq!(
            read_overrides(OpKind::Tatami, &map),
            [Field::RowSpacing, Field::Expand]
        );
        write_overrides(&mut map, &[]);
        assert!(map.is_empty());
        for b in FABRIC_BUILTINS {
            let link = PageFabric::new(b.id, b.name, 0, b.values);
            assert_eq!(PageFabric::read(&link.to_value()), Some((link, 0)));
        }
        let mut stored = PageFabric::new("knit", "Knit (T-shirt)", 0, KNIT.values).to_value();
        stored["values"]["fill_density_mm"] = json!(0);
        let (read, damaged) = PageFabric::read(&stored).unwrap();
        assert_eq!((read.values.fill_density, damaged), (CentiMm(40), 1));
        assert_eq!(PageFabric::read(&json!({ "name": "x" })), None);
    }

    #[test]
    fn c99_the_output_line_names_the_stabiliser_and_the_topping() {
        let line = |id: &str| {
            let f = builtin_fabric(id).unwrap();
            fabric_line(&PageFabric::new(&f.id, &f.name, 0, f.values))
        };
        assert_eq!(line("knit"), "Fabric: Knit (T-shirt). Cut-away stabiliser.");
        assert_eq!(
            line("towel"),
            "Fabric: Towel (terry). Tear-away stabiliser, topping."
        );
        assert_eq!(line("felt"), "Fabric: Felt. No stabiliser.");
        let long = PageFabric::new("x", &"W".repeat(60), 0, KNIT.values);
        let text = fabric_line(&long);
        assert_eq!(text.chars().count(), 70);
        assert!(text.contains('…'));
    }
}
