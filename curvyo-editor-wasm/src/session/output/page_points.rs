//! The page's reference points in the session (`specs/0140-laser-positioning` criteria 9, 10, 13,
//! `adrs.md` P3, `ux-notes.md` LP11 to LP17): Add, Store position, Rename, Set here and Delete as
//! one history step each, the list the Output group draws, the eye, and the crosses on the canvas.

use curvyo_document_core::{
    ADD_PAGE_POINT_COMMIT_LABEL, DELETE_PAGE_POINT_COMMIT_LABEL, NodeId, Point,
    RENAME_PAGE_POINT_COMMIT_LABEL, SET_PAGE_POINT_COMMIT_LABEL, STORE_PAGE_POINT_COMMIT_LABEL,
};
use curvyo_laser_core::job::{
    Frame, PAGE_POINTS_FIELD, PagePointError, PagePoints, PointUm, Start, mm_of_um, page_link,
    read_output_settings, um_of_mm, work_point_of,
};
use serde::Serialize;

use super::super::Session;

/// The page's shorter side under this many screen px hides the crosses (LP17).
const SMALLEST_PAGE_PX: f64 = 48.0;
/// A name on the canvas is cut after this many characters (LP17).
const NAME_CHARS: usize = 24;

/// A list of points: the page's own or a machine profile record's.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::session) enum PointList {
    /// The list of laser page `NodeId`.
    Page(NodeId),
    /// The list of machine profile record `id`.
    Profile(String),
}

/// One point of a list, for the eye (session state, never saved): keyed by its list, name and
/// position in whole µm, not by its place in the list, so an undone delete or a reorder never
/// moves an eye onto another point.
pub(in crate::session) type ShownPoint = (PointList, String, (i64, i64));

/// The eye key of the point `name` at `at`.
pub(in crate::session) fn eye_key(list: PointList, name: &str, at: PointUm) -> ShownPoint {
    (list, name.to_owned(), (at.x, at.y))
}

/// One row of the page list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PagePointRowView {
    /// The name.
    pub name: String,
    /// X in mm of the job file's coordinates.
    pub x: f64,
    /// Y in mm of the job file's coordinates.
    pub y: f64,
    /// Whether the eye is on.
    pub shown: bool,
}

/// The Page points block of the Output group (LP12).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PagePointsView {
    /// The points in the order they were made.
    pub points: Vec<PagePointRowView>,
    /// Whether the list holds 100 points (Add point greys).
    pub full: bool,
    /// The user origin as the fixed first row (LP16), in mm, once one is stored.
    #[serde(rename = "userOrigin", skip_serializing_if = "Option::is_none")]
    pub user_origin: Option<[f64; 2]>,
}

/// One cross with its name in canvas CSS px.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PointMark {
    /// The cross's centre.
    pub at: (f64, f64),
    /// The point's name, cut after 24 characters.
    pub name: String,
}

fn cut_name(name: &str) -> String {
    if name.chars().count() <= NAME_CHARS {
        return name.to_owned();
    }
    let kept: String = name.chars().take(NAME_CHARS).collect();
    format!("{kept}\u{2026}")
}

impl Session {
    fn page_points_of_active(&self) -> Option<(NodeId, PagePoints)> {
        let manufacturing = self.active_manufacturing()?;
        Some((
            manufacturing.id,
            PagePoints::read(&manufacturing.process_values),
        ))
    }

    /// Writes `points` as the page's register in one step `label`, a changed list only.
    fn write_page_points(&mut self, id: NodeId, points: &PagePoints, label: &str) -> bool {
        let value = points.value();
        self.recording_unguarded(|this| {
            this.document
                .set_process_register(id, PAGE_POINTS_FIELD, value.as_ref(), label)
                .unwrap_or(false)
        })
    }

    /// [`Self::edit_page_points`] for the point `index` that stays the same point: when Start links
    /// it, the link follows in the same step (`adrs.md` P4).
    fn edit_page_point_linked(
        &mut self,
        label: &str,
        index: usize,
        edit: impl FnOnce(&PagePoints) -> Result<PagePoints, PagePointError>,
    ) -> Result<bool, PagePointError> {
        let Some((id, points)) = self.page_points_of_active() else {
            return Ok(false);
        };
        let next = edit(&points)?;
        if next == points {
            return Ok(false);
        }
        let (old, new) = (page_link(&points, index), page_link(&next, index));
        let relinked = self
            .start_register()
            .filter(|(register, _)| {
                register.start == Start::StoredPoint && old.is_some() && register.point == old
            })
            .map(|(mut register, _)| {
                register.point = new;
                register.value()
            });
        let value = next.value();
        let mut writes = vec![(PAGE_POINTS_FIELD, value.as_ref())];
        if let Some(start) = relinked.as_ref() {
            writes.push(("start", Some(start)));
        }
        Ok(self.recording_unguarded(|this| {
            this.document
                .set_process_registers(id, &writes, label)
                .unwrap_or(false)
        }))
    }

    pub(in crate::session) fn edit_page_points(
        &mut self,
        label: &str,
        edit: impl FnOnce(&PagePoints) -> Result<PagePoints, PagePointError>,
    ) -> Result<bool, PagePointError> {
        let Some((id, points)) = self.page_points_of_active() else {
            return Ok(false);
        };
        let next = edit(&points)?;
        Ok(next != points && self.write_page_points(id, &next, label))
    }

    /// Add point (typed, LP12): a point named `name` at `(x_mm, y_mm)` in the job file's
    /// coordinates, one step "Add point". The empty text when it took (or nothing changed), else
    /// the cause for the add line.
    pub fn add_page_point(&mut self, name: &str, x_mm: f64, y_mm: f64) -> String {
        let Some(at) = point_of(x_mm, y_mm) else {
            return PagePointError::Position.to_string();
        };
        let result = self.edit_page_points(ADD_PAGE_POINT_COMMIT_LABEL, |p| p.added(name, at));
        refusal(result)
    }

    /// Store position (criterion 10): the head's position `(x_mm, y_mm)` as "Point `<n>`" (n is the
    /// count plus one), one step "Store position". `false` off a laser page, beyond ±10 m or with
    /// a full list.
    pub fn store_page_point(&mut self, x_mm: f64, y_mm: f64) -> bool {
        let (Some(at), Some((_, points))) = (point_of(x_mm, y_mm), self.page_points_of_active())
        else {
            return false;
        };
        let name = format!("Point {}", points.all().len() + 1);
        self.edit_page_points(STORE_PAGE_POINT_COMMIT_LABEL, |p| p.added(&name, at))
            .unwrap_or(false)
    }

    /// Renames page point `index`, one step "Rename point". The empty text when it took, else the
    /// cause for the rename field.
    pub fn rename_page_point(&mut self, index: u32, name: &str) -> String {
        let Ok(index) = usize::try_from(index) else {
            return PagePointError::Missing.to_string();
        };
        let before = self.page_point_key(index);
        let result = self.edit_page_point_linked(RENAME_PAGE_POINT_COMMIT_LABEL, index, |p| {
            p.renamed(index, name)
        });
        if matches!(result, Ok(true)) {
            self.carry_eye(before, index);
        }
        refusal(result)
    }

    /// Set here (LP14): page point `index` moves to the head's position, one step "Set point here".
    pub fn set_page_point_here(&mut self, index: u32, x_mm: f64, y_mm: f64) -> bool {
        let (Some(at), Ok(index)) = (point_of(x_mm, y_mm), usize::try_from(index)) else {
            return false;
        };
        let before = self.page_point_key(index);
        let changed = self
            .edit_page_point_linked(SET_PAGE_POINT_COMMIT_LABEL, index, |p| p.moved(index, at))
            .unwrap_or(false);
        if changed {
            self.carry_eye(before, index);
        }
        changed
    }

    /// The eye key of page point `index` of the active page.
    fn page_point_key(&self, index: usize) -> Option<ShownPoint> {
        let (id, points) = self.page_points_of_active()?;
        let p = points.all().get(index)?;
        Some(eye_key(PointList::Page(id), &p.name, p.at))
    }

    /// Moves the eye of a renamed or moved point to its new key.
    fn carry_eye(&mut self, before: Option<ShownPoint>, index: usize) {
        let (Some(before), Some(after)) = (before, self.page_point_key(index)) else {
            return;
        };
        if self.output.shown_points.remove(&before) {
            self.output.shown_points.insert(after);
        }
    }

    /// Deletes page point `index`, one step "Delete point". Its eye stays with its fingerprint, so
    /// an undone delete brings the same point back with the same eye.
    pub fn delete_page_point(&mut self, index: u32) -> bool {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        self.edit_page_points(DELETE_PAGE_POINT_COMMIT_LABEL, |p| p.removed(index))
            .unwrap_or(false)
    }

    /// The eye of page point `index` of the active laser page: session state, no step. Whether it
    /// changed.
    pub fn set_page_point_shown(&mut self, index: u32, on: bool) -> bool {
        let key = usize::try_from(index)
            .ok()
            .and_then(|index| self.page_point_key(index));
        key.is_some_and(|key| self.set_shown(key, on))
    }

    /// The eye of point `index` of machine profile record `id` (the Jog tab's list): session state,
    /// no step. Whether it changed; `false` for a point the profile does not have.
    pub fn set_profile_point_shown(&mut self, id: &str, index: u32, on: bool) -> bool {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        let key = self.own_points(id).and_then(|own| {
            let p = own.all().get(index)?;
            let at = PointUm::new(um_of_mm(p.x.0), um_of_mm(p.y.0));
            Some(eye_key(PointList::Profile(id.to_owned()), &p.name, at))
        });
        key.is_some_and(|key| self.set_shown(key, on))
    }

    fn set_shown(&mut self, key: ShownPoint, on: bool) -> bool {
        if on {
            self.output.shown_points.insert(key)
        } else {
            self.output.shown_points.remove(&key)
        }
    }

    /// The Page points block of the active laser page; `None` elsewhere.
    pub(super) fn page_points_view(&self) -> Option<PagePointsView> {
        let manufacturing = self.active_manufacturing()?;
        let points = PagePoints::read(&manufacturing.process_values);
        let shown = &self.output.shown_points;
        let settings = read_output_settings(&manufacturing);
        Some(PagePointsView {
            full: points.full(),
            points: points
                .all()
                .iter()
                .map(|p| PagePointRowView {
                    name: p.name.clone(),
                    x: mm_of_um(p.at.x),
                    y: mm_of_um(p.at.y),
                    shown: shown.contains(&eye_key(
                        PointList::Page(manufacturing.id),
                        &p.name,
                        p.at,
                    )),
                })
                .collect(),
            user_origin: settings
                .user_origin
                .map(|at| [mm_of_um(at.x), mm_of_um(at.y)]),
        })
    }

    /// The points whose eye is on, with their names and positions in the job file's coordinates:
    /// the page's own, then the profile's through the work offset the controller last reported
    /// (taken as 0 without one, `adrs.md` P3).
    fn shown_points_in_work(&self) -> Vec<(String, PointUm)> {
        let Some(manufacturing) = self.active_manufacturing() else {
            return Vec::new();
        };
        let shown = &self.output.shown_points;
        let page = PagePoints::read(&manufacturing.process_values);
        let mut out: Vec<(String, PointUm)> = page
            .all()
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                shown.contains(&eye_key(PointList::Page(manufacturing.id), &p.name, p.at))
            })
            .map(|(_, p)| (p.name.clone(), p.at))
            .collect();
        if let Some(id) = self.active_copy().and_then(|copy| copy.read.copy.id)
            && let Some(own) = self.own_points(&id)
        {
            let wco = self.work_offset_of(&id);
            for p in own.all() {
                let machine = PointUm::new(um_of_mm(p.x.0), um_of_mm(p.y.0));
                if shown.contains(&eye_key(PointList::Profile(id.clone()), &p.name, machine)) {
                    out.push((p.name.clone(), work_point_of(p.x.0, p.y.0, wco)));
                }
            }
        }
        out
    }

    /// The crosses of the points whose eye is on, in canvas CSS px (criterion 13, LP17); empty off
    /// a laser page or while the page is under 48 px on its shorter side.
    #[must_use]
    pub fn page_point_marks(&self) -> Vec<PointMark> {
        let (Some(manufacturing), Some((frame, _))) =
            (self.active_manufacturing(), self.print_and_cut_frame())
        else {
            return Vec::new();
        };
        let Some(page) = manufacturing.page.clone() else {
            return Vec::new();
        };
        let view = self.view();
        let shorter = page.size.width.as_mm().min(page.size.height.as_mm()) * view.scale();
        if shorter < SMALLEST_PAGE_PX {
            return Vec::new();
        }
        self.shown_points_in_work()
            .into_iter()
            .map(|(name, at)| {
                let on_page = Frame::page_point(&frame, at);
                let screen = view.document_to_screen(Point::new(
                    page.origin.x + mm_of_um(on_page.x),
                    page.origin.y + mm_of_um(on_page.y),
                ));
                PointMark {
                    at: screen,
                    name: cut_name(&name),
                }
            })
            .collect()
    }

    /// [`Session::page_point_marks`] as JSON (`[{"at": [x, y], "name"}]`).
    #[must_use]
    pub fn page_point_marks_json(&self) -> String {
        serde_json::to_string(&self.page_point_marks()).unwrap_or_else(|_| "[]".to_owned())
    }
}

/// The point at `(x_mm, y_mm)`, `None` for a coordinate that is not a finite number.
fn point_of(x_mm: f64, y_mm: f64) -> Option<PointUm> {
    (x_mm.is_finite() && y_mm.is_finite()).then(|| PointUm::new(um_of_mm(x_mm), um_of_mm(y_mm)))
}

fn refusal(result: Result<bool, PagePointError>) -> String {
    result.err().map(|e| e.to_string()).unwrap_or_default()
}
