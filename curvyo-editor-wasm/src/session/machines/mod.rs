//! The Machines tab's view (ADR 0098 decision 4, UX unify 4.2 to 4.4): one section per enabled
//! family with its machines, built-ins first, each row's line 2 and body fields, and the inline
//! offer to update the pages after an edit.

pub(crate) mod add_mine;
#[cfg(test)]
mod add_mine_tests;
mod addons;
mod block;
mod config_link;
mod connection;
mod connector_machine;
#[cfg(test)]
mod connector_machine_tests;
mod database;
#[cfg(test)]
mod database_tests;
mod difference_rows;
mod edit;
mod fields;
mod heads;
mod hidden;
#[cfg(test)]
mod hidden_tests;
pub(super) mod program;
mod read_input;
mod take;
mod take_subject;
#[cfg(test)]
mod tests;
mod tool_table;
mod undo;
#[cfg(test)]
mod undo_tests;
mod values;

use serde::Serialize;

use super::Session;

pub(in crate::session) use config_link::{
    ConfigLinks, Mode, cause_text, config_check, takes_no_outputs,
};
pub(in crate::session) use edit::FollowOffer;
pub(in crate::session) use tool_table::{Numbering, TableLinks};

/// A machine family as the Machines tab sorts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum Family {
    /// Laser cutters and engravers.
    Laser,
    /// Cutting plotters.
    Plotter,
    /// Embroidery machines.
    Embroidery,
    /// CNC routers.
    Cnc,
}

impl Family {
    /// Every family in tab order.
    pub(in crate::session) const ALL: [Self; 4] =
        [Self::Laser, Self::Plotter, Self::Embroidery, Self::Cnc];

    /// The process id of its pages.
    pub(in crate::session) const fn process(self) -> &'static str {
        match self {
            Self::Laser => "curvyo.laser",
            Self::Plotter => curvyo_cutter_core::PROCESS_ID,
            Self::Embroidery => curvyo_embroidery_core::PROCESS_ID,
            Self::Cnc => curvyo_cnc_core::PROCESS_ID,
        }
    }

    /// The family of a process id.
    pub(in crate::session) fn of_process(process: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.process() == process)
    }

    /// The family of a section key (`laser`, `plotter`, `embroidery`, `cnc`).
    pub(in crate::session) fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| family_key(*f) == key)
    }

    /// The kind word of its sections and chips.
    pub(in crate::session) const fn word(self) -> &'static str {
        match self {
            Self::Laser => "Laser",
            Self::Plotter => "Plotter",
            Self::Embroidery => "Embroidery",
            Self::Cnc => "CNC",
        }
    }
}

/// How a body field is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    /// A number field with its unit.
    Number,
    /// A switch.
    Switch,
    /// The origin corner control.
    Corner,
    /// A plain read-only line.
    Text,
    /// A free text field (the connector address).
    Entry,
    /// A Choice strip of its `choices` (a GPGL machine's Carriages, `specs/0159` UX 22.1).
    Strip,
    /// An inline pick list of its `rows` (an embroidery machine's Output format, `specs/0160`
    /// UX 24.1).
    Pick,
}

/// One row of a [`FieldKind::Pick`]: the stored value, its name and a muted detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickRowView {
    /// The value `set_machine_value` takes ("pes").
    pub id: &'static str,
    /// Its name ("PES").
    pub name: &'static str,
    /// The detail at the right ("Brother").
    pub detail: &'static str,
    /// The line under the name while the controller is untested (`specs/t049-cnc-controllers`
    /// criterion 30, UX 3); absent for a row without a status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// The whole second line for the tooltip and the accessible name: every conflict as its full
    /// sentence (`specs/bkdk` ux-notes 9.2); absent while the row has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_full: Option<String>,
    /// What this dialect cannot write of the machine, one sentence each; the frontend shows the
    /// chosen row's under the pick (ux-notes 9.2).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<String>,
    /// The chosen row: the list opens on it (UX CC3).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub selected: bool,
}

/// The status of a controller no real machine has run (`specs/t049-cnc-controllers` criterion 30):
/// the one word the pick rows and the save dialog's type line show while its flag is false.
pub const UNTESTED_ON_HARDWARE: &str = "Untested on hardware";

/// One field of a machine's body, in the order of UX unify 4.3.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MachineFieldView {
    /// The name `set_machine_value` takes.
    pub key: &'static str,
    /// The label inside the field.
    pub label: &'static str,
    /// The value as text ("6000", "on", `bottom_left`, "12 × 12 in, 12 × 24 in").
    pub value: String,
    /// The unit inside the field, empty for none.
    pub unit: &'static str,
    /// How it is drawn; every field of a built-in is [`FieldKind::Text`].
    pub kind: FieldKind,
    /// Greyed in place with this cause, its value kept (the pulse while Laser mode is off).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub greyed: Option<&'static str>,
    /// The corners an Origin field offers when not all four (a plotter's two).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<&'static str>>,
    /// The rows of a [`FieldKind::Pick`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<PickRowView>>,
    /// `read` after a Read from machine, `entered` after a hand edit over a read value, absent
    /// for a value never read (`specs/0174` Frage 549 C, LQ14 A: laser mode, max power, size).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<&'static str>,
    /// Why the field is read-only while the connector holds the row (`ux-notes.md` 2.1): its
    /// description for assistive technology.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked: Option<String>,
}

/// One machine row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MachineRowView {
    /// The record id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Line 2: "400 × 300 mm · GRBL".
    pub line2: String,
    /// A built-in: no rename or sync, its body plain lines.
    pub builtin: bool,
    /// The machine the active output page uses (the row's page-use marker).
    pub used: bool,
    /// The body fields.
    pub fields: Vec<MachineFieldView>,
    /// The Connection group of a maker's laser (`0064`, UX unify 4.2) or of a maker's HPGL, GPGL
    /// or `CutcutGo` plotter (`specs/0159` criterion 92); `None` elsewhere.
    pub connection: Option<ConnectionView>,
    /// The named work areas of a plotter or embroidery machine (lead decision 2026-11-28);
    /// `None` for a laser or CNC, which have one work area among their fields.
    pub work_areas: Option<Vec<WorkAreaView>>,
    /// A Design Space plotter's Tools field (`specs/0159` criterion 45): one switch per tool, plain
    /// lines on a built-in; absent elsewhere, an HPGL plotter included.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<MachineFieldView>>,
    /// The Heads section of a maker's laser (`specs/qg91-machine-heads`); absent on a built-in
    /// and on every other family.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heads: Option<heads::HeadsView>,
    /// The Add-ons section of a maker's laser (`specs/qg91-machine-heads` criterion 34); absent
    /// on a built-in and on every other family.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub addons: Option<addons::AddonsView>,
    /// The Motion group of a maker's laser (`specs/0174` UX 1): Rapid and Acceleration with the
    /// state of each value; plain lines on a built-in, `None` elsewhere.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<fields::MotionView>,
}

/// One named work area of a machine row, edited through `set_machine_value` with the keys
/// `area.<index>.name`, `.width`, `.height` and `.delete`, and `area_add`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WorkAreaView {
    /// "12 x 12 in mat".
    pub name: String,
    /// The width in mm, as the field shows it.
    pub width: String,
    /// The height in mm.
    pub height: String,
}

/// The rows of `areas` for the Machines tab.
fn work_area_views(areas: &[curvyo_library_core::NamedArea]) -> Vec<WorkAreaView> {
    areas
        .iter()
        .map(|a| WorkAreaView {
            name: a.name.clone(),
            width: number(a.area.width_mm()),
            height: number(a.area.height_mm()),
        })
        .collect()
}

/// "292.1 × 292.1 mm" of a machine's first work area.
fn first_area_line(areas: &[curvyo_library_core::NamedArea]) -> String {
    areas.first().map_or_else(String::new, |a| {
        format!(
            "{} × {} mm",
            number(a.area.width_mm()),
            number(a.area.height_mm())
        )
    })
}

/// Line 2 of a laser machine: "600 × 400 mm · GRBL".
fn laser_line2(p: &curvyo_laser_core::MachineProfile) -> String {
    format!(
        "{} × {} mm · {}",
        number(p.work_area.width.as_mm()),
        number(p.work_area.height.as_mm()),
        curvyo_laser_core::job::name(p.values.output_format)
    )
}

/// Line 2 of a CNC machine.
fn cnc_line2(p: &curvyo_cnc_core::CncProfile) -> String {
    format!(
        "{} × {} mm · {}",
        number(p.values.work_area.width.as_mm()),
        number(p.values.work_area.height.as_mm()),
        p.values.output_format.label()
    )
}

/// A laser machine's connection, a plain library write without a step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConnectionView {
    /// The connector's address.
    pub connector_address: String,
    /// The controller's port.
    pub controller_port: String,
    /// The baud rate.
    pub baud_rate: u32,
    /// The machine on that connector (`specs/0177` MM13); left out while none is picked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub machine_id: Option<String>,
}

impl From<&curvyo_library_core::Connection> for ConnectionView {
    fn from(c: &curvyo_library_core::Connection) -> Self {
        Self {
            connector_address: c.connector_address.clone(),
            controller_port: c.controller_port.clone(),
            baud_rate: c.baud_rate.get(),
            machine_id: c.machine_id.clone(),
        }
    }
}

/// The Connection group of an own HPGL, GPGL or `CutcutGo` plotter (`specs/0159` criterion 92);
/// `None` on a built-in and on the formats that are not sent.
fn plotter_connection(
    p: &curvyo_cutter_core::CutterProfile,
    builtin: bool,
) -> Option<ConnectionView> {
    (!builtin && super::plotter::send_shape(p.values.output_format).is_some())
        .then(|| (&p.values.connection).into())
}

/// The Connection group of an own GRBL or grblHAL CNC machine (`specs/0161` criterion 100);
/// `None` on a built-in and on the dialects that are not sent.
fn cnc_connection(p: &curvyo_cnc_core::CncProfile, builtin: bool) -> Option<ConnectionView> {
    (!builtin && p.values.output_format.can_send()).then(|| (&p.values.connection).into())
}

/// The inline question after an edit (Frage 434 C, UX unify 4.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FollowView {
    /// The machine it asks about.
    pub id: String,
    /// "2 pages use Bed laser. Update them too?"
    pub sentence: String,
    /// How many pages Update pages writes.
    pub pages: usize,
}

/// One family's section.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MachineSectionView {
    /// `laser`, `plotter`, `embroidery`, `cnc`.
    pub family: &'static str,
    /// The process a row's Add page adds its page with (`curvyo.laser`, `curvyo.cutter`, ...).
    pub process: &'static str,
    /// "Laser".
    pub word: &'static str,
    /// Its maker's machines keep maintenance tasks on their connector (`specs/zxzg`: every family
    /// since slice 3; a row without a connector address shows only the family's line).
    pub maintenance: bool,
    /// Its machines, built-ins first, then by name.
    pub rows: Vec<MachineRowView>,
    /// Whether it is the active page's family (first and unfolded).
    pub active: bool,
    /// The library notices of this family ("1 machine could not be read. …").
    pub notices: Vec<String>,
}

/// The whole Machines tab.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MachinesView {
    /// The sections, the active page's family first.
    pub sections: Vec<MachineSectionView>,
    /// The offer to update the pages after the last edit, if any.
    pub follow: Option<FollowView>,
}

pub(in crate::session) const fn family_key(family: Family) -> &'static str {
    match family {
        Family::Laser => "laser",
        Family::Plotter => "plotter",
        Family::Embroidery => "embroidery",
        Family::Cnc => "cnc",
    }
}

/// A number without a trailing ".0".
pub(in crate::session) fn number(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("{n:.0}")
    } else {
        format!("{n}")
    }
}

impl Session {
    /// The Machines tab of every enabled family, on every page (customer revision 2026-11-28):
    /// the active output page's family first and unfolded, on another page none.
    #[must_use]
    pub fn machines_view(&self) -> MachinesView {
        let first = self
            .active_output_page()
            .and_then(|active| Family::of_process(&active.process));
        // The machine the active page's copy names, for the page-use marker.
        let used = self
            .active_output_page()
            .zip(first)
            .and_then(|(page, family)| edit::copy_id(family, &page));
        let mut families: Vec<Family> = Family::ALL
            .into_iter()
            .filter(|f| self.process_enabled(f.process()))
            .collect();
        families.sort_by_key(|f| Some(*f) != first);
        let sections = families
            .into_iter()
            .map(|family| {
                let mut rows = self.machine_rows(family);
                rows.sort_by_key(|r| (!r.builtin, r.name.to_lowercase()));
                if Some(family) == first {
                    for row in &mut rows {
                        row.used = used.as_deref() == Some(row.id.as_str());
                    }
                }
                MachineSectionView {
                    family: family_key(family),
                    process: family.process(),
                    word: family.word(),
                    maintenance: true,
                    rows,
                    active: Some(family) == first,
                    notices: if family == Family::Laser {
                        self.manufacturing.machine.profiles.load_notices()
                    } else {
                        Vec::new()
                    },
                }
            })
            .collect();
        MachinesView {
            sections,
            follow: self.follow_view(),
        }
    }

    /// The Machines tab as JSON.
    #[must_use]
    pub fn machines_view_json(&self) -> String {
        serde_json::to_string(&self.machines_view()).unwrap_or_else(|_| "null".to_owned())
    }

    /// The rows of `family`'s library, built-ins included.
    pub(super) fn machine_rows(&self, family: Family) -> Vec<MachineRowView> {
        let mut rows = self.machine_rows_of(family);
        for row in &mut rows {
            self.config_lock_fields(&row.id, &mut row.fields);
        }
        rows
    }

    fn machine_rows_of(&self, family: Family) -> Vec<MachineRowView> {
        match family {
            Family::Laser => self
                .manufacturing
                .machine
                .profiles
                .listed()
                .into_iter()
                .map(|p| laser_row(p, self.config_has_outputs(&p.id)))
                .collect(),
            Family::Plotter => self
                .plotter_profiles()
                .iter()
                .map(|p| {
                    let builtin = curvyo_cutter_core::builtin(&p.id).is_some();
                    MachineRowView {
                        id: p.id.clone(),
                        name: p.values.name.clone(),
                        line2: format!(
                            "{} · {}",
                            first_area_line(&p.values.work_areas),
                            p.values.output_format.label()
                        ),
                        builtin,
                        used: false,
                        fields: fields::plotter_fields(&p.values, builtin),
                        connection: plotter_connection(p, builtin),
                        work_areas: Some(work_area_views(&p.values.work_areas)),
                        tools: fields::plotter_tools(&p.values, builtin),
                        heads: None,
                        addons: None,
                        motion: None,
                    }
                })
                .collect(),
            Family::Embroidery => self
                .embroidery_profiles()
                .iter()
                .map(|p| {
                    let builtin = curvyo_embroidery_core::builtin(&p.id).is_some();
                    MachineRowView {
                        id: p.id.clone(),
                        name: p.values.name.clone(),
                        line2: format!(
                            "{} · {}",
                            first_area_line(&p.values.work_areas),
                            p.values.output_format.label()
                        ),
                        builtin,
                        used: false,
                        fields: fields::embroidery_fields(&p.values, builtin),
                        connection: None,
                        work_areas: Some(work_area_views(&p.values.work_areas)),
                        tools: None,
                        heads: None,
                        addons: None,
                        motion: None,
                    }
                })
                .collect(),
            Family::Cnc => self
                .cnc_profiles()
                .iter()
                .map(|p| {
                    let builtin = curvyo_cnc_core::builtin(&p.id).is_some();
                    MachineRowView {
                        id: p.id.clone(),
                        name: p.values.name.clone(),
                        line2: cnc_line2(p),
                        builtin,
                        used: false,
                        fields: fields::cnc_fields(&p.values, builtin),
                        connection: cnc_connection(p, builtin),
                        work_areas: None,
                        tools: None,
                        heads: None,
                        addons: None,
                        motion: None,
                    }
                })
                .collect(),
        }
    }
}

/// The row of the laser record `p`: a maker's has Connection, Heads and Add-ons.
fn laser_row(p: &curvyo_laser_core::MachineProfile, outputs: bool) -> MachineRowView {
    let builtin = p.is_builtin();
    MachineRowView {
        id: p.id.clone(),
        name: p.values.name.clone(),
        line2: laser_line2(p),
        builtin,
        used: false,
        fields: fields::laser_fields(p, builtin, outputs),
        connection: (!builtin && p.values.output_format.can_send()).then(|| (&p.connection).into()),
        work_areas: None,
        tools: None,
        heads: (!builtin).then(|| {
            heads::heads_view(
                &p.values.heads,
                p.values.max_feed.get(),
                p.power_test.results_line(),
            )
        }),
        addons: (!builtin).then(|| addons::addons_view(&p.values.addons)),
        motion: Some(fields::motion_view(p, builtin)),
    }
}
