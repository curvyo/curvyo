//! The Jog tab's points list (`specs/3q0n` slice 4c, UX 7): what the controller reported for the
//! rows, the locks, the own points of the profile record, and the legs of Go to and Lower Z. The
//! I/O is the app's; every rule is `curvyo-connector-core`'s (`go_legs`, `check_path`).

use std::collections::BTreeMap;

use curvyo_connector_core::{
    Feed, GoTarget, Head, Leg, Millimetres, PointKey, PointsTable, SettingKey, SettingLock,
    SettingsTable, TravelBox, check_path, go_legs, lower_legs,
};
use curvyo_laser_core::LibraryWrite;
use curvyo_library_core::{MachineMm, ReferencePoint, ReferencePoints};
use serde::{Deserialize, Serialize};

use super::Session;
use super::enabling::Link;
use super::locks::{LockInfo, glyph_words};
use crate::session::machines::Family;
use crate::session::output::{PointList, eye_key};
use curvyo_laser_core::job::{PointUm, um_of_mm};

/// The words of a Go to that cannot start because the profile has no Change height.
const NO_CHANGE_HEIGHT: &str = "Set a Change height first";

/// What a read or write of the points left, per profile.
#[derive(Debug, Clone, Default)]
pub struct PointsModel {
    table: Option<(PointsTable, i64)>,
    locks: BTreeMap<String, LockInfo>,
}

/// What the app brings back: `{"kind":"read",..}` or `{"kind":"written",..}`.
#[derive(Deserialize)]
struct Answer {
    kind: String,
    #[serde(default)]
    points: PointsTable,
    #[serde(default)]
    locks: Vec<SettingLock>,
}

/// The head's facts at the press, from the last status.
#[derive(Debug, Default, Deserialize)]
pub(super) struct Head3 {
    #[serde(default)]
    pub(super) at: Option<[f64; 3]>,
    #[serde(default)]
    pub(super) homed: bool,
}

#[derive(Deserialize)]
struct Request {
    row: Option<String>,
    own: Option<usize>,
    #[serde(default)]
    lower: bool,
}

/// One row as the list draws it.
#[derive(Debug, Serialize)]
struct Row {
    key: &'static str,
    group: &'static str,
    name: String,
    /// X, Y and Z in machine mm; an axis the controller did not print is `null`.
    coords: [Option<f64>; 3],
    /// The controller answered the row.
    answered: bool,
    active: bool,
    /// A work zero that is zero on every axis and not active: the list folds it.
    unset: bool,
    /// The lock words of a locked row, `null` when open.
    lock: Option<String>,
}

#[derive(Debug, Serialize)]
struct OwnRow {
    index: usize,
    name: String,
    coords: [Option<f64>; 3],
    /// The eye is on: the point's cross is drawn on the laser page (`specs/0140` LP14).
    shown: bool,
}

#[derive(Debug, Serialize)]
#[allow(clippy::struct_excessive_bools)] // independent facts the panel reads one by one
struct View {
    available: bool,
    /// Z is shown: a mill, or a laser with a motorised Z.
    z: bool,
    /// A mill: Go to raises Z first and Lower Z is offered.
    mill: bool,
    read: bool,
    read_at_ms: Option<i64>,
    /// `$22=0` in the last read: the note "Homing is off".
    homing_off: bool,
    /// `$22=1` and the machine not homed: Go to and the stored positions say "Home first".
    home_first: bool,
    /// The lock words of the active system, `null` when open.
    active_lock: Option<String>,
    rows: Vec<Row>,
    own: Vec<OwnRow>,
    own_full: bool,
    /// A cause that greys every Go to of this machine.
    go_cause: Option<&'static str>,
}

#[derive(Debug, Serialize)]
struct GoAnswer {
    legs: Option<Vec<Leg>>,
    /// The first leg only raises Z: the row says "Going to · Z up".
    z_up: bool,
    error: Option<String>,
}

fn name_of(key: PointKey) -> String {
    match key {
        PointKey::G28 => "Park position".to_owned(),
        PointKey::G30 => "Second position".to_owned(),
        PointKey::G92 => "Temporary offset".to_owned(),
        other => format!("Work zero {}", other.system().unwrap_or(0)),
    }
}

fn group_of(key: PointKey) -> &'static str {
    match key {
        PointKey::G28 | PointKey::G30 => "stored",
        PointKey::G92 => "temp",
        _ => "zero",
    }
}

fn mm(v: f64) -> Millimetres {
    Millimetres(v)
}

impl Session {
    /// The points the controller last answered for profile `id`; empty before a read.
    pub(super) fn points_table_of(&self, id: &str) -> PointsTable {
        self.machine_pane
            .points
            .get(id)
            .and_then(|m| m.table.as_ref())
            .map(|(t, _)| t.clone())
            .unwrap_or_default()
    }

    fn points_family(&self, id: &str) -> Option<(Family, bool)> {
        match self.family_of_record(id)? {
            Family::Laser => {
                let p = self.manufacturing.machine.profiles.find(id)?;
                Some((Family::Laser, p.values.motorised_z))
            }
            Family::Cnc => {
                self.cnc_profile(id)?;
                Some((Family::Cnc, true))
            }
            Family::Plotter | Family::Embroidery => None,
        }
    }

    pub(in crate::session) fn own_points(&self, id: &str) -> Option<ReferencePoints> {
        if let Some(record) = self.manufacturing.cnc.find(id) {
            return Some(record.points.clone());
        }
        Some(self.manufacturing.machine.profiles.find(id)?.points.clone())
    }

    /// Stores the own points in the profile record: a plain library write, no history step.
    pub(in crate::session) fn store_points(
        &mut self,
        id: &str,
        points: ReferencePoints,
        now_ms: i64,
    ) -> bool {
        if let Some(mut record) = self.manufacturing.cnc.find(id).cloned() {
            if record.points == points {
                return false;
            }
            record.points = points;
            record.modified = now_ms;
            let text = crate::session::cnc::write_record(&record);
            self.manufacturing.cnc.put(record);
            self.manufacturing.machine.queue(LibraryWrite::Write {
                id: id.to_owned(),
                text,
            });
            return true;
        }
        let machine = &mut self.manufacturing.machine;
        match machine.profiles.set_points(id, points, now_ms) {
            Some(write) => {
                machine.push_library_write(write);
                true
            }
            None => false,
        }
    }

    /// Takes the app's answer of a read or a write: the table, and on a read the locks.
    pub fn machine_points_take(&mut self, id: &str, answer: &str, now_ms: i64) -> bool {
        let Ok(answer) = serde_json::from_str::<Answer>(answer) else {
            return false;
        };
        let model = self.machine_pane.points.entry(id.to_owned()).or_default();
        match answer.kind.as_str() {
            "read" => {
                model.locks = answer
                    .locks
                    .into_iter()
                    .map(|l| (l.key.to_string(), LockInfo { by: l.by, at: l.at }))
                    .collect();
                model.table = Some((answer.points, now_ms));
            }
            // A write that answered with a table (a refused line still reads the points).
            "written" if answer.points != PointsTable::default() => {
                model.table = Some((answer.points, now_ms));
            }
            "written" => {}
            _ => return false,
        }
        true
    }

    /// The points list of profile `id` as JSON; `link` is as the Settings tab's plus `homed`.
    /// A member and a plotter or embroidery machine get `{"available":false}`.
    #[must_use]
    pub fn machine_points_view_json(&self, id: &str, link: &str, homed: bool) -> String {
        let link: Link = serde_json::from_str(link).unwrap_or_default();
        let facts = self.points_family(id);
        let (Some((family, z)), true) = (facts, link.owner) else {
            return serde_json::json!({"available": false}).to_string();
        };
        let model = self.machine_pane.points.get(id);
        let table = model.and_then(|m| m.table.as_ref());
        let locked = |name: &str| model.and_then(|m| m.locks.get(name)).map(glyph_words);
        let mut rows = Vec::new();
        for key in PointKey::ALL
            .iter()
            .copied()
            .filter(|k| group_of(*k) != "stored")
        {
            let values = table.and_then(|(t, _)| t.offsets.get(&key));
            let coords = values.map_or([None; 3], |v| v.map(|m| m.map(|m| m.0)));
            let active = table.is_some_and(|(t, _)| t.active == Some(key));
            let zero =
                values.is_some_and(|v| v.iter().all(|c| c.is_some_and(|c| c.0.abs() < 5e-4)));
            if key == PointKey::G92 && (values.is_none() || zero) {
                continue;
            }
            rows.push(Row {
                key: key.name(),
                group: group_of(key),
                name: name_of(key),
                coords,
                answered: values.is_some_and(|v| v.iter().all(Option::is_some)),
                active,
                unset: group_of(key) == "zero" && zero && !active,
                lock: locked(key.name()),
            });
        }
        for key in [PointKey::G28, PointKey::G30] {
            let values = table.and_then(|(t, _)| t.offsets.get(&key));
            rows.push(Row {
                key: key.name(),
                group: "stored",
                name: name_of(key),
                coords: values.map_or([None; 3], |v| v.map(|m| m.map(|m| m.0))),
                answered: values.is_some_and(|v| v.iter().all(Option::is_some)),
                active: false,
                unset: false,
                lock: locked(key.name()),
            });
        }
        let own = self.own_points(id).unwrap_or_default();
        let homing = table.and_then(|(t, _)| t.homing);
        let view = View {
            available: true,
            z,
            mill: family == Family::Cnc,
            read: table.is_some(),
            read_at_ms: table.map(|(_, at)| *at),
            homing_off: homing == Some(false),
            home_first: homing == Some(true) && !homed,
            active_lock: locked("active-system"),
            rows,
            own: own
                .all()
                .iter()
                .enumerate()
                .map(|(index, p)| OwnRow {
                    index,
                    name: p.name.clone(),
                    coords: [Some(p.x.0), Some(p.y.0), p.z.map(|z| z.0)],
                    shown: self.output.shown_points.contains(&eye_key(
                        PointList::Profile(id.to_owned()),
                        &p.name,
                        PointUm::new(um_of_mm(p.x.0), um_of_mm(p.y.0)),
                    )),
                })
                .collect(),
            own_full: own.all().len() >= curvyo_library_core::MAX_POINTS,
            go_cause: (family == Family::Cnc && self.change_height_of(id).is_none())
                .then_some(NO_CHANGE_HEIGHT),
        };
        serde_json::to_string(&view).unwrap_or_else(|_| "null".to_owned())
    }

    /// The CNC profile's Change height in work mm, `None` when it is not above 0.
    fn change_height_of(&self, id: &str) -> Option<f64> {
        let h = self.cnc_profile(id)?.values.change.change_height.as_mm();
        (h > 0.0).then_some(h)
    }

    /// The machine's travel from the controller's read `$130` to `$132` of profile `id`: GRBL's
    /// negative space `[-size, 0]` (the homing direction does not move it unless the build forces
    /// positive space, which no setting reports), each axis from `fallback` while its number
    /// was not read.
    pub(in crate::session) fn read_travel(
        &self,
        id: &str,
        fallback: curvyo_cnc_core::MachineTravel,
    ) -> curvyo_cnc_core::MachineTravel {
        let Some(table) = self
            .machine_pane
            .models
            .get(id)
            .and_then(|m| m.read.as_ref())
            .map(|r| &r.table)
        else {
            return fallback;
        };
        let size = |n: u16, axis: usize| {
            table
                .get(&SettingKey::of(n))
                .and_then(|t| t.to_string().trim().parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(-fallback.min[axis])
        };
        curvyo_cnc_core::MachineTravel::sized([size(130, 0), size(131, 1), size(132, 2)])
    }

    pub(super) fn points_rates(&self, id: &str) -> ([Option<Feed>; 3], Option<TravelBox>) {
        let table: SettingsTable = self
            .machine_pane
            .models
            .get(id)
            .and_then(|m| m.read.as_ref())
            .map(|r| r.table.clone())
            .unwrap_or_default();
        let number = |n: u16| {
            table
                .get(&SettingKey::of(n))
                .and_then(|t| t.to_string().trim().parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
        };
        let rates = [110, 111, 112].map(|n| number(n).map(Feed));
        let travel = number(130).zip(number(131)).map(|(x, y)| {
            let within = TravelBox::new([x, y], [false, false]);
            number(132).map_or(within, |z| within.with_z(z))
        });
        (rates, travel)
    }

    /// The legs of Go to (`request` `{"row":"G55"}` or `{"own":2}`, with `"lower":true` for
    /// Lower Z) from the head at `head` (`{"at":[x,y,z],"homed":bool}`): `{"legs":[..],"z_up"}`
    /// or `{"error"}`. Nothing is sent for an error (S4c-C7, C10).
    #[must_use]
    pub fn machine_points_go_json(&self, id: &str, request: &str, head: &str) -> String {
        let answer = self.go_answer(id, request, head);
        serde_json::to_string(&answer).unwrap_or_else(|_| "null".to_owned())
    }

    fn go_answer(&self, id: &str, request: &str, head: &str) -> GoAnswer {
        let refuse = |text: &str| GoAnswer {
            legs: None,
            z_up: false,
            error: Some(text.to_owned()),
        };
        let (Ok(request), Ok(head)) = (
            serde_json::from_str::<Request>(request),
            serde_json::from_str::<Head3>(head),
        ) else {
            return refuse("Not a Go to");
        };
        let Some((family, _)) = self.points_family(id) else {
            return refuse("Not a machine with points");
        };
        let Some(at) = head.at else {
            return refuse("The head's position is not known yet");
        };
        let model = self.machine_pane.points.get(id);
        let points = model
            .and_then(|m| m.table.as_ref())
            .map(|(t, _)| t.clone())
            .unwrap_or_default();
        let target = match (request.row.as_deref(), request.own) {
            (Some(row), None) => match row.parse::<PointKey>() {
                Ok(key) => GoTarget::Row(key),
                Err(_) => return refuse("Not a row"),
            },
            (None, Some(index)) => match self
                .own_points(id)
                .and_then(|p| p.all().get(index).cloned())
            {
                Some(p) => GoTarget::Own {
                    x: mm(p.x.0),
                    y: mm(p.y.0),
                    z: (family == Family::Cnc)
                        .then_some(p.z)
                        .flatten()
                        .map(|z| mm(z.0)),
                },
                None => return refuse("No such point"),
            },
            _ => return refuse("Not a Go to"),
        };
        let (rates, travel) = self.points_rates(id);
        let head_kind = match family {
            Family::Cnc => match self.change_height_of(id) {
                Some(h) => Head::Mill {
                    raise_to: mm(h),
                    top: Some(mm(0.0)),
                },
                // The second step needs no Change height: it only lowers Z.
                None if request.lower => Head::Mill {
                    raise_to: mm(0.0),
                    top: Some(mm(0.0)),
                },
                None => return refuse(NO_CHANGE_HEIGHT),
            },
            _ => Head::Laser,
        };
        let legs = if request.lower {
            lower_legs(target, &points, at, head_kind, rates)
        } else {
            go_legs(target, &points, at, head_kind, rates)
        };
        let legs = match legs {
            Ok(legs) => legs,
            Err(e) => return refuse(&e.to_string()),
        };
        let homing_on = points.homing;
        if let Err(e) = check_path(&legs, at, travel.as_ref(), head.homed, homing_on) {
            return refuse(&e.to_string());
        }
        GoAnswer {
            z_up: legs.len() == 2 && legs[0].x.is_none() && legs[0].z.is_some(),
            legs: Some(legs),
            error: None,
        }
    }

    /// Adds an own point `{"name","x","y","z"?}`: `{}` or `{"error"}`.
    pub fn machine_points_own_add(&mut self, id: &str, point: &str, now_ms: i64) -> String {
        #[derive(Deserialize)]
        struct New {
            name: String,
            x: f64,
            y: f64,
            #[serde(default)]
            z: Option<f64>,
        }
        let Ok(new) = serde_json::from_str::<New>(point) else {
            return error_json("Not a point");
        };
        let Some(mut list) = self.own_points(id) else {
            return error_json("Not a machine with points");
        };
        let point = ReferencePoint {
            name: new.name,
            x: MachineMm(new.x),
            y: MachineMm(new.y),
            z: new.z.map(MachineMm),
        };
        match list.add(point) {
            Ok(()) => self.finish_own(id, list, now_ms),
            Err(e) => error_json(&e.to_string()),
        }
    }

    /// Renames own point `index`: `{}` or `{"error"}`.
    pub fn machine_points_own_rename(
        &mut self,
        id: &str,
        index: usize,
        name: &str,
        now_ms: i64,
    ) -> String {
        let Some(mut list) = self.own_points(id) else {
            return error_json("Not a machine with points");
        };
        match list.rename(index, name) {
            Ok(()) => self.finish_own(id, list, now_ms),
            Err(e) => error_json(&e.to_string()),
        }
    }

    /// Set from here on own point `index`: its position becomes `{"x","y","z"?}`.
    pub fn machine_points_own_move(
        &mut self,
        id: &str,
        index: usize,
        at: &str,
        now_ms: i64,
    ) -> String {
        #[derive(Deserialize)]
        struct At {
            x: f64,
            y: f64,
            #[serde(default)]
            z: Option<f64>,
        }
        let Ok(at) = serde_json::from_str::<At>(at) else {
            return error_json("Not a position");
        };
        let Some(mut list) = self.own_points(id) else {
            return error_json("Not a machine with points");
        };
        match list.reposition(
            index,
            (MachineMm(at.x), MachineMm(at.y), at.z.map(MachineMm)),
        ) {
            Ok(()) => self.finish_own(id, list, now_ms),
            Err(e) => error_json(&e.to_string()),
        }
    }

    /// Deletes own point `index`: nothing is sent to the controller (S4c-C13).
    pub fn machine_points_own_delete(&mut self, id: &str, index: usize, now_ms: i64) -> String {
        let Some(mut list) = self.own_points(id) else {
            return error_json("Not a machine with points");
        };
        match list.remove(index) {
            Ok(()) => self.finish_own(id, list, now_ms),
            Err(e) => error_json(&e.to_string()),
        }
    }

    fn finish_own(&mut self, id: &str, list: ReferencePoints, now_ms: i64) -> String {
        if self.store_points(id, list, now_ms) {
            "{}".to_owned()
        } else {
            error_json("A built-in machine keeps no points")
        }
    }
}

fn error_json(text: &str) -> String {
    serde_json::json!({"error": text}).to_string()
}
