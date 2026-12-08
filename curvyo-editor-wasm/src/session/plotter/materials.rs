//! The maker's cutter materials inside a session (`specs/0159-cutting-plotter` criteria 56, 57,
//! 63, `adrs.md` L1 to L3, PL21): the records of kind `cutter` in `materials/`, the damaged and
//! newer ones listed, and the Materials tab's commands on a plotter page, each one step whose
//! record texts the library journal keeps (`0028` criterion 32).

use curvyo_cutter_core::{
    CutterMaterial, CutterSet, Field, MachineTie, MaterialError, MaterialSpeed, MaterialTool,
    OutputFormat, Passes, SetSource, design_space_setting, edit_set, material_name,
    read_material_record, thickness_of, write_material_record,
};
use curvyo_document_core::{Direction, MachineStep};
use curvyo_laser_core::library::reorder_family;
use curvyo_laser_core::new_record_id;
use curvyo_library_core::{record_file_name, record_id};

use super::super::Session;
use super::super::library_journal::{RecordKind, RecordTexts};
use super::super::materials::{MaterialWrite, now_ms};

/// A cutter material record that did not read: listed once, never offered in a pick.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::session) struct SkippedCutter {
    /// The record id.
    pub(in crate::session) id: String,
    /// The reason line: the damage, or "Needs a newer Curvyo".
    pub(in crate::session) reason: String,
}

/// The maker's cutter materials as read, in file order, and the ones skipped.
#[derive(Debug, Default)]
pub(in crate::session) struct CutterMaterialLibrary {
    /// The materials that read.
    pub(in crate::session) own: Vec<CutterMaterial>,
    /// The damaged and newer records.
    pub(in crate::session) skipped: Vec<SkippedCutter>,
}

impl CutterMaterialLibrary {
    /// Reads every cutter material of the host's `(file name, text)` pairs of `materials/`;
    /// another family's record is skipped silently (L1).
    pub(in crate::session) fn load(files: &[(String, String)]) -> Self {
        let mut records: Vec<&(String, String)> = files
            .iter()
            .filter(|(name, _)| record_id(name).is_some())
            .collect();
        records.sort_by(|a, b| a.0.cmp(&b.0));
        let mut library = Self::default();
        for (name, text) in records {
            match read_material_record(name, text) {
                Ok(material) => library.own.push(material),
                Err(MaterialError::OtherFamily) => {}
                Err(error) => library.skipped.push(SkippedCutter {
                    id: record_id(name).unwrap_or_default().to_owned(),
                    reason: error.to_string(),
                }),
            }
        }
        library
    }

    /// The material `id`.
    pub(in crate::session) fn find(&self, id: &str) -> Option<&CutterMaterial> {
        self.own.iter().find(|m| m.id == id)
    }

    /// Adds or replaces the material of its id; a skipped record of that id goes.
    pub(in crate::session) fn put(&mut self, material: CutterMaterial) {
        self.skipped.retain(|s| s.id != material.id);
        match self.own.iter_mut().find(|m| m.id == material.id) {
            Some(slot) => *slot = material,
            None => self.own.push(material),
        }
    }

    /// Takes the material `id` out; whether it was there.
    pub(in crate::session) fn remove(&mut self, id: &str) -> bool {
        let before = self.own.len();
        self.own.retain(|m| m.id != id);
        before != self.own.len()
    }

    /// Whether a file in `materials/` holds the cutter material `id`, read or skipped.
    pub(in crate::session) fn on_file(&self, id: &str) -> bool {
        self.find(id).is_some() || self.skipped.iter().any(|s| s.id == id)
    }

    /// The record text of the material `id`.
    pub(in crate::session) fn text(&self, id: &str) -> Option<String> {
        self.find(id).map(write_material_record)
    }

    /// The materials in the shared `material-order.json` order (L3), the others after them in
    /// file order.
    pub(in crate::session) fn ordered(&self, order: &[String]) -> Vec<&CutterMaterial> {
        let mut own: Vec<&CutterMaterial> = self.own.iter().collect();
        own.sort_by_key(|m| order.iter().position(|o| *o == m.id).unwrap_or(usize::MAX));
        own
    }
}

/// The step names of the plotter Materials tab (`ux-notes.md` 21.1).
const ADD_MATERIAL: &str = "Add material";
const RENAME_MATERIAL: &str = "Rename material";
const EDIT_MATERIAL: &str = "Edit material";
const ADD_SET: &str = "Add set";
const DELETE_SET: &str = "Delete set";
const DELETE_MATERIAL: &str = "Delete material";

impl Session {
    /// The `modified` a cutter material edit stores now.
    pub(in crate::session) fn cutter_now(&self) -> i64 {
        i64::try_from(now_ms(self)).unwrap_or(i64::MAX)
    }

    /// The machine of the active plotter page, as a material ties it.
    fn plotter_machine(&self) -> Option<(MachineTie, OutputFormat)> {
        let page = self.active_plotter()?;
        let id = page.copy.id.clone()?;
        Some((
            MachineTie {
                id,
                name: page.copy.values.name.clone(),
            },
            page.copy.values.output_format,
        ))
    }

    /// The cutter materials of the active page's machine in the tab's order (criterion 56).
    pub(in crate::session) fn page_cutter_materials(&self) -> Vec<&CutterMaterial> {
        let machine = self.active_plotter().and_then(|p| p.copy.id);
        self.cutter_materials_of(machine.as_deref())
    }

    /// The cutter materials of the machine `machine` in the tab's order.
    pub(in crate::session) fn cutter_materials_of(
        &self,
        machine: Option<&str>,
    ) -> Vec<&CutterMaterial> {
        let Some(machine) = machine else {
            return Vec::new();
        };
        self.manufacturing
            .plotter
            .materials
            .ordered(self.materials.library().order())
            .into_iter()
            .filter(|m| m.machine.id.as_str() == machine)
            .collect()
    }

    /// Writes `material` to the library and queues its record.
    pub(in crate::session) fn put_cutter_material(&mut self, material: CutterMaterial) {
        let text = write_material_record(&material);
        let id = material.id.clone();
        self.manufacturing.plotter.materials.put(material);
        self.materials.queue(MaterialWrite::Write { id, text });
    }

    /// The ids and texts of every cutter material.
    fn cutter_texts(&self) -> Vec<(String, String)> {
        self.manufacturing
            .plotter
            .materials
            .own
            .iter()
            .map(|m| (m.id.clone(), write_material_record(m)))
            .collect()
    }

    /// Runs `body`, a record edit of the plotter Materials tab, as one step `name` (the Fabrics
    /// tab's mechanism): the root marker makes the step, the journal keeps every text `body`
    /// changed. Nothing is recorded when no record changed.
    pub(in crate::session) fn cutter_step<R>(
        &mut self,
        step: MachineStep,
        name: &str,
        body: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let before = self.cutter_texts();
        let result = body(self);
        let after = self.cutter_texts();
        let mut records: Vec<RecordTexts> = Vec::new();
        for (id, text) in &before {
            let now = after.iter().find(|(a, _)| a == id).map(|(_, t)| t.clone());
            if now.as_ref() != Some(text) {
                records.push(RecordTexts {
                    id: id.clone(),
                    name: String::new(),
                    before: Some(text.clone()),
                    after: now,
                });
            }
        }
        for (id, text) in &after {
            if !before.iter().any(|(b, _)| b == id) {
                records.push(RecordTexts {
                    id: id.clone(),
                    name: String::new(),
                    before: None,
                    after: Some(text.clone()),
                });
            }
        }
        let Some(last) = records.last().map(|r| r.id.clone()) else {
            return result;
        };
        for record in &mut records {
            let text = record.after.as_deref().or(record.before.as_deref());
            record.name = text
                .and_then(|t| read_material_record(&record_file_name(&record.id), t).ok())
                .map(|m| m.name)
                .unwrap_or_default();
        }
        let modified = now_ms(self);
        self.recording_named(name.to_owned(), |this| {
            this.document.commit_machine_edit(step, &last, modified);
        });
        if let Some(target) = self.history.stack.undo_target() {
            self.library_journal.record(
                target.step,
                RecordKind::CutterMaterial,
                records,
                Vec::new(),
            );
        }
        self.refresh_cutter_links();
        result
    }

    /// New material on a plotter page (criterion 56): `typed` name and optional thickness, for
    /// the page's machine, one step "Add material". The new id.
    ///
    /// # Errors
    /// The field message; empty off a plotter page.
    pub fn add_cutter_material(
        &mut self,
        typed: &str,
        thickness: &str,
        random: [u8; 16],
    ) -> Result<String, String> {
        let (machine, _) = self.plotter_machine().ok_or_else(String::new)?;
        let name = material_name(typed)?;
        let thickness = thickness_of(thickness)?;
        let material = CutterMaterial {
            id: new_record_id(random),
            modified: self.cutter_now(),
            name,
            machine,
            thickness,
            design_space_setting: String::new(),
            sets: Vec::new(),
            tests: Vec::new(),
        };
        let id = material.id.clone();
        self.cutter_step(MachineStep::Add, ADD_MATERIAL, |this| {
            this.put_cutter_material(material);
        });
        Ok(id)
    }

    /// Runs `edit` on a copy of the material `id` and, when it changed, writes it as one step
    /// `name`. Whether it changed.
    fn edit_cutter_material_with(
        &mut self,
        id: &str,
        step: MachineStep,
        name: &str,
        edit: impl FnOnce(&mut CutterMaterial) -> Result<(), String>,
    ) -> Result<bool, String> {
        let mut material = self
            .manufacturing
            .plotter
            .materials
            .find(id)
            .cloned()
            .ok_or_else(String::new)?;
        let before = material.clone();
        edit(&mut material)?;
        if material == before {
            return Ok(false);
        }
        material.modified = self.cutter_now().max(before.modified.saturating_add(1));
        self.cutter_step(step, name, |this| this.put_cutter_material(material));
        Ok(true)
    }

    /// Renames the material `id`, one step "Rename material". Whether it changed.
    ///
    /// # Errors
    /// The name message; empty for an unknown id.
    pub fn rename_cutter_material(&mut self, id: &str, typed: &str) -> Result<bool, String> {
        let name = material_name(typed)?;
        self.edit_cutter_material_with(id, MachineStep::Rename, RENAME_MATERIAL, |m| {
            m.name = name;
            Ok(())
        })
    }

    /// Sets a value of the material `id` to the typed `text` (UX 21.1), one step "Edit
    /// material": `thickness_mm`, `design_space_setting`, or `<tool>.<field>` of a set
    /// (`drag_knife.pressure`, `.speed`, `.passes`; Speed checked against the page machine's Max
    /// speed). Every operation linked to it runs with the new numbers in the same frame.
    ///
    /// # Errors
    /// The field message; empty for an unknown id, key or set.
    pub fn edit_cutter_material(
        &mut self,
        id: &str,
        key: &str,
        text: &str,
    ) -> Result<bool, String> {
        let max_speed = self
            .active_plotter()
            .map(|p| p.copy.values.max_speed)
            .ok_or_else(String::new)?;
        self.edit_cutter_material_with(id, MachineStep::Edit, EDIT_MATERIAL, |m| {
            match key {
                "thickness_mm" => m.thickness = thickness_of(text)?,
                "design_space_setting" => m.design_space_setting = design_space_setting(text)?,
                _ => {
                    let (tool, field) = key.split_once('.').ok_or_else(String::new)?;
                    let tool = MaterialTool::parse(tool).ok_or_else(String::new)?;
                    let field = Field::parse(field).ok_or_else(String::new)?;
                    let set = m.set_of(tool).ok_or_else(String::new)?;
                    let edited = edit_set(set, field, text, max_speed)?;
                    if edited.pressure != set.pressure
                        || edited.speed != set.speed
                        || edited.passes != set.passes
                    {
                        m.put_set(edited);
                    }
                }
            }
            Ok(())
        })
    }

    /// "+ Set" (UX 21.1): a set of `tool` with the page machine's default numbers, source Typed,
    /// one step "Add set". Whether it was added (a tool has one set).
    pub fn add_cutter_set(&mut self, id: &str, tool: &str) -> bool {
        let Some(tool) = MaterialTool::parse(tool) else {
            return false;
        };
        let Some(values) = self.active_plotter().map(|p| p.copy.values) else {
            return false;
        };
        let Some(speed) = MaterialSpeed::new(u64::from(values.default_speed.get())) else {
            return false;
        };
        let set = CutterSet {
            tool,
            pressure: values.default_pressure,
            speed,
            passes: Passes::ONE,
            source: SetSource::Typed,
        };
        self.edit_cutter_material_with(id, MachineStep::Edit, ADD_SET, |m| {
            if m.set_of(tool).is_some() {
                return Err(String::new());
            }
            m.sets.push(set);
            Ok(())
        })
        .unwrap_or(false)
    }

    /// The set's armed trash: the set of `tool` goes, one step "Delete set".
    pub fn delete_cutter_set(&mut self, id: &str, tool: &str) -> bool {
        let Some(tool) = MaterialTool::parse(tool) else {
            return false;
        };
        self.edit_cutter_material_with(id, MachineStep::Edit, DELETE_SET, |m| {
            m.sets.retain(|s| s.tool != tool);
            Ok(())
        })
        .unwrap_or(false)
    }

    /// Deletes the material `id`, a damaged one included, one step "Delete material"; linked
    /// operations keep the numbers last seen. Whether it was deleted.
    pub fn delete_cutter_material(&mut self, id: &str) -> bool {
        let skipped = self
            .manufacturing
            .plotter
            .materials
            .skipped
            .iter()
            .any(|s| s.id == id);
        if skipped {
            self.manufacturing
                .plotter
                .materials
                .skipped
                .retain(|s| s.id != id);
            self.materials
                .queue(MaterialWrite::Remove { id: id.to_owned() });
            return true;
        }
        self.cutter_step(MachineStep::Delete, DELETE_MATERIAL, |this| {
            let gone = this.manufacturing.plotter.materials.remove(id);
            if gone {
                this.materials
                    .queue(MaterialWrite::Remove { id: id.to_owned() });
            }
            gone
        })
    }

    /// Moves the material `id` to `index` of the page machine's rows (Up, Down, drag; L3): a list
    /// preference in the shared `material-order.json`, no step. Whether it moved.
    pub fn move_cutter_material(&mut self, id: &str, index: usize) -> bool {
        let rows: Vec<String> = self
            .page_cutter_materials()
            .iter()
            .map(|m| m.id.clone())
            .collect();
        let laser = self.materials.library();
        let fabrics = &self.manufacturing.embroidery.fabrics;
        let cutter = &self.manufacturing.plotter.materials;
        let Some(order) = reorder_family(laser.order(), &rows, id, index, |other| {
            laser.on_file(other)
                || fabrics.on_file(other)
                || cutter.on_file(other)
                || self.manufacturing.cnc.materials.on_file(other)
        }) else {
            return false;
        };
        let moved: Vec<String> = cutter
            .ordered(&order)
            .iter()
            .filter(|m| rows.contains(&m.id))
            .map(|m| m.id.clone())
            .collect();
        if moved == rows {
            return false;
        }
        self.materials.set_order(order);
        true
    }

    /// The cutter material records of an undone or redone Materials-tab step written back, each
    /// when it still is what the step left; else the notice (the materials rule).
    pub(in crate::session) fn revert_cutter_records(
        &mut self,
        direction: Direction,
        name: &str,
        records: &mut [RecordTexts],
    ) -> Option<String> {
        let undo = direction == Direction::Undo;
        let current = records.iter().all(|r| {
            let expected = if undo { &r.after } else { &r.before };
            self.manufacturing.plotter.materials.text(&r.id) == *expected
        });
        if !current {
            let done = if undo { "undone" } else { "redone" };
            return Some(format!(
                "{name} changed since; the material was not {done}."
            ));
        }
        let now = self.cutter_now();
        for record in records.iter_mut() {
            let earlier = if undo { &record.before } else { &record.after };
            let file = record_file_name(&record.id);
            match earlier.as_deref().map(|t| read_material_record(&file, t)) {
                Some(Ok(mut material)) => {
                    let old = self
                        .manufacturing
                        .plotter
                        .materials
                        .find(&record.id)
                        .map_or(0, |m| m.modified);
                    material.modified = now.max(old.saturating_add(1)).max(material.modified);
                    self.put_cutter_material(material);
                }
                Some(Err(_)) => {}
                None => {
                    if self.manufacturing.plotter.materials.remove(&record.id) {
                        self.materials.queue(MaterialWrite::Remove {
                            id: record.id.clone(),
                        });
                    }
                }
            }
            let text = self.manufacturing.plotter.materials.text(&record.id);
            if undo {
                record.before = text;
            } else {
                record.after = text;
            }
        }
        None
    }
}
