//! The named points of a machine profile record: where the maker keeps a find-again place of
//! the machine, in machine millimetres (`specs/3q0n` slice 4c, S4c-C13, ADR sznq decision 6).

use serde::{Deserialize, Serialize};

/// At most this many points in a profile.
pub const MAX_POINTS: usize = 100;
/// At most this many characters in a point's name.
pub const MAX_NAME_CHARS: usize = 64;

/// A machine coordinate in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MachineMm(pub f64);

/// One point: a name and a machine position, Z when the point has one (a mill).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferencePoint {
    /// The maker's name, 1 to 64 characters.
    pub name: String,
    /// Machine X.
    pub x: MachineMm,
    /// Machine Y.
    pub y: MachineMm,
    /// Machine Z, when the point has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<MachineMm>,
}

/// Why a point is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PointError {
    /// The name is empty or longer than 64 characters.
    #[error("A name has 1 to 64 characters.")]
    Name,
    /// A coordinate is not a number.
    #[error("A position is not a number.")]
    Position,
    /// The list is full.
    #[error("100 points at most.")]
    Full,
    /// No point has this index.
    #[error("No such point.")]
    Missing,
}

/// The points of one profile, in the order the maker made them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReferencePoints(Vec<ReferencePoint>);

fn check(point: &ReferencePoint) -> Result<(), PointError> {
    let length = point.name.chars().count();
    if length == 0 || length > MAX_NAME_CHARS || point.name.chars().any(char::is_control) {
        return Err(PointError::Name);
    }
    let finite =
        point.x.0.is_finite() && point.y.0.is_finite() && point.z.is_none_or(|z| z.0.is_finite());
    if finite {
        Ok(())
    } else {
        Err(PointError::Position)
    }
}

impl ReferencePoints {
    /// No point.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The points.
    #[must_use]
    pub fn all(&self) -> &[ReferencePoint] {
        &self.0
    }

    /// Reads a record's list: more than [`MAX_POINTS`], a bad name or a position that is not a
    /// number makes the record damaged (`None`).
    #[must_use]
    pub fn read(points: Vec<ReferencePoint>) -> Option<Self> {
        (points.len() <= MAX_POINTS && points.iter().all(|p| check(p).is_ok()))
            .then_some(Self(points))
    }

    /// Adds a point at the end.
    ///
    /// # Errors
    /// [`PointError`] for a bad point or a full list.
    pub fn add(&mut self, point: ReferencePoint) -> Result<(), PointError> {
        check(&point)?;
        if self.0.len() >= MAX_POINTS {
            return Err(PointError::Full);
        }
        self.0.push(point);
        Ok(())
    }

    /// Renames the point at `index`.
    ///
    /// # Errors
    /// [`PointError`] for a bad name or an index that is not there.
    pub fn rename(&mut self, index: usize, name: &str) -> Result<(), PointError> {
        let point = self.0.get_mut(index).ok_or(PointError::Missing)?;
        let renamed = ReferencePoint {
            name: name.to_owned(),
            ..point.clone()
        };
        check(&renamed)?;
        *point = renamed;
        Ok(())
    }

    /// Removes the point at `index`.
    ///
    /// # Errors
    /// [`PointError::Missing`] for an index that is not there.
    pub fn remove(&mut self, index: usize) -> Result<(), PointError> {
        if index >= self.0.len() {
            return Err(PointError::Missing);
        }
        self.0.remove(index);
        Ok(())
    }

    /// Replaces the position of the point at `index` (Set from here).
    ///
    /// # Errors
    /// [`PointError`] for a position that is not a number or an index that is not there.
    pub fn reposition(
        &mut self,
        index: usize,
        (x, y, z): (MachineMm, MachineMm, Option<MachineMm>),
    ) -> Result<(), PointError> {
        let point = self.0.get_mut(index).ok_or(PointError::Missing)?;
        let moved = ReferencePoint {
            x,
            y,
            z,
            ..point.clone()
        };
        check(&moved)?;
        *point = moved;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(name: &str, z: Option<f64>) -> ReferencePoint {
        ReferencePoint {
            name: name.to_owned(),
            x: MachineMm(-10.0),
            y: MachineMm(-20.5),
            z: z.map(MachineMm),
        }
    }

    #[test]
    fn s4c_c13_add_rename_reposition_and_remove_keep_the_order() {
        let mut list = ReferencePoints::default();
        list.add(point("Sensor", Some(-3.0))).unwrap();
        list.add(point("Corner", None)).unwrap();
        list.rename(0, "Tool sensor").unwrap();
        list.reposition(1, (MachineMm(1.0), MachineMm(2.0), Some(MachineMm(3.0))))
            .unwrap();
        assert_eq!(list.all()[0].name, "Tool sensor");
        assert_eq!(list.all()[1].z, Some(MachineMm(3.0)));
        list.remove(0).unwrap();
        assert_eq!(list.all().len(), 1);
        assert_eq!(list.all()[0].name, "Corner");
    }

    #[test]
    fn s4c_c13_names_and_positions_are_checked_and_the_list_holds_100() {
        let mut list = ReferencePoints::default();
        assert_eq!(list.add(point("", None)), Err(PointError::Name));
        assert_eq!(
            list.add(point(&"x".repeat(65), None)),
            Err(PointError::Name)
        );
        assert!(list.add(point(&"x".repeat(64), None)).is_ok());
        let mut nan = point("n", None);
        nan.x = MachineMm(f64::NAN);
        assert_eq!(list.add(nan), Err(PointError::Position));
        for _ in 1..MAX_POINTS {
            list.add(point("p", None)).unwrap();
        }
        assert_eq!(list.add(point("p", None)), Err(PointError::Full));
        assert_eq!(list.rename(100, "a"), Err(PointError::Missing));
        assert_eq!(list.rename(0, ""), Err(PointError::Name));
        assert!(ReferencePoints::read(vec![point("a", None); MAX_POINTS + 1]).is_none());
        assert!(ReferencePoints::read(vec![point("", None)]).is_none());
    }
}
