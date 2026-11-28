//! The named work areas a cutter or embroidery machine record offers (lead decision 2026-11-28,
//! customer revision of ADR 0098): plain rectangles with a name, the first the default, as their
//! values and as the JSON list a record or a page copy stores.

use serde_json::{Map, Value};

/// The most work areas one machine offers.
pub const MAX_WORK_AREAS: usize = 16;
/// The longest work-area name, in characters.
pub const MAX_AREA_NAME_CHARS: usize = 60;
/// The smallest side of a work area, mm.
pub const MIN_SIDE_MM: f64 = 10.0;
/// The largest side of a work area, mm.
pub const MAX_SIDE_MM: f64 = 10_000.0;

const NAME: &str = "name";
const WIDTH: &str = "width_mm";
const HEIGHT: &str = "height_mm";

/// A work area in whole tenths of a mm, 10 to 10 000 mm a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkArea {
    width_tenths: u32,
    height_tenths: u32,
}

/// `mm` in whole tenths, `None` outside 10 to 10 000 mm.
fn tenths(mm: f64) -> Option<u32> {
    (MIN_SIDE_MM..=MAX_SIDE_MM).contains(&mm).then(|| {
        // invariant: within 100 to 100 000 tenths
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let t = (mm * 10.0).round() as u32;
        t
    })
}

impl WorkArea {
    /// The work area of `width` x `height` mm, rounded to 0.1 mm, `None` outside 10 to 10 000 mm.
    #[must_use]
    pub fn from_mm(width: f64, height: f64) -> Option<Self> {
        Some(Self {
            width_tenths: tenths(width)?,
            height_tenths: tenths(height)?,
        })
    }

    /// The width in mm.
    #[must_use]
    pub fn width_mm(self) -> f64 {
        f64::from(self.width_tenths) / 10.0
    }

    /// The height in mm.
    #[must_use]
    pub fn height_mm(self) -> f64 {
        f64::from(self.height_tenths) / 10.0
    }
}

/// One work area of a machine: its name and its size.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NamedArea {
    /// "12 x 12 in mat".
    pub name: String,
    /// Its size.
    pub area: WorkArea,
}

impl NamedArea {
    /// The area `name` of `width` x `height` mm; `None` for a size out of range.
    #[must_use]
    pub fn new(name: &str, width: f64, height: f64) -> Option<Self> {
        Some(Self {
            name: name.to_owned(),
            area: WorkArea::from_mm(width, height)?,
        })
    }
}

/// Whether `name` is a work-area name: 1 to 60 characters after trimming.
#[must_use]
pub fn valid_area_name(name: &str) -> bool {
    (1..=MAX_AREA_NAME_CHARS).contains(&name.trim().chars().count())
}

/// Whether `areas` hold together: 1 to 16 areas, each with a valid name.
#[must_use]
pub fn areas_valid(areas: &[NamedArea]) -> bool {
    (1..=MAX_WORK_AREAS).contains(&areas.len()) && areas.iter().all(|a| valid_area_name(&a.name))
}

/// The stored list of `areas`: `[{"name", "width_mm", "height_mm"}]`.
#[must_use]
pub fn areas_value(areas: &[NamedArea]) -> Value {
    Value::Array(
        areas
            .iter()
            .map(|a| {
                let mut m = Map::new();
                m.insert(NAME.to_owned(), Value::from(a.name.clone()));
                m.insert(WIDTH.to_owned(), Value::from(a.area.width_mm()));
                m.insert(HEIGHT.to_owned(), Value::from(a.area.height_mm()));
                Value::Object(m)
            })
            .collect(),
    )
}

/// The areas a stored list holds; `None` when it is no list of valid areas.
#[must_use]
pub fn areas_of(value: &Value) -> Option<Vec<NamedArea>> {
    let areas = value
        .as_array()?
        .iter()
        .map(|entry| {
            let entry = entry.as_object()?;
            if entry.len() != 3 {
                return None;
            }
            let name = entry.get(NAME)?.as_str()?;
            let w = entry.get(WIDTH)?.as_f64()?;
            let h = entry.get(HEIGHT)?.as_f64()?;
            NamedArea::new(name, w, h)
        })
        .collect::<Option<Vec<_>>>()?;
    areas_valid(&areas).then_some(areas)
}

/// The name a new area gets after `areas`: "Work area `n`", the lowest n not taken.
#[must_use]
pub fn next_area_name(areas: &[NamedArea]) -> String {
    // One of the first `len + 1` numbers is always free.
    (1..=areas.len() + 1)
        .map(|n| format!("Work area {n}"))
        .find(|name| !areas.iter().any(|a| a.name == *name))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_round_trips_and_a_bad_list_reads_as_none() {
        let areas = vec![
            NamedArea::new("12 x 12 in mat", 292.1, 292.1).unwrap(),
            NamedArea::new("12 x 24 in mat", 292.1, 596.9).unwrap(),
        ];
        assert_eq!(areas_of(&areas_value(&areas)), Some(areas.clone()));
        assert_eq!(areas_of(&Value::Array(Vec::new())), None, "at least one");
        let mut big = areas_value(&areas);
        big[0][WIDTH] = Value::from(5.0);
        assert_eq!(areas_of(&big), None, "a side under 10 mm");
        let mut blank = areas_value(&areas);
        blank[1][NAME] = Value::from("  ");
        assert_eq!(areas_of(&blank), None, "an empty name");
        assert_eq!(next_area_name(&areas), "Work area 1");
        assert!(!areas_valid(&vec![areas[0].clone(); MAX_WORK_AREAS + 1]));
    }
}
