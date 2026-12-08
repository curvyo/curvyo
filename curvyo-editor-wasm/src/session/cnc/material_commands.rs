//! The Materials group's commands on the maker's CNC material library (`specs/hhhm-cnc-materials`
//! criteria 4, 20, `ux-notes.md` 1 to 3, 13): add, Duplicate, rename, edit, delete, Save to
//! library and the page's Material, each one step
//! whose record texts the library journal keeps (`0028` criterion 32).

use curvyo_cnc_core::{
    CncMaterial, DEFAULT_MATERIAL, MATERIAL_COPY_FIELD, MATERIAL_FIELD, SAFE_RANGE_FIELD,
    SafeRange, read_cnc_material_record, write_cnc_material_record,
};
use curvyo_document_core::{Direction, MachineStep};
use curvyo_laser_core::new_record_id;
use curvyo_library_core::record_file_name;
use serde_json::Value;

use super::super::Session;
use super::super::library_journal::{RecordKind, RecordTexts};
use super::super::materials::{MaterialWrite, now_ms};

/// The step names (`ux-notes.md` 8).
const ADD_MATERIAL: &str = "Add material";
const DUPLICATE_MATERIAL: &str = "Duplicate material";
const RENAME_MATERIAL: &str = "Rename material";
const EDIT_MATERIAL: &str = "Edit material";
const DELETE_MATERIAL: &str = "Delete material";
const SAVE_TO_LIBRARY: &str = "Save to library";
const USE_MATERIAL: &str = "Use material";
const USE_MATERIAL_LABEL: &str = "use_cnc_material";
const SAFE_RANGE_STEP: &str = "Safe range";
const SAFE_RANGE_LABEL: &str = "cnc_safe_range";

/// The records `before` and `after` differ in, as the journal keeps them.
fn changed_records(before: &[(String, String)], after: &[(String, String)]) -> Vec<RecordTexts> {
    let find = |list: &[(String, String)], id: &str| {
        list.iter().find(|(i, _)| i == id).map(|(_, t)| t.clone())
    };
    let mut out: Vec<RecordTexts> = Vec::new();
    for (id, _) in before.iter().chain(after) {
        if out.iter().any(|r| r.id == *id) {
            continue;
        }
        let (was, now) = (find(before, id), find(after, id));
        if was != now {
            let text = now.as_deref().or(was.as_deref());
            let name = text
                .and_then(|t| read_cnc_material_record(&record_file_name(id), t).ok())
                .map(|m| m.name)
                .unwrap_or_default();
            out.push(RecordTexts {
                id: id.clone(),
                name,
                before: was,
                after: now,
            });
        }
    }
    out
}

impl Session {
    /// The `modified` a material edit stores now.
    fn cnc_material_now(&self) -> i64 {
        i64::try_from(now_ms(self)).unwrap_or(i64::MAX)
    }

    /// Writes `material` to the library and queues its record.
    fn put_cnc_material(&mut self, material: CncMaterial) {
        let text = write_cnc_material_record(&material);
        let id = material.id.clone();
        self.manufacturing.cnc.materials.put(material);
        self.materials.queue(MaterialWrite::Write { id, text });
    }

    /// Takes the material `id` out of the library and queues the removal; whether it was there.
    fn remove_cnc_material_record(&mut self, id: &str) -> bool {
        let gone = self.manufacturing.cnc.materials.remove(id);
        if gone {
            self.materials
                .queue(MaterialWrite::Remove { id: id.to_owned() });
        }
        gone
    }

    /// Runs `body`, a record edit of the Materials group, as one step `name` (the plotter
    /// Materials tab's mechanism): the root marker makes the step, the journal keeps every text
    /// `body` changed, and the pages' stored copies follow in the same step. Nothing is recorded
    /// when no record changed.
    fn cnc_material_step<R>(
        &mut self,
        step: MachineStep,
        name: &str,
        body: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let before = self.manufacturing.cnc.materials.texts();
        let result = body(self);
        let records = changed_records(&before, &self.manufacturing.cnc.materials.texts());
        let Some(last) = records.last().map(|r| r.id.clone()) else {
            return result;
        };
        let modified = now_ms(self);
        self.recording_named(name.to_owned(), |this| {
            this.keeping_read(|this| {
                this.document.commit_machine_edit(step, &last, modified);
            });
            // No write here touches a node of the drawing, so the drawing is not read again.
            this.keeping_read(Self::refresh_cnc_material_copies);
        });
        if let Some(target) = self.history.stack.undo_target() {
            self.library_journal
                .record(target.step, RecordKind::CncMaterial, records, Vec::new());
        }
        result
    }

    /// The own material `id`, cloned.
    fn own_cnc_material(&self, id: &str) -> Result<CncMaterial, String> {
        self.manufacturing
            .cnc
            .materials
            .find(id)
            .cloned()
            .ok_or_else(String::new)
    }

    /// Writes `after`, edited from `before`, as one step `name`. Whether it changed.
    fn put_cnc_material_step(
        &mut self,
        before: &CncMaterial,
        mut after: CncMaterial,
        step: MachineStep,
        name: &str,
    ) -> bool {
        if after == *before {
            return false;
        }
        after.modified = self
            .cnc_material_now()
            .max(before.modified.saturating_add(1));
        self.cnc_material_step(step, name, |this| this.put_cnc_material(after));
        true
    }

    /// "New material" (criterion 4): an own material "Material `<N>`" with Softwood's numbers, one
    /// step "Add material". The new id; empty off a CNC page.
    pub fn add_cnc_material(&mut self, random: [u8; 16]) -> Option<String> {
        self.active_cnc()?;
        let taken = |n: usize| {
            let name = format!("Material {n}");
            self.manufacturing
                .cnc
                .materials
                .own
                .iter()
                .any(|m| m.name == name)
        };
        let n = (1..=self.manufacturing.cnc.materials.own.len() + 1)
            .find(|n| !taken(*n))
            .unwrap_or(1);
        let material = CncMaterial::new(
            &new_record_id(random),
            &format!("Material {n}"),
            self.cnc_material_now(),
        );
        let id = material.id.clone();
        self.cnc_material_step(MachineStep::Add, ADD_MATERIAL, |this| {
            this.put_cnc_material(material);
        });
        Some(id)
    }

    /// F2 or a double-click on own material `id` (criterion 12), one step "Rename material".
    ///
    /// # Errors
    /// The name message; empty for an unknown material.
    pub fn rename_cnc_material(&mut self, id: &str, text: &str) -> Result<bool, String> {
        let before = self.own_cnc_material(id)?;
        if text.trim().is_empty() {
            return Err("Name is 1 to 40 characters.".to_owned());
        }
        let after = before.renamed(text)?;
        Ok(self.put_cnc_material_step(&before, after, MachineStep::Rename, RENAME_MATERIAL))
    }

    /// A field of own material `id` (criteria 1, 14: `cutting_min`, `cutting_max`, `fz_min`,
    /// `fz_max`, `note`, or a whole range as `cutting` or `fz` with "min:max"), one step "Edit
    /// material"; every operation that follows the material runs with it in the same frame.
    ///
    /// # Errors
    /// The range text; empty for an unknown material or field.
    pub fn edit_cnc_material(&mut self, id: &str, field: &str, text: &str) -> Result<bool, String> {
        let before = self.own_cnc_material(id)?;
        let after = before.edit(field, text)?;
        Ok(self.put_cnc_material_step(&before, after, MachineStep::Edit, EDIT_MATERIAL))
    }

    /// Duplicate (Ctrl+D): an own material "`<name>` copy" of own material `id` or of the page's
    /// copy `id`, one step "Duplicate material". The new id.
    pub fn duplicate_cnc_material(&mut self, id: &str, random: [u8; 16]) -> Option<String> {
        let page = self.active_cnc()?;
        let source = self
            .manufacturing
            .cnc
            .materials
            .find_or_starter(id)
            .or_else(|| {
                page.material_copy
                    .as_deref()
                    .filter(|c| c.id == id)
                    .cloned()
            })?;
        let mut copy = source.clone();
        copy.id = new_record_id(random);
        copy.name = format!("{} copy", source.name).chars().take(40).collect();
        copy.modified = self.cnc_material_now();
        let new = copy.id.clone();
        self.cnc_material_step(MachineStep::Duplicate, DUPLICATE_MATERIAL, |this| {
            this.put_cnc_material(copy);
        });
        Some(new)
    }

    /// The page's Safe range slider (criterion 12): the position in whole percent, one step "Safe
    /// range" (a drag or a key run is held by the slider and sent once). Whether it changed.
    pub fn set_cnc_safe_range(&mut self, percent: u32) -> bool {
        let (Some(page), Some(p)) = (self.active_cnc(), SafeRange::new(u64::from(percent))) else {
            return false;
        };
        if p == page.safe_range {
            return false;
        }
        let value = Value::from(p.get());
        // A register write touches no node: the drawing is not read again.
        self.recording_named(SAFE_RANGE_STEP.to_owned(), |this| {
            this.keeping_read(|this| {
                this.document
                    .set_process_register(page.id, SAFE_RANGE_FIELD, Some(&value), SAFE_RANGE_LABEL)
                    .unwrap_or(false)
            })
        })
    }

    /// The armed trash's second press: own material `id` (a damaged record too) leaves the
    /// library, one step "Delete material"; pages that use it keep their copy.
    pub fn remove_cnc_material(&mut self, id: &str) -> bool {
        // The copies take the material's last numbers before it goes.
        self.keeping_read(Self::refresh_cnc_material_copies);
        if self.manufacturing.cnc.materials.find(id).is_none() {
            return self.remove_cnc_material_record(id);
        }
        self.cnc_material_step(MachineStep::Delete, DELETE_MATERIAL, |this| {
            this.remove_cnc_material_record(id)
        })
    }

    /// Save to library of the page's copy `id` (criterion 9): an own material of the same id,
    /// one step "Save to library". Whether it was added.
    pub fn save_cnc_material_to_library(&mut self, id: &str) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        if self.manufacturing.cnc.materials.on_file(id) {
            return false;
        }
        let Some(mut copy) = page.material_copy.map(|c| *c).filter(|c| c.id == id) else {
            return false;
        };
        copy.modified = self.cnc_material_now().max(copy.modified.saturating_add(1));
        self.cnc_material_step(MachineStep::Add, SAVE_TO_LIBRARY, |this| {
            this.put_cnc_material(copy);
        });
        true
    }

    /// The page's Material pick (criteria 4, 5, 9): `name` (empty or "Default" for Default) of a
    /// tool row, or of the CNC material `id`, whose copy the page then stores; one step "Use
    /// material". Whether it changed.
    pub fn use_cnc_material(&mut self, name: &str, id: &str) -> bool {
        let Some(page) = self.active_cnc() else {
            return false;
        };
        let name = name.trim();
        let default = name.is_empty() || name.eq_ignore_ascii_case(DEFAULT_MATERIAL);
        let material = (!default && !id.is_empty())
            .then(|| {
                self.manufacturing
                    .cnc
                    .materials
                    .find_or_starter(id)
                    .or_else(|| {
                        page.material_copy
                            .as_deref()
                            .filter(|c| c.id == id)
                            .cloned()
                    })
            })
            .flatten();
        let value = match (&material, default) {
            (Some(m), _) => Some(Value::from(m.name.as_str())),
            (None, false) => Some(Value::from(name)),
            (None, true) => None,
        };
        let copy = material.as_ref().map(CncMaterial::copy_json);
        let same_copy = copy.as_ref()
            == page
                .material_copy
                .as_deref()
                .map(CncMaterial::copy_json)
                .as_ref();
        if value.as_ref().and_then(Value::as_str) == page.material.as_deref() && same_copy {
            return false;
        }
        // Two register writes touch no node: the drawing is not read again (criterion 70 (b)).
        self.recording_named(USE_MATERIAL.to_owned(), |this| {
            this.keeping_read(|this| {
                this.document.batch(USE_MATERIAL_LABEL, |d| {
                    let name = d.set_process_register(
                        page.id,
                        MATERIAL_FIELD,
                        value.as_ref(),
                        USE_MATERIAL_LABEL,
                    );
                    let copy = d.set_process_register(
                        page.id,
                        MATERIAL_COPY_FIELD,
                        copy.as_ref(),
                        USE_MATERIAL_LABEL,
                    );
                    name.unwrap_or(false) || copy.unwrap_or(false)
                })
            })
        })
    }

    /// The material records of an undone or redone Materials-group step written back, each when
    /// it still is what the step left; else the notice (the materials rule).
    pub(in crate::session) fn revert_cnc_material_records(
        &mut self,
        direction: Direction,
        name: &str,
        records: &mut [RecordTexts],
    ) -> Option<String> {
        let undo = direction == Direction::Undo;
        let library = &self.manufacturing.cnc.materials;
        // The material, not its `modified`: an undo or redo of a later step bumps the clock.
        let rows_of = |id: &str, text: Option<&str>| {
            text.and_then(|t| read_cnc_material_record(&record_file_name(id), t).ok())
                .map(|m| (m.name, m.cutting, m.fz, m.note))
        };
        let current = records.iter().all(|r| {
            let expected = if undo { &r.after } else { &r.before };
            rows_of(&r.id, library.text(&r.id).as_deref()) == rows_of(&r.id, expected.as_deref())
        });
        if !current {
            let done = if undo { "undone" } else { "redone" };
            return Some(format!(
                "{name} changed since; the material was not {done}."
            ));
        }
        let now = self.cnc_material_now();
        for record in records.iter_mut() {
            let earlier = if undo { &record.before } else { &record.after };
            match earlier
                .as_deref()
                .map(|t| read_cnc_material_record(&record_file_name(&record.id), t))
            {
                Some(Ok(mut material)) => {
                    let old = self
                        .manufacturing
                        .cnc
                        .materials
                        .find(&record.id)
                        .map_or(0, |m| m.modified);
                    material.modified = now.max(old.saturating_add(1)).max(material.modified);
                    self.put_cnc_material(material);
                }
                Some(Err(_)) => {}
                None => {
                    self.remove_cnc_material_record(&record.id);
                }
            }
            let text = self.manufacturing.cnc.materials.text(&record.id);
            if undo {
                record.before = text;
            } else {
                record.after = text;
            }
        }
        self.keeping_read(Self::refresh_cnc_material_copies);
        None
    }
}
