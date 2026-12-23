//! The session side of the machine database pick (`specs/cac8` slice 3, criteria 17, 18, 20, 32,
//! 33, MS15, MS16): the listing of every entry of the embedded release with its state, then the two picks. A pick in
//! the Machines tab adds a machine and changes no page; a pick in the Add page group makes the
//! machine and its page in one History step. Nothing is sent to any machine.

use curvyo_connector_core::machine_db::{
    self, Axis, Combination, Entry, EntryError, Kind, PickState,
};
use curvyo_document_core::{MachineStep, Page};
use serde::Serialize;
use serde_json::json;

use super::super::Session;
use super::hidden::Predefined;
use super::undo::PageBatch;
use super::{Family, cnc_line2, laser_line2};

/// What a row of the pick can do (UX 10.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::session) enum RowState {
    /// A machine can be made from it.
    Pickable,
    /// Its controller is not one the app knows yet.
    Unsupported,
    /// Known to exist, not yet described.
    Placeholder,
    /// The entry does not parse; the line says which field.
    Unreadable,
}

/// One choice of an axis in the variant box.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(in crate::session) struct ChoiceView {
    id: String,
    name: String,
}

/// One axis of choices with its label ("Laser module").
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(in crate::session) struct AxisView {
    name: String,
    label: String,
    choices: Vec<ChoiceView>,
}

/// One row of the database run of the pick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(in crate::session) struct DatabaseRow {
    pub(in crate::session) id: String,
    pub(in crate::session) name: String,
    pub(in crate::session) vendor: String,
    pub(in crate::session) line2: String,
    pub(in crate::session) state: RowState,
    pub(in crate::session) axes: Vec<AxisView>,
}

impl Family {
    /// The kind of database entry this family lists, `None` for a family the database has no
    /// entries for.
    fn database_kind(self) -> Option<Kind> {
        match self {
            Self::Laser => Some(Kind::Laser),
            Self::Cnc => Some(Kind::Cnc),
            Self::Plotter | Self::Embroidery => None,
        }
    }

    fn pick_state(self, entry: &Entry) -> PickState {
        match self {
            Self::Laser => curvyo_laser_core::pick_state(entry),
            Self::Cnc => curvyo_cnc_core::pick_state(entry),
            Self::Plotter | Self::Embroidery => PickState::NotSupported(String::new()),
        }
    }

    /// The profile of `combination` as the family's predefined machine.
    fn profile_from(self, combination: &Combination) -> Result<Predefined, EntryError> {
        match self {
            Self::Laser => curvyo_laser_core::profile_from(combination).map(Predefined::Laser),
            Self::Cnc => curvyo_cnc_core::profile_from(combination).map(Predefined::Cnc),
            Self::Plotter | Self::Embroidery => Err(EntryError {
                file: format!("{}.toml", combination.entry),
                field: "machine.kind".to_owned(),
                why: "The database has no machines of this kind.".to_owned(),
            }),
        }
    }
}

/// "module" as "Laser module": the entry's axis with its first letter upper case and `_` and `-`
/// as spaces (UX 10.4).
fn axis_label(name: &str) -> String {
    let spaced = name.replace(['_', '-'], " ");
    let mut chars = spaced.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn axes_of(entry: &Entry) -> Vec<AxisView> {
    entry
        .axes()
        .into_iter()
        .map(|Axis { name, choices }| AxisView {
            label: axis_label(&name),
            name,
            choices: choices
                .into_iter()
                .map(|c| ChoiceView {
                    id: c.id,
                    name: c.name,
                })
                .collect(),
        })
        .collect()
}

/// The second line of a pickable entry: the first combination that has a work area.
fn pickable_line(family: Family, entry: &Entry) -> Result<String, EntryError> {
    let combination = entry
        .combinations()
        .into_iter()
        .find(|c| c.work_area().is_some())
        .ok_or_else(|| EntryError {
            file: format!("{}.toml", entry.id),
            field: "machine.work_area".to_owned(),
            why: "no combination has a work area".to_owned(),
        })?;
    Ok(match family.profile_from(&combination)? {
        Predefined::Laser(p) => laser_line2(&p),
        Predefined::Cnc(p) => cnc_line2(&p),
        _ => String::new(),
    })
}

/// Every entry of `entries` that belongs to `family`, each with its state and its second line, in
/// the order of the pick: pickable A to Z, then not supported, then not yet described, then those
/// that cannot be read (criterion 17: no entry is left out without a visible reason). An entry that
/// does not parse has no kind, so it is listed under every family.
pub(in crate::session) fn database_listing(
    family: Family,
    entries: &[Result<Entry, EntryError>],
) -> Vec<DatabaseRow> {
    let Some(kind) = family.database_kind() else {
        return Vec::new();
    };
    let mut rows: Vec<DatabaseRow> = Vec::new();
    for item in entries {
        match item {
            Err(error) => rows.push(DatabaseRow {
                id: error.file.trim_end_matches(".toml").to_owned(),
                name: error.file.trim_end_matches(".toml").to_owned(),
                vendor: String::new(),
                line2: format!("Cannot be read: {}", error.field),
                state: RowState::Unreadable,
                axes: Vec::new(),
            }),
            Ok(entry) if entry.kind() == Some(kind) => {
                let (state, line2) = match family.pick_state(entry) {
                    PickState::NotDescribed => {
                        (RowState::Placeholder, "Known, not yet described".to_owned())
                    }
                    PickState::NotSupported(key) => {
                        (RowState::Unsupported, format!("Not supported yet ({key})"))
                    }
                    PickState::Pickable => match pickable_line(family, entry) {
                        Ok(line) => (RowState::Pickable, line),
                        Err(e) => (RowState::Unreadable, format!("Cannot be read: {}", e.field)),
                    },
                };
                rows.push(DatabaseRow {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    vendor: entry.vendor.clone(),
                    line2,
                    state,
                    axes: if state == RowState::Pickable {
                        axes_of(entry)
                    } else {
                        Vec::new()
                    },
                });
            }
            Ok(_) => {}
        }
    }
    let rank = |state: RowState| match state {
        RowState::Pickable => 0,
        RowState::Unsupported => 1,
        RowState::Placeholder => 2,
        RowState::Unreadable => 3,
    };
    rows.sort_by_key(|row| (rank(row.state), row.name.to_lowercase()));
    rows
}

/// The listing as the text the golden pins: one line per entry with its state and second line.
#[cfg(test)]
pub(in crate::session) fn listing_text(rows: &[DatabaseRow]) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    for row in rows {
        let _ = writeln!(
            text,
            "{:?} | {} | {} | {}",
            row.state, row.id, row.name, row.line2
        );
    }
    text
}

/// A machine made from a database combination, before it is stored.
struct Picked {
    id: String,
    machine: Predefined,
    /// The vendor's `$n` values as the `$n=v` lines the Settings tab's Load takes.
    settings: String,
}

impl Session {
    /// The pick's rows for `family` (`laser` or `cnc`) and the release the copy names, as JSON:
    /// `{"release":{"tag","commit"},"rows":[{id,name,vendor,line2,state,axes}]}`.
    #[must_use]
    pub fn database_listing_json(&self, family: &str) -> String {
        let release = machine_db::release();
        let rows = Family::of_key(family)
            .map(|f| database_listing(f, machine_db::loaded()))
            .unwrap_or_default();
        json!({
            "release": { "tag": release.tag, "commit": release.commit.chars().take(7).collect::<String>() },
            "rows": rows,
        })
        .to_string()
    }

    /// The families the database has machines for, as JSON `[{"family","word","process"}]`, so the
    /// shell names no process.
    #[must_use]
    pub fn database_families_json(&self) -> String {
        let families: Vec<_> = [Family::Laser, Family::Cnc]
            .into_iter()
            .map(|f| json!({ "family": super::family_key(f), "word": f.word(), "process": f.process() }))
            .collect();
        json!(families).to_string()
    }

    /// The second line of the choice `variants` (one variant id per axis, comma separated) of the
    /// entry `entry_id`, or the reason it cannot be picked: `{"line2"}` or `{"error"}` (criterion 32).
    #[must_use]
    pub fn database_choice_json(&self, family: &str, entry_id: &str, variants: &str) -> String {
        let picked = Family::of_key(family)
            .ok_or_else(|| "No such machine kind.".to_owned())
            .and_then(|f| self.picked_from(f, entry_id, variants, [0; 16], 0));
        match picked {
            Ok(picked) => json!({
                "line2": match &picked.machine {
                    Predefined::Laser(p) => laser_line2(p),
                    Predefined::Cnc(p) => cnc_line2(p),
                    _ => String::new(),
                }
            }),
            Err(error) => json!({ "error": error }),
        }
        .to_string()
    }

    /// The machine the choice `variants` of the entry `entry_id` makes for `family`, under a new
    /// id; nothing is stored.
    fn picked_from(
        &self,
        family: Family,
        entry_id: &str,
        variants: &str,
        random: [u8; 16],
        now_ms: i64,
    ) -> Result<Picked, String> {
        let kind = family
            .database_kind()
            .ok_or_else(|| "The database has no machines of this kind.".to_owned())?;
        let entries = machine_db::loaded();
        let entry = entries
            .iter()
            .flatten()
            .find(|e| e.id == entry_id && e.kind() == Some(kind))
            .ok_or_else(|| "No such machine in the database.".to_owned())?;
        if family.pick_state(entry) != PickState::Pickable {
            return Err("This machine cannot be picked yet.".to_owned());
        }
        let ids: Vec<&str> = variants.split(',').filter(|v| !v.is_empty()).collect();
        let combination = entry.combination(&ids).map_err(|e| match e {
            machine_db::PickError::NoWorkArea => "No work area for this choice.".to_owned(),
            other @ machine_db::PickError::NotOnePerAxis(_) => other.to_string(),
        })?;
        let machine = family
            .profile_from(&combination)
            .map_err(|e| e.to_string())?;
        let (id, machine) = self
            .new_own_machine(family, machine, random, now_ms)
            .ok_or_else(|| "No free name for the machine.".to_owned())?;
        // The vendor's `$n` are GRBL settings: no other controller reads them (MS16).
        let mut settings = String::new();
        if matches!(combination.controller(), Some("grbl" | "grblhal")) {
            for (number, value) in &combination.values.settings {
                use std::fmt::Write as _;
                let _ = writeln!(settings, "${number}={}", value.v.0);
            }
        }
        Ok(Picked {
            id,
            machine,
            settings,
        })
    }

    /// The vendor's `$n` values become changed rows of the Settings tab of the new machine; only
    /// Write sends them (criterion 18, MS16). Session-only, like the pane.
    fn load_vendor_settings(&mut self, id: &str, settings: &str) {
        if !settings.is_empty() {
            let _ = self.machine_settings_load(id, settings);
        }
    }

    /// Pick in the Machines tab (criterion 18): the choice `variants` of the entry `entry_id` as the
    /// maker's own machine of `family` in one step "Add machine"; no page changes. The new id.
    ///
    /// # Errors
    /// The reason, for an unknown or unpickable entry or a choice without a work area.
    pub fn add_machine_from_database(
        &mut self,
        family: &str,
        entry_id: &str,
        variants: &str,
        random: [u8; 16],
        now_ms: i64,
    ) -> Result<String, String> {
        let family = Family::of_key(family).ok_or_else(|| "No such machine kind.".to_owned())?;
        let picked = self.picked_from(family, entry_id, variants, random, now_ms)?;
        let Picked {
            id,
            machine,
            settings,
        } = picked;
        self.machine_step(MachineStep::Add, None, |this| this.store_machine(machine));
        self.load_vendor_settings(&id, &settings);
        Ok(id)
    }

    /// Pick in the Add page group (criterion 18): the machine and a new page with its work area in
    /// one History step, which History names as the family's Add page ("Add laser page", "Add CNC
    /// page"). The new page's id; the page is active.
    ///
    /// # Errors
    /// The reason, for an unknown or unpickable entry, a choice without a work area, a process that
    /// is off, or a page the document refuses (nothing is made then).
    pub fn add_page_with_database_machine(
        &mut self,
        process: &str,
        entry_id: &str,
        variants: &str,
        random: [u8; 16],
        now_ms: i64,
    ) -> Result<String, String> {
        let family = Family::of_process(process)
            .filter(|f| f.database_kind().is_some())
            .ok_or_else(|| "The database has no machines of this kind.".to_owned())?;
        if !self.process_enabled(process) {
            return Err("This kind of page is switched off.".to_owned());
        }
        let label = curvyo_ui_core::manifest(process)
            .and_then(|m| m.workbench().map(|w| w.label))
            .ok_or_else(|| "This kind of page is switched off.".to_owned())?;
        let Picked {
            id,
            machine,
            settings,
        } = self.picked_from(family, entry_id, variants, random, now_ms)?;
        let batch = match &machine {
            Predefined::Laser(_) => curvyo_document_core::ADD_OUTPUT_PAGE_COMMIT_LABEL,
            Predefined::Cnc(_) => curvyo_cnc_core::ADD_PAGE_COMMIT_LABEL,
            _ => return Err("The database has no machines of this kind.".to_owned()),
        };
        let mut added: Option<Page> = None;
        let mut write = |d: &curvyo_document_core::Document| {
            added = match &machine {
                Predefined::Laser(p) => {
                    super::super::manufacturing::add_laser_page_in(d, process, label, p)
                }
                Predefined::Cnc(p) => super::super::cnc::add_cnc_page_in(d, p),
                _ => None,
            };
            added.is_some()
        };
        let page = PageBatch {
            alone: batch,
            with_records: batch,
            write: &mut write,
        };
        let stored = machine.clone();
        let step = self.machine_step_adding_page(MachineStep::Add, page, move |this| {
            this.store_machine(stored);
        });
        let page = added
            .filter(|_| step)
            .ok_or_else(|| "The page was refused.".to_owned())?;
        match family {
            Family::Laser => self.remember_machine_pick(&id),
            _ => self.manufacturing.machine.remember(process, &id),
        }
        self.activate_page(&page.id);
        self.load_vendor_settings(&id, &settings);
        Ok(page.id)
    }
}
