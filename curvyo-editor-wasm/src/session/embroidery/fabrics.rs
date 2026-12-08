//! The maker's fabric library inside a session (`specs/0160-embroidery` criteria 94 to 96, 100,
//! 101, `adrs.md` EM24): the own fabric records of kind `embroidery` in `materials/`, the damaged
//! and newer ones listed, and the Fabrics tab's commands, each one step whose record texts the
//! library journal keeps (`0028` criterion 32).

use curvyo_document_core::{Direction, MachineStep};
use curvyo_embroidery_core::{
    Fabric, FabricError, WOVEN_COTTON, builtin_fabric, fabric_name, read_fabric_record,
    write_fabric_record,
};
use curvyo_laser_core::library::reorder_family;
use curvyo_laser_core::new_record_id;
use curvyo_library_core::{record_file_name, record_id};

use super::super::Session;
use super::super::library_journal::{RecordKind, RecordTexts};
use super::super::materials::{MaterialWrite, now_ms};

/// A fabric record that did not read: listed once, never offered in the pick (criterion 101).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::session) struct SkippedFabric {
    /// The record id.
    pub(in crate::session) id: String,
    /// The reason line: the damage, or "Needs a newer Curvyo".
    pub(in crate::session) reason: String,
}

/// The maker's fabrics as read, in file order, and the ones skipped.
#[derive(Debug, Default)]
pub(in crate::session) struct FabricLibrary {
    /// The own fabrics.
    pub(in crate::session) own: Vec<Fabric>,
    /// The damaged and newer records.
    pub(in crate::session) skipped: Vec<SkippedFabric>,
}

impl FabricLibrary {
    /// Reads every fabric of the host's `(file name, text)` pairs of `materials/`; another
    /// family's record is skipped silently.
    pub(in crate::session) fn load(files: &[(String, String)]) -> Self {
        let mut records: Vec<&(String, String)> = files
            .iter()
            .filter(|(name, _)| record_id(name).is_some())
            .collect();
        records.sort_by(|a, b| a.0.cmp(&b.0));
        let mut library = Self::default();
        for (name, text) in records {
            let id = record_id(name).unwrap_or_default().to_owned();
            match read_fabric_record(name, text) {
                Ok(fabric) => library.own.push(fabric),
                Err(FabricError::OtherFamily) => {}
                Err(error) => library.skipped.push(SkippedFabric {
                    id,
                    reason: error.to_string(),
                }),
            }
        }
        library
    }

    /// The own fabric `id`.
    pub(in crate::session) fn find(&self, id: &str) -> Option<&Fabric> {
        self.own.iter().find(|f| f.id == id)
    }

    /// Adds or replaces the own fabric of its id; a skipped record of that id goes.
    pub(in crate::session) fn put(&mut self, fabric: Fabric) {
        self.skipped.retain(|s| s.id != fabric.id);
        match self.own.iter_mut().find(|f| f.id == fabric.id) {
            Some(slot) => *slot = fabric,
            None => self.own.push(fabric),
        }
    }

    /// Takes the own fabric `id` out; whether it was there.
    pub(in crate::session) fn remove(&mut self, id: &str) -> bool {
        let before = self.own.len();
        self.own.retain(|f| f.id != id);
        before != self.own.len()
    }

    /// Whether a file in `materials/` holds the fabric `id`, read or skipped.
    pub(in crate::session) fn on_file(&self, id: &str) -> bool {
        self.find(id).is_some() || self.skipped.iter().any(|s| s.id == id)
    }

    /// The own fabrics in the shared `material-order.json` order (`specs/0159` L3), the ones it
    /// does not list after them in file order.
    pub(in crate::session) fn ordered(&self, order: &[String]) -> Vec<&Fabric> {
        let mut own: Vec<&Fabric> = self.own.iter().collect();
        own.sort_by_key(|f| order.iter().position(|o| *o == f.id).unwrap_or(usize::MAX));
        own
    }

    /// The record text of the own fabric `id`.
    pub(in crate::session) fn text(&self, id: &str) -> Option<String> {
        self.find(id).map(write_fabric_record)
    }
}

/// The step names of the Fabrics tab (`ux-notes.md` 22.1, 22.2).
const ADD_FABRIC: &str = "Add fabric";
const DUPLICATE_FABRIC: &str = "Duplicate fabric";
const RENAME_FABRIC: &str = "Rename fabric";
const EDIT_FABRIC: &str = "Edit fabric";
const DELETE_FABRIC: &str = "Delete fabric";
const SAVE_FABRIC: &str = "Save fabric to library";

/// "`name` copy", cut so it keeps 60 characters.
fn copy_name(name: &str) -> String {
    let stem: String = name.chars().take(60 - " copy".len()).collect();
    format!("{stem} copy")
}

impl Session {
    /// The fabric `id`: a built-in or the maker's.
    pub(in crate::session) fn fabric(&self, id: &str) -> Option<Fabric> {
        builtin_fabric(id).or_else(|| self.manufacturing.embroidery.fabrics.find(id).cloned())
    }

    /// The `modified` a fabric edit stores now.
    fn fabric_now(&self) -> i64 {
        i64::try_from(now_ms(self)).unwrap_or(i64::MAX)
    }

    /// Writes the own fabric `fabric` to the library and queues its record.
    pub(in crate::session) fn put_fabric(&mut self, fabric: Fabric) {
        let text = write_fabric_record(&fabric);
        let id = fabric.id.clone();
        self.manufacturing.embroidery.fabrics.put(fabric);
        self.materials.queue(MaterialWrite::Write { id, text });
    }

    /// The own fabrics in the Fabrics tab's order.
    pub(in crate::session) fn ordered_fabrics(&self) -> Vec<&Fabric> {
        self.manufacturing
            .embroidery
            .fabrics
            .ordered(self.materials.library().order())
    }

    /// Moves the own fabric `id` to `index` of the own fabrics (UX 22.1, `specs/0159` L3): a list
    /// preference in the shared `material-order.json`, no step; every other id keeps its place.
    /// Whether it moved.
    pub fn move_fabric(&mut self, id: &str, index: usize) -> bool {
        let rows: Vec<String> = self
            .ordered_fabrics()
            .iter()
            .map(|f| f.id.clone())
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
        let moved: Vec<String> = fabrics
            .ordered(&order)
            .iter()
            .map(|f| f.id.clone())
            .collect();
        if moved == rows {
            return false;
        }
        self.materials.set_order(order);
        true
    }

    /// The ids and texts of every own fabric.
    fn fabric_texts(&self) -> Vec<(String, String)> {
        self.manufacturing
            .embroidery
            .fabrics
            .own
            .iter()
            .map(|f| (f.id.clone(), write_fabric_record(f)))
            .collect()
    }

    /// Runs `body`, a record edit of the Fabrics tab, as one step `name` (the Machines tab's
    /// mechanism, ADR 0098 decision 4): the root marker makes the step, the journal keeps every
    /// fabric text `body` changed; then the pages that use a fabric take its values last seen.
    /// Nothing is recorded when no record changed.
    fn fabric_step<R>(
        &mut self,
        step: MachineStep,
        name: &str,
        body: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let before = self.fabric_texts();
        let result = body(self);
        let after = self.fabric_texts();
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
                .and_then(|t| read_fabric_record(&record_file_name(&record.id), t).ok())
                .map(|f| f.name)
                .unwrap_or_default();
        }
        let modified = now_ms(self);
        self.recording_named(name.to_owned(), |this| {
            this.document.commit_machine_edit(step, &last, modified);
        });
        if let Some(target) = self.history.stack.undo_target() {
            self.library_journal
                .record(target.step, RecordKind::Fabric, records, Vec::new());
        }
        self.refresh_fabric_links();
        result
    }

    /// New fabric (criterion 94, UX E38): an own fabric named `typed` with Woven cotton's
    /// values, one step "Add fabric". The new id.
    ///
    /// # Errors
    /// The name message.
    pub fn add_fabric(&mut self, typed: &str, random: [u8; 16]) -> Result<String, String> {
        let name = fabric_name(typed)?;
        let fabric = Fabric {
            id: new_record_id(random),
            modified: self.fabric_now(),
            name,
            values: WOVEN_COTTON.values,
        };
        let id = fabric.id.clone();
        self.fabric_step(MachineStep::Add, ADD_FABRIC, |this| this.put_fabric(fabric));
        Ok(id)
    }

    /// Duplicate (criterion 94, UX M14): an own copy of the fabric `id`, built-in or own, named
    /// "`<name>` copy", one step "Duplicate fabric". The new id.
    pub fn duplicate_fabric(&mut self, id: &str, random: [u8; 16]) -> Option<String> {
        let mut fabric = self.fabric(id)?;
        fabric.id = new_record_id(random);
        fabric.name = copy_name(&fabric.name);
        fabric.modified = self.fabric_now();
        let new = fabric.id.clone();
        self.fabric_step(MachineStep::Duplicate, DUPLICATE_FABRIC, |this| {
            this.put_fabric(fabric);
        });
        Some(new)
    }

    /// Renames the own fabric `id`, one step "Rename fabric". Whether it changed.
    ///
    /// # Errors
    /// The name message; empty for a built-in or an unknown id.
    pub fn rename_fabric(&mut self, id: &str, typed: &str) -> Result<bool, String> {
        let mut fabric = self
            .manufacturing
            .embroidery
            .fabrics
            .find(id)
            .cloned()
            .ok_or_else(String::new)?;
        let name = fabric_name(typed)?;
        if name == fabric.name {
            return Ok(false);
        }
        fabric.name = name;
        fabric.modified = self.fabric_now();
        self.fabric_step(MachineStep::Rename, RENAME_FABRIC, |this| {
            this.put_fabric(fabric);
        });
        Ok(true)
    }

    /// Sets the value `key` of the own fabric `id` to the typed `text` (criterion 95), one step
    /// "Edit fabric"; every page that uses it sews with the new value in the same frame.
    ///
    /// # Errors
    /// The field message; empty for a built-in, an unknown id or key.
    pub fn edit_fabric(&mut self, id: &str, key: &str, text: &str) -> Result<bool, String> {
        let mut fabric = self
            .manufacturing
            .embroidery
            .fabrics
            .find(id)
            .cloned()
            .ok_or_else(String::new)?;
        let values = fabric.values.edit(key, text)?;
        if values == fabric.values {
            return Ok(false);
        }
        fabric.values = values;
        fabric.modified = self.fabric_now();
        self.fabric_step(MachineStep::Edit, EDIT_FABRIC, |this| {
            this.put_fabric(fabric);
        });
        Ok(true)
    }

    /// Deletes the own fabric `id`, one step "Delete fabric"; pages that use it keep its values
    /// and show the stored state (criterion 100). Whether it was deleted.
    pub fn delete_fabric(&mut self, id: &str) -> bool {
        self.fabric_step(MachineStep::Delete, DELETE_FABRIC, |this| {
            let gone = this.manufacturing.embroidery.fabrics.remove(id);
            if gone {
                this.materials
                    .queue(MaterialWrite::Remove { id: id.to_owned() });
            }
            gone
        })
    }

    /// Save to library (criterion 100): the active page's missing fabric becomes an own fabric
    /// again with its id and the values last seen, in one step. Whether it was saved.
    pub fn save_fabric_to_library(&mut self) -> bool {
        let Some(link) = self.active_embroidery().and_then(|p| p.fabric) else {
            return false;
        };
        if link.live.is_some() || record_id(&record_file_name(&link.link.id)).is_none() {
            return false;
        }
        let fabric = Fabric {
            id: link.link.id.clone(),
            modified: self.fabric_now().max(link.link.modified.saturating_add(1)),
            name: link.link.name.clone(),
            values: link.link.values,
        };
        self.fabric_step(MachineStep::Add, SAVE_FABRIC, |this| {
            this.put_fabric(fabric);
        });
        true
    }

    /// The fabric records of an undone or redone Fabrics-tab step written back, each when it
    /// still is what the step left; else the notice (the materials rule).
    pub(in crate::session) fn revert_fabric_records(
        &mut self,
        direction: Direction,
        name: &str,
        records: &mut [RecordTexts],
    ) -> Option<String> {
        let undo = direction == Direction::Undo;
        let current = records.iter().all(|r| {
            let expected = if undo { &r.after } else { &r.before };
            self.manufacturing.embroidery.fabrics.text(&r.id) == *expected
        });
        if !current {
            let done = if undo { "undone" } else { "redone" };
            return Some(format!("{name} changed since; the fabric was not {done}."));
        }
        let now = self.fabric_now();
        for record in records.iter_mut() {
            let earlier = if undo { &record.before } else { &record.after };
            let file = record_file_name(&record.id);
            match earlier.as_deref().map(|t| read_fabric_record(&file, t)) {
                Some(Ok(mut fabric)) => {
                    // Newer than the text it replaces, so other devices take it (`0116`).
                    let old = self
                        .manufacturing
                        .embroidery
                        .fabrics
                        .find(&record.id)
                        .map_or(0, |f| f.modified);
                    fabric.modified = now.max(old.saturating_add(1)).max(fabric.modified);
                    self.put_fabric(fabric);
                }
                Some(Err(_)) => {}
                None => {
                    if self.manufacturing.embroidery.fabrics.remove(&record.id) {
                        self.materials.queue(MaterialWrite::Remove {
                            id: record.id.clone(),
                        });
                    }
                }
            }
            let text = self.manufacturing.embroidery.fabrics.text(&record.id);
            if undo {
                record.before = text;
            } else {
                record.after = text;
            }
        }
        self.refresh_fabric_links();
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_copy_keeps_60_characters() {
        assert_eq!(super::copy_name("Knit (T-shirt)"), "Knit (T-shirt) copy");
        assert_eq!(super::copy_name(&"x".repeat(60)).chars().count(), 60);
    }
}
