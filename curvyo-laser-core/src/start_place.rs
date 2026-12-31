//! The Start register in full and the stored point it may name (`specs/0140-laser-positioning`
//! criteria 11, 12, 15; `adrs.md` P3, P4): the plain string of the four old values, the object
//! `{"start", "anchor", "point"}` for Stored point or any start with an anchor, the point link
//! with its fingerprint, and the conversion of a profile point to the job file's coordinates.

use curvyo_document_core::BoxAnchor;
use curvyo_geometry_core::um_of_mm;
use curvyo_library_core::{MachineMm, ReferencePoints};
use serde_json::{Map, Value, json};

use crate::job_input::PointUm;
use crate::output_settings::{Start, USER_ORIGIN_LIMIT_UM};
use crate::page_points::{PagePoints, checked_name};

/// Which list a stored point is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointList {
    /// The machine profile record's list, in machine millimetres.
    Profile,
    /// The page's own list, in the job file's coordinates.
    Page,
}

impl PointList {
    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Page => "page",
        }
    }
}

/// The link of Start to a stored point: its list, name and position rounded to whole µm (machine
/// µm for a profile point, work µm for a page point). A fingerprint, not an index (`adrs.md` P4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointLink {
    /// The list the point is in.
    pub list: PointList,
    /// The point's name when it was picked.
    pub name: String,
    /// The point's position in whole µm.
    pub at: PointUm,
}

/// What a stored point is, once looked up (`adrs.md` P4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartPoint {
    /// Start names no point.
    #[default]
    None,
    /// The point, in the job file's (work) coordinates.
    At(PointUm),
    /// The named point is gone from its list (block "Point missing").
    Missing,
}

/// The Start register as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartRegister {
    /// The start value.
    pub start: Start,
    /// The pressed anchor, `None` keeps each value's own behaviour.
    pub anchor: Option<BoxAnchor>,
    /// The linked point, for Stored point.
    pub point: Option<PointLink>,
}

impl StartRegister {
    /// A start without anchor or point.
    #[must_use]
    pub const fn plain(start: Start) -> Self {
        Self {
            start,
            anchor: None,
            point: None,
        }
    }

    /// The register's value: the plain spelling while nothing else is stored (old files stay
    /// byte-identical), else the object.
    #[must_use]
    pub fn value(&self) -> Value {
        if self.anchor.is_none() && self.point.is_none() && self.start != Start::StoredPoint {
            return Value::from(self.start.as_str());
        }
        let mut object = Map::new();
        object.insert("start".to_owned(), Value::from(self.start.as_str()));
        if let Some(anchor) = self.anchor {
            object.insert("anchor".to_owned(), Value::from(anchor.key()));
        }
        if let Some(link) = &self.point {
            object.insert(
                "point".to_owned(),
                json!({ "list": link.list.key(), "name": link.name, "at_um": [link.at.x, link.at.y] }),
            );
        }
        Value::Object(object)
    }

    /// Reads a stored register; `None` when it is none this build reads (a damaged Start).
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        match value {
            Value::String(text) => Start::parse(text)
                .filter(|start| *start != Start::StoredPoint)
                .map(Self::plain),
            Value::Object(object) => {
                let start = Start::parse(object.get("start")?.as_str()?)?;
                let anchor = match object.get("anchor") {
                    None => None,
                    Some(value) => Some(BoxAnchor::from_key(value.as_str()?)?),
                };
                let point = match object.get("point") {
                    None => None,
                    Some(value) => Some(link_of(value)?),
                };
                if start == Start::StoredPoint && point.is_none() {
                    return None;
                }
                Some(Self {
                    start,
                    anchor,
                    point,
                })
            }
            _ => None,
        }
    }
}

fn link_of(value: &Value) -> Option<PointLink> {
    let object = value.as_object()?;
    let list = match object.get("list")?.as_str()? {
        "profile" => PointList::Profile,
        "page" => PointList::Page,
        _ => return None,
    };
    let name = checked_name(object.get("name")?.as_str()?).ok()?;
    let [x, y] = object.get("at_um")?.as_array()?.as_slice() else {
        return None;
    };
    let (x, y) = (x.as_i64()?, y.as_i64()?);
    let limit = USER_ORIGIN_LIMIT_UM.unsigned_abs();
    (x.unsigned_abs() <= limit && y.unsigned_abs() <= limit).then_some(PointLink {
        list,
        name,
        at: PointUm::new(x, y),
    })
}

/// The job file's coordinates of a profile point at machine `(x, y)` under the work offset
/// `wco` of the controller: `job = machine - WCO` (`adrs.md` P3), rounded to whole µm.
#[must_use]
pub fn work_point_of(x: MachineMm, y: MachineMm, wco: PointUm) -> PointUm {
    PointUm::new(um_of_mm(x.0) - wco.x, um_of_mm(y.0) - wco.y)
}

/// The notice under the point pick for a profile point without a reported work offset (`LP20a`).
pub const WORK_OFFSET_UNKNOWN_NOTICE: &str = "Work offset unknown, taken as 0.";

/// The notice that goes with a pick from `list` while the controller's work offset is `known`:
/// only a profile point is converted by it (`adrs.md` P3), so only it can be taken as 0.
#[must_use]
pub const fn work_offset_notice(list: PointList, known: bool) -> Option<&'static str> {
    match (list, known) {
        (PointList::Profile, false) => Some(WORK_OFFSET_UNKNOWN_NOTICE),
        _ => None,
    }
}

/// The link for profile point `index` of `points`, `None` when there is none.
#[must_use]
pub fn profile_link(points: &ReferencePoints, index: usize) -> Option<PointLink> {
    let p = points.all().get(index)?;
    Some(PointLink {
        list: PointList::Profile,
        name: p.name.clone(),
        at: PointUm::new(um_of_mm(p.x.0), um_of_mm(p.y.0)),
    })
}

/// The link for page point `index` of `points`, `None` when there is none.
#[must_use]
pub fn page_link(points: &PagePoints, index: usize) -> Option<PointLink> {
    let p = points.all().get(index)?;
    Some(PointLink {
        list: PointList::Page,
        name: p.name.clone(),
        at: p.at,
    })
}

/// Looks `link` up: the first point of its list with its name and its position in whole µm. A
/// profile point is converted with `wco` (taken as 0 by the caller when none was reported).
#[must_use]
pub fn resolve(
    link: &PointLink,
    page: &PagePoints,
    profile: &ReferencePoints,
    wco: PointUm,
) -> StartPoint {
    match link.list {
        PointList::Page => page
            .all()
            .iter()
            .find(|p| p.name == link.name && p.at == link.at)
            .map_or(StartPoint::Missing, |p| StartPoint::At(p.at)),
        PointList::Profile => profile
            .all()
            .iter()
            .find(|p| {
                p.name == link.name && PointUm::new(um_of_mm(p.x.0), um_of_mm(p.y.0)) == link.at
            })
            .map_or(StartPoint::Missing, |p| {
                StartPoint::At(work_point_of(p.x, p.y, wco))
            }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curvyo_library_core::{MachineMm, ReferencePoint};

    fn link(list: PointList, name: &str, x: i64, y: i64) -> PointLink {
        PointLink {
            list,
            name: name.to_owned(),
            at: PointUm::new(x, y),
        }
    }

    #[test]
    fn the_four_old_values_stay_the_plain_string() {
        for start in [
            Start::MachineOrigin,
            Start::HeadPosition,
            Start::HomeThenOrigin,
            Start::UserOrigin,
        ] {
            let register = StartRegister::plain(start);
            assert_eq!(register.value(), json!(start.as_str()));
            assert_eq!(StartRegister::read(&register.value()), Some(register));
        }
    }

    #[test]
    fn an_anchor_or_a_point_writes_the_object_and_reads_back() {
        let anchored = StartRegister {
            start: Start::UserOrigin,
            anchor: Some(BoxAnchor::BottomLeft),
            point: None,
        };
        assert_eq!(
            anchored.value(),
            json!({ "start": "user_origin", "anchor": "bottom_left" })
        );
        let stored = StartRegister {
            start: Start::StoredPoint,
            anchor: None,
            point: Some(link(PointList::Page, "Jig", 1_000, -2_000)),
        };
        assert_eq!(
            stored.value(),
            json!({ "start": "stored_point",
                    "point": { "list": "page", "name": "Jig", "at_um": [1_000, -2_000] } })
        );
        for register in [anchored, stored] {
            assert_eq!(StartRegister::read(&register.value()), Some(register));
        }
    }

    #[test]
    fn what_this_build_cannot_read_is_a_damaged_start() {
        let point = |list: &str, name: &str, at: Value| json!({ "start": "stored_point", "point": { "list": list, "name": name, "at_um": at } });
        for bad in [
            json!("stored_point"),
            json!({ "start": "stored_point" }),
            json!({ "start": "middle" }),
            json!({ "start": "user_origin", "anchor": "up" }),
            json!({ "start": "user_origin", "anchor": 3 }),
            point("sky", "a", json!([0, 0])),
            point("page", "", json!([0, 0])),
            point("page", "a", json!([0.5, 0])),
            point("page", "a", json!([99_999_999, 0])),
            json!(3),
            json!(null),
        ] {
            assert_eq!(StartRegister::read(&bad), None, "{bad}");
        }
    }

    #[test]
    fn a_link_finds_the_first_point_with_its_name_and_position() {
        let page = PagePoints::default()
            .added("Jig", PointUm::new(1_000, 2_000))
            .unwrap()
            .added("Jig", PointUm::new(1_000, 2_000))
            .unwrap();
        let none = ReferencePoints::default();
        let wco = PointUm::new(0, 0);
        let jig = link(PointList::Page, "Jig", 1_000, 2_000);
        assert_eq!(
            resolve(&jig, &page, &none, wco),
            StartPoint::At(PointUm::new(1_000, 2_000))
        );
        for gone in [
            link(PointList::Page, "Jig", 1_001, 2_000),
            link(PointList::Page, "Other", 1_000, 2_000),
            link(PointList::Profile, "Jig", 1_000, 2_000),
        ] {
            assert_eq!(resolve(&gone, &page, &none, wco), StartPoint::Missing);
        }
    }

    #[test]
    fn a_profile_point_is_the_machine_position_minus_the_work_offset() {
        let mut profile = ReferencePoints::default();
        profile
            .add(ReferencePoint {
                name: "Sensor".to_owned(),
                x: MachineMm(100.0),
                y: MachineMm(50.2504),
                z: None,
            })
            .unwrap();
        let fingerprint = profile_link(&profile, 0).unwrap();
        assert_eq!(fingerprint.at, PointUm::new(100_000, 50_250));
        let page = PagePoints::default();
        assert_eq!(
            resolve(&fingerprint, &page, &profile, PointUm::new(30_000, -10_000)),
            StartPoint::At(PointUm::new(70_000, 60_250))
        );
        assert_eq!(
            resolve(&fingerprint, &page, &profile, PointUm::new(0, 0)),
            StartPoint::At(PointUm::new(100_000, 50_250)),
            "no reported offset reads as 0"
        );
        assert_eq!(profile_link(&profile, 1), None);
    }
}
