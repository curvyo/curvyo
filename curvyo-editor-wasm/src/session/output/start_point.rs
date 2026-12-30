//! Start's stored point and anchor in the session (`specs/0140-laser-positioning` criteria 11, 12;
//! `adrs.md` P3, P4; UX notes LP18 to LP24): the point pick and the anchor as one history step
//! each, the work offset the controller last reported, the lookup of the linked point and the
//! views of the Start block.

use curvyo_document_core::BoxAnchor;
use curvyo_laser_core::job::{
    OutputSettings, PointLink, PointList as LinkList, PointUm, Start, StartPoint, StartRegister,
    page_link, profile_link, read_output_settings, resolve_start_point, um_of_mm,
};
use serde::Serialize;

use super::super::Session;

/// The notice under the point pick for a profile point without a reported work offset (`LP20a`).
const WORK_OFFSET_UNKNOWN: &str = "Work offset unknown, taken as 0.";

/// One point the pick offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PointOptionView {
    /// The point's name.
    pub name: String,
    /// "Profile" or "Page".
    pub note: &'static str,
}

/// The point pick under Start while Stored point is picked (LP19, LP20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StartPointView {
    /// The profile's points, then the page's.
    pub options: Vec<PointOptionView>,
    /// The option the Start register links, `None` when the point is gone ("Point missing").
    pub selected: Option<usize>,
    /// Whether the linked point is gone.
    pub missing: bool,
    /// The notice line for a profile point without a reported work offset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<&'static str>,
}

/// The anchor row under Start (LP21): shown for Stored point, User origin and Head position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct AnchorView {
    /// The pressed anchor's spelling, `None` while none is pressed.
    pub pressed: Option<&'static str>,
}

impl Session {
    /// Holds the work offset `(x_mm, y_mm)` the controller reported for the active laser page's
    /// profile record (`adrs.md` P3): session state, never saved. Whether it changed; a change
    /// re-plans the job of a profile point used as start.
    pub fn set_work_offset(&mut self, x_mm: f64, y_mm: f64) -> bool {
        let Some(id) = self.active_profile_id() else {
            return false;
        };
        if !x_mm.is_finite() || !y_mm.is_finite() {
            return false;
        }
        let offset = PointUm::new(um_of_mm(x_mm), um_of_mm(y_mm));
        self.output.work_offsets.insert(id, offset) != Some(offset)
    }

    /// The work offset last reported for profile record `id`, 0 without one.
    pub(super) fn work_offset_of(&self, id: &str) -> PointUm {
        self.output
            .work_offsets
            .get(id)
            .copied()
            .unwrap_or_default()
    }

    /// The points the pick offers with the link each writes: the profile's, then the page's.
    fn point_choices(&self) -> Vec<(PointLink, &'static str)> {
        let mut out = Vec::new();
        if let Some(own) = self.active_profile_id().and_then(|id| self.own_points(&id)) {
            out.extend(
                (0..own.all().len())
                    .filter_map(|i| profile_link(&own, i))
                    .map(|link| (link, "Profile")),
            );
        }
        if let Some(manufacturing) = self.active_manufacturing() {
            let page = curvyo_laser_core::job::PagePoints::read(&manufacturing.process_values);
            out.extend(
                (0..page.all().len())
                    .filter_map(|i| page_link(&page, i))
                    .map(|link| (link, "Page")),
            );
        }
        out
    }

    /// The place of the point Start links, in the job file's coordinates.
    pub(super) fn start_point_of(&self, settings: &OutputSettings) -> StartPoint {
        let Some(link) = settings
            .point
            .as_ref()
            .filter(|_| settings.start == Start::StoredPoint)
        else {
            return StartPoint::None;
        };
        let page = self
            .active_manufacturing()
            .map(|m| curvyo_laser_core::job::PagePoints::read(&m.process_values))
            .unwrap_or_default();
        let id = self.active_profile_id();
        let profile = id
            .as_deref()
            .and_then(|id| self.own_points(id))
            .unwrap_or_default();
        let wco = id.as_deref().map(|id| self.work_offset_of(id));
        resolve_start_point(link, &page, &profile, wco.unwrap_or_default())
    }

    /// Writes `register` as Start in one step `label`.
    fn write_start(&mut self, register: &StartRegister, label: &str) -> bool {
        let Some(manufacturing) = self.output_page_id() else {
            return false;
        };
        let value = register.value();
        self.recording_unguarded(|this| {
            this.keeping_read(|this| {
                this.document
                    .set_process_register(manufacturing, "start", Some(&value), label)
                    .unwrap_or(false)
            })
        })
    }

    fn output_page_id(&self) -> Option<curvyo_document_core::NodeId> {
        self.active_operations().map(|active| active.manufacturing)
    }

    pub(super) fn start_register(&self) -> Option<(StartRegister, OutputSettings)> {
        let settings = read_output_settings(&*self.active_manufacturing()?);
        let register = StartRegister {
            start: settings.start,
            anchor: settings.anchor,
            point: settings.point.clone(),
        };
        Some((register, settings))
    }

    /// Start `start` (one of the stored spellings, `stored_point` once a point exists): one step
    /// "Start: `<option>`". The anchor stays; a point link stays for Stored point only. Picking
    /// Stored point picks the first point (LP20). Whether it changed; `false` for another spelling,
    /// User origin without a point, Stored point without any point or off a laser page.
    pub fn set_start(&mut self, start: &str) -> bool {
        let Some(start) = Start::parse(start) else {
            return false;
        };
        let Some((mut register, settings)) = self.start_register() else {
            return false;
        };
        register.start = start;
        register.point = None;
        if start == Start::UserOrigin && settings.user_origin.is_none() {
            return false;
        }
        if start == Start::StoredPoint {
            register.point = settings
                .point
                .clone()
                .or_else(|| self.point_choices().into_iter().next().map(|(l, _)| l));
            if register.point.is_none() {
                return false;
            }
        }
        let label = match start {
            Start::MachineOrigin => curvyo_document_core::SET_START_MACHINE_ORIGIN_COMMIT_LABEL,
            Start::HeadPosition => curvyo_document_core::SET_START_HEAD_POSITION_COMMIT_LABEL,
            Start::HomeThenOrigin => curvyo_document_core::SET_START_HOME_THEN_ORIGIN_COMMIT_LABEL,
            Start::UserOrigin => curvyo_document_core::SET_START_USER_ORIGIN_COMMIT_LABEL,
            Start::StoredPoint => curvyo_document_core::SET_START_STORED_POINT_COMMIT_LABEL,
        };
        self.write_start(&register, label)
    }

    /// The stored point of option `index` of the pick (the order of `StartPointView::options`):
    /// Start becomes Stored point with that link, one step "Start point". Whether it changed.
    pub fn set_start_point(&mut self, index: u32) -> bool {
        let Some((mut register, _)) = self.start_register() else {
            return false;
        };
        let Some((link, _)) = usize::try_from(index)
            .ok()
            .and_then(|i| self.point_choices().into_iter().nth(i))
        else {
            return false;
        };
        register.start = Start::StoredPoint;
        register.point = Some(link);
        self.write_start(
            &register,
            curvyo_document_core::SET_START_POINT_COMMIT_LABEL,
        )
    }

    /// Presses the anchor `key` (`BoxAnchor::key`) or releases it with the empty text: one step
    /// "Anchor: `<name>`" or "Anchor: none". Whether it changed; `false` for another spelling.
    pub fn set_anchor(&mut self, key: &str) -> bool {
        let anchor = if key.is_empty() {
            None
        } else {
            match BoxAnchor::from_key(key) {
                Some(anchor) => Some(anchor),
                None => return false,
            }
        };
        let Some((mut register, _)) = self.start_register() else {
            return false;
        };
        register.anchor = anchor;
        let label = anchor.map_or(
            curvyo_document_core::SET_ANCHOR_NONE_COMMIT_LABEL,
            |anchor| {
                curvyo_document_core::SET_ANCHOR_COMMIT_LABELS
                    .iter()
                    .find(|(k, _)| *k == anchor.key())
                    .map_or("", |(_, label)| label)
            },
        );
        self.write_start(&register, label)
    }

    /// Whether any point exists for Start to name (Stored point is offered then).
    pub(super) fn has_start_points(&self) -> bool {
        !self.point_choices().is_empty()
    }

    /// The point pick while Stored point is picked.
    pub(super) fn start_point_view(&self, settings: &OutputSettings) -> Option<StartPointView> {
        if settings.start != Start::StoredPoint {
            return None;
        }
        let choices = self.point_choices();
        let selected = settings
            .point
            .as_ref()
            .and_then(|link| choices.iter().position(|(l, _)| l == link));
        let profile_pick = selected
            .and_then(|i| choices.get(i))
            .is_some_and(|(l, _)| l.list == LinkList::Profile);
        let known = self
            .active_profile_id()
            .is_some_and(|id| self.output.work_offsets.contains_key(&id));
        Some(StartPointView {
            selected,
            missing: selected.is_none(),
            notice: (profile_pick && !known).then_some(WORK_OFFSET_UNKNOWN),
            options: choices
                .into_iter()
                .map(|(link, note)| PointOptionView {
                    name: link.name,
                    note,
                })
                .collect(),
        })
    }

    /// The anchor row, for the values that take an anchor.
    pub(super) fn anchor_view(settings: &OutputSettings) -> Option<AnchorView> {
        (!settings.start_damaged && settings.start.takes_anchor()).then(|| AnchorView {
            pressed: settings.anchor.map(BoxAnchor::key),
        })
    }
}
