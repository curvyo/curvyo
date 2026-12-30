//! The page's own reference points, a list named and kept in the job file's work coordinates
//! (`specs/0140-laser-positioning` criterion 9, `adrs.md` P3, P4).

use curvyo_library_core::{MAX_POINT_NAME_CHARS, MAX_POINTS};
use serde_json::{Map, Value, json};

use crate::job_input::PointUm;
use crate::output_settings::{USER_ORIGIN_LIMIT_UM, register_key};

/// The register holding the page's reference points: a list of `{"name", "at_um": [x, y]}`.
pub const PAGE_POINTS_FIELD: &str = "reference_points";

/// One named point of the page, in µm of the job file's coordinates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagePoint {
    /// The maker's name, 1 to 64 characters.
    pub name: String,
    /// The position in the job file's (work) coordinates.
    pub at: PointUm,
}

/// Why a point is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PagePointError {
    /// The name is empty, longer than 64 characters or holds a control character.
    #[error("A name has 1 to 64 characters.")]
    Name,
    /// The position is beyond 10 m on an axis.
    #[error("A position is within 10 m of the origin.")]
    Position,
    /// The list is full.
    #[error("100 points at most.")]
    Full,
    /// No point has this index.
    #[error("No such point.")]
    Missing,
}

/// The name `text` stands for: trimmed, 1 to 64 characters, no control character.
///
/// # Errors
/// [`PagePointError::Name`] for anything else.
pub fn checked_name(text: &str) -> Result<String, PagePointError> {
    let name = text.trim();
    let length = name.chars().count();
    if length == 0 || length > MAX_POINT_NAME_CHARS || name.chars().any(char::is_control) {
        return Err(PagePointError::Name);
    }
    Ok(name.to_owned())
}

/// Whether `at` is within the same ±10 m a user origin may be.
fn in_range(at: PointUm) -> bool {
    at.x.unsigned_abs() <= USER_ORIGIN_LIMIT_UM.unsigned_abs()
        && at.y.unsigned_abs() <= USER_ORIGIN_LIMIT_UM.unsigned_abs()
}

/// The page's points as the maker made them; edits return the new list and never mutate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PagePoints(Vec<PagePoint>);

impl PagePoints {
    /// The points in the order they were made.
    #[must_use]
    pub fn all(&self) -> &[PagePoint] {
        &self.0
    }

    /// Whether the list is full.
    #[must_use]
    pub fn full(&self) -> bool {
        self.0.len() >= MAX_POINTS
    }

    /// Reads the register of `values`. An entry that is no `{name, at_um}` with a good name and a
    /// position in range is dropped, and so is everything past the 100th: a register another build
    /// or a hand wrote never stops the page (the list is a convenience, not the job).
    #[must_use]
    pub fn read(values: &Map<String, Value>) -> Self {
        let Some(Value::Array(items)) = values.get(&register_key(PAGE_POINTS_FIELD)) else {
            return Self::default();
        };
        Self(items.iter().filter_map(entry_of).take(MAX_POINTS).collect())
    }

    /// The register's value, `None` while the list is empty (the key is then removed, so an emptied
    /// page lists no feature).
    #[must_use]
    pub fn value(&self) -> Option<Value> {
        (!self.0.is_empty()).then(|| {
            Value::Array(
                self.0
                    .iter()
                    .map(|p| json!({ "name": p.name, "at_um": [p.at.x, p.at.y] }))
                    .collect(),
            )
        })
    }

    /// The list with `name` at `at` added at the end.
    ///
    /// # Errors
    /// [`PagePointError`] for a bad name, a position out of range or a full list.
    pub fn added(&self, name: &str, at: PointUm) -> Result<Self, PagePointError> {
        let name = checked_name(name)?;
        if !in_range(at) {
            return Err(PagePointError::Position);
        }
        if self.full() {
            return Err(PagePointError::Full);
        }
        let mut next = self.0.clone();
        next.push(PagePoint { name, at });
        Ok(Self(next))
    }

    /// The list with point `index` renamed.
    ///
    /// # Errors
    /// [`PagePointError`] for a bad name or an index that is not there.
    pub fn renamed(&self, index: usize, name: &str) -> Result<Self, PagePointError> {
        let name = checked_name(name)?;
        let mut next = self.0.clone();
        next.get_mut(index).ok_or(PagePointError::Missing)?.name = name;
        Ok(Self(next))
    }

    /// The list with point `index` moved to `at`.
    ///
    /// # Errors
    /// [`PagePointError`] for a position out of range or an index that is not there.
    pub fn moved(&self, index: usize, at: PointUm) -> Result<Self, PagePointError> {
        if !in_range(at) {
            return Err(PagePointError::Position);
        }
        let mut next = self.0.clone();
        next.get_mut(index).ok_or(PagePointError::Missing)?.at = at;
        Ok(Self(next))
    }

    /// The list without point `index`.
    ///
    /// # Errors
    /// [`PagePointError::Missing`] for an index that is not there.
    pub fn removed(&self, index: usize) -> Result<Self, PagePointError> {
        if index >= self.0.len() {
            return Err(PagePointError::Missing);
        }
        let mut next = self.0.clone();
        next.remove(index);
        Ok(Self(next))
    }
}

/// The point `item` holds, `None` when it is none this build reads.
fn entry_of(item: &Value) -> Option<PagePoint> {
    let object = item.as_object()?;
    let name = checked_name(object.get("name")?.as_str()?).ok()?;
    let [x, y] = object.get("at_um")?.as_array()?.as_slice() else {
        return None;
    };
    let at = PointUm::new(x.as_i64()?, y.as_i64()?);
    in_range(at).then_some(PagePoint { name, at })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(register: Value) -> Map<String, Value> {
        let mut map = Map::new();
        map.insert(register_key(PAGE_POINTS_FIELD), register);
        map
    }

    #[test]
    fn an_absent_register_is_an_empty_list_that_writes_no_key() {
        let points = PagePoints::read(&Map::new());
        assert_eq!(points, PagePoints::default());
        assert_eq!(points.value(), None);
    }

    #[test]
    fn a_list_reads_and_writes_back_the_same_value() {
        let register = json!([
            { "name": "Corner jig", "at_um": [10_000, 20_000] },
            { "name": "Zero", "at_um": [-5, 0] },
        ]);
        let points = PagePoints::read(&values(register.clone()));
        assert_eq!(points.all().len(), 2);
        assert_eq!(points.all()[1].at, PointUm::new(-5, 0));
        assert_eq!(points.value(), Some(register));
    }

    #[test]
    fn an_unreadable_entry_is_dropped_and_the_rest_kept() {
        let points = PagePoints::read(&values(json!([
            { "name": "ok", "at_um": [1, 2] },
            { "name": "", "at_um": [1, 2] },
            { "name": "x".repeat(65), "at_um": [1, 2] },
            { "name": "float", "at_um": [1.5, 2] },
            { "name": "far", "at_um": [10_000_001, 0] },
            { "name": "short", "at_um": [1] },
            { "name": "bell\u{7}", "at_um": [1, 2] },
            "text",
        ])));
        assert_eq!(points.all().len(), 1);
        assert_eq!(points.all()[0].name, "ok");
        assert_eq!(
            PagePoints::read(&values(json!("not a list"))),
            PagePoints::default()
        );
    }

    #[test]
    fn at_most_one_hundred_points_are_read() {
        let many: Vec<Value> = (0..120)
            .map(|n| json!({ "name": format!("P{n}"), "at_um": [n, n] }))
            .collect();
        assert_eq!(
            PagePoints::read(&values(Value::Array(many))).all().len(),
            100
        );
    }

    #[test]
    fn added_renamed_moved_and_removed_return_a_new_list() {
        let none = PagePoints::default();
        let one = none.added("  Jig ", PointUm::new(1_000, 2_000)).unwrap();
        assert_eq!(one.all()[0].name, "Jig", "the name is trimmed");
        let two = one.added("Zero", PointUm::new(0, 0)).unwrap();
        assert_eq!(two.renamed(0, "Corner").unwrap().all()[0].name, "Corner");
        assert_eq!(
            two.moved(1, PointUm::new(5, 6)).unwrap().all()[1].at,
            PointUm::new(5, 6)
        );
        assert_eq!(two.removed(0).unwrap().all()[0].name, "Zero");
        assert_eq!(two.all().len(), 2, "the original is not changed");
        assert_eq!(two.removed(0).unwrap().removed(0).unwrap().value(), None);
    }

    #[test]
    fn bad_input_is_refused_with_its_cause() {
        let list = PagePoints::default();
        assert_eq!(
            list.added("   ", PointUm::new(0, 0)),
            Err(PagePointError::Name)
        );
        assert_eq!(
            list.added(&"x".repeat(65), PointUm::new(0, 0)),
            Err(PagePointError::Name)
        );
        assert_eq!(
            list.added("far", PointUm::new(0, 10_000_001)),
            Err(PagePointError::Position)
        );
        assert_eq!(list.renamed(0, "x"), Err(PagePointError::Missing));
        assert_eq!(list.removed(0), Err(PagePointError::Missing));
        assert_eq!(
            list.moved(0, PointUm::new(0, 0)),
            Err(PagePointError::Missing)
        );
        let mut full = list;
        for n in 0..100 {
            full = full.added(&format!("P{n}"), PointUm::new(n, 0)).unwrap();
        }
        assert!(full.full());
        assert_eq!(
            full.added("one more", PointUm::new(0, 0)),
            Err(PagePointError::Full)
        );
    }
}
