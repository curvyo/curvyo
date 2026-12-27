//! The commands that write the settings registers `op_settings` and `op_options` of laser
//! operations (ADR 0054 §3, ADR 0056 §6; `specs/0028` criteria 24 to 27, `specs/0111` criteria 20,
//! 24); the values are made by the laser extension, which decides every rule.

use loro::{LoroMap, LoroValue, ValueOrContainer};

use crate::document::{Document, ROOT_MAP};
use crate::history::LABEL_REFRESH_MATERIAL_NUMBERS;
use crate::manufacturing_codec::{json_of, write_plain_map};
use crate::operation::OperationError;
use crate::operation_codec::{KEY_OP_OPTIONS, KEY_OP_SETTINGS, grid_switch};
use crate::path_model::NodeId;

/// The label of a material pick (criteria 25, 27).
pub const USE_MATERIAL_COMMIT_LABEL: &str = "use_material";
/// The label of a material pick over all operations of a page (`specs/0150` criterion 31).
pub const USE_MATERIAL_ALL_COMMIT_LABEL: &str = "use_material_all";
/// The label of "Own numbers" over all operations of a page (`specs/0150` criterion 34).
pub const USE_OWN_NUMBERS_ALL_COMMIT_LABEL: &str = "use_own_numbers_all";
/// The page register that holds the default material id (`specs/0150` adrs.md decision 9).
const DEFAULT_MATERIAL_FIELD: &str = "default_material";
/// The label of a pick pick: the operation follows another pick of its material
/// (`specs/0146` criterion 13).
pub const USE_PICK_COMMIT_LABEL: &str = "use_pick";
/// The label of a typed number (criterion 24).
pub const EDIT_OPERATION_SETTINGS_COMMIT_LABEL: &str = "edit_operation_settings";
/// The label of Reset to material (criterion 24).
pub const RESET_TO_MATERIAL_COMMIT_LABEL: &str = "reset_to_material";
/// The label of Scale power on one operation's head mismatch (`specs/qg91-machine-heads` criterion
/// 19).
pub const SCALE_POWER_COMMIT_LABEL: &str = "scale_power";
/// The label of Scale all over every mismatching operation (`specs/qg91-machine-heads` criterion
/// 20).
pub const SCALE_ALL_COMMIT_LABEL: &str = "scale_all";
/// The label of an operation's Air flow edit (`specs/qg91-machine-heads` criterion 36).
pub const EDIT_AIR_FLOW_COMMIT_LABEL: &str = "edit_air_flow";
/// The label of an operation's Output pick or level (`specs/bkdk` S2b-C1).
pub const EDIT_OUTPUT_COMMIT_LABEL: &str = "edit_output";
/// The label of Own numbers in the pick (criterion 25).
pub const USE_OWN_NUMBERS_COMMIT_LABEL: &str = "use_own_numbers";
/// The label of a set edit, a set removal or a thickness change of a material (criterion 22).
pub const EDIT_MATERIAL_COMMIT_LABEL: &str = "edit_material";
/// The label of a material rename (criterion 20).
pub const RENAME_MATERIAL_COMMIT_LABEL: &str = "rename_material";
/// The label of a material delete (criterion 21).
pub const DELETE_MATERIAL_COMMIT_LABEL: &str = "delete_material";
/// The label of Add material in the Materials tab (`specs/0112` criterion 17).
pub const ADD_MATERIAL_COMMIT_LABEL: &str = "add_material";
/// The label of adding a set (`specs/0112` criteria 20, 21).
pub const ADD_MATERIAL_SET_COMMIT_LABEL: &str = "add_material_set";
/// The label of deleting a set (`specs/0112` UX G11).
pub const DELETE_MATERIAL_SET_COMMIT_LABEL: &str = "delete_material_set";
/// The label of taking a pick off a test's cell (`specs/0146` criterion 3).
pub const UNMARK_PICK_COMMIT_LABEL: &str = "unmark_pick";
/// The label of marking a cell of a test with a pick kind (`specs/0112` criterion 24, `0146`
/// criterion 2); the key kept from the best cell.
pub const JUDGE_TEST_COMMIT_LABEL: &str = "judge_test";
/// The label of a test's note (`specs/0112` criterion 26).
pub const EDIT_TEST_NOTE_COMMIT_LABEL: &str = "edit_test_note";
/// The label of adding a test's photo (`specs/0112` criterion 27).
pub const SET_TEST_PHOTO_COMMIT_LABEL: &str = "set_test_photo";
/// The label of cropping a test's photo (`specs/0112` criterion 27).
pub const CROP_TEST_PHOTO_COMMIT_LABEL: &str = "crop_test_photo";
/// The label of removing a test's photo (`specs/0112` criterion 27).
pub const REMOVE_TEST_PHOTO_COMMIT_LABEL: &str = "remove_test_photo";
/// The label of deleting a test (`specs/0112` criterion 25).
pub const DELETE_TEST_COMMIT_LABEL: &str = "delete_test";

/// The label of a field edit in the Machines tab (ADR 0098 decision 4).
pub const EDIT_MACHINE_COMMIT_LABEL: &str = "edit_machine";
/// The label of "+ Machine" in the Machines tab.
pub const ADD_MACHINE_COMMIT_LABEL: &str = "add_machine";
/// The label of Duplicate in the Machines tab.
pub const DUPLICATE_MACHINE_COMMIT_LABEL: &str = "duplicate_machine";
/// The label of a rename in the Machines tab.
pub const RENAME_MACHINE_COMMIT_LABEL: &str = "rename_machine";
/// The label of a delete in the Machines tab.
pub const DELETE_MACHINE_COMMIT_LABEL: &str = "delete_machine";

/// The root register a material edit writes so its step exists also when no operation points to
/// the material (ADR 0054 §3): `{ id, modified }`. Nothing reads it; every build keeps it.
pub(crate) const KEY_MATERIAL_EDIT: &str = "x.curvyo.laser.material_edit";

/// A step that writes the settings of operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsStep {
    /// Use material.
    UseMaterial,
    /// Use pick.
    UsePick,
    /// Edit settings.
    EditSettings,
    /// Reset to material.
    ResetToMaterial,
    /// Use own numbers.
    UseOwnNumbers,
    /// Scale power (`specs/qg91-machine-heads` criterion 19).
    ScalePower,
    /// Scale all (`specs/qg91-machine-heads` criterion 20).
    ScaleAll,
    /// Edit air flow (`specs/qg91-machine-heads` criterion 36).
    EditAirFlow,
    /// Edit output (`specs/bkdk-canonical-machine-interface` S2b-C1).
    EditOutput,
}

impl SettingsStep {
    const fn label(self) -> &'static str {
        match self {
            Self::UseMaterial => USE_MATERIAL_COMMIT_LABEL,
            Self::UsePick => USE_PICK_COMMIT_LABEL,
            Self::EditSettings => EDIT_OPERATION_SETTINGS_COMMIT_LABEL,
            Self::ResetToMaterial => RESET_TO_MATERIAL_COMMIT_LABEL,
            Self::UseOwnNumbers => USE_OWN_NUMBERS_COMMIT_LABEL,
            Self::ScalePower => SCALE_POWER_COMMIT_LABEL,
            Self::ScaleAll => SCALE_ALL_COMMIT_LABEL,
            Self::EditAirFlow => EDIT_AIR_FLOW_COMMIT_LABEL,
            Self::EditOutput => EDIT_OUTPUT_COMMIT_LABEL,
        }
    }
}

/// A material edit made in this project (ADR 0055 §9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialStep {
    /// Edit material.
    EditMaterial,
    /// Rename material.
    RenameMaterial,
    /// Delete material.
    DeleteMaterial,
    /// Add material.
    AddMaterial,
    /// Add set.
    AddSet,
    /// Delete set.
    DeleteSet,
    /// Mark pick.
    JudgeTest,
    /// Unmark pick.
    UnmarkPick,
    /// Edit note.
    EditTestNote,
    /// Add photo.
    SetTestPhoto,
    /// Crop photo.
    CropTestPhoto,
    /// Remove photo.
    RemoveTestPhoto,
    /// Delete test.
    DeleteTest,
}

impl MaterialStep {
    const fn label(self) -> &'static str {
        match self {
            Self::EditMaterial => EDIT_MATERIAL_COMMIT_LABEL,
            Self::RenameMaterial => RENAME_MATERIAL_COMMIT_LABEL,
            Self::DeleteMaterial => DELETE_MATERIAL_COMMIT_LABEL,
            Self::AddMaterial => ADD_MATERIAL_COMMIT_LABEL,
            Self::AddSet => ADD_MATERIAL_SET_COMMIT_LABEL,
            Self::DeleteSet => DELETE_MATERIAL_SET_COMMIT_LABEL,
            Self::JudgeTest => JUDGE_TEST_COMMIT_LABEL,
            Self::UnmarkPick => UNMARK_PICK_COMMIT_LABEL,
            Self::EditTestNote => EDIT_TEST_NOTE_COMMIT_LABEL,
            Self::SetTestPhoto => SET_TEST_PHOTO_COMMIT_LABEL,
            Self::CropTestPhoto => CROP_TEST_PHOTO_COMMIT_LABEL,
            Self::RemoveTestPhoto => REMOVE_TEST_PHOTO_COMMIT_LABEL,
            Self::DeleteTest => DELETE_TEST_COMMIT_LABEL,
        }
    }
}

/// A machine record edit made in the Machines tab (ADR 0098 decision 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachineStep {
    /// A field of the record.
    Edit,
    /// "+ Machine".
    Add,
    /// Duplicate.
    Duplicate,
    /// Rename.
    Rename,
    /// Delete.
    Delete,
}

impl MachineStep {
    /// The commit label of the step.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Edit => EDIT_MACHINE_COMMIT_LABEL,
            Self::Add => ADD_MACHINE_COMMIT_LABEL,
            Self::Duplicate => DUPLICATE_MACHINE_COMMIT_LABEL,
            Self::Rename => RENAME_MACHINE_COMMIT_LABEL,
            Self::Delete => DELETE_MACHINE_COMMIT_LABEL,
        }
    }
}

/// The new `op_settings` of one operation, as plain values; `None` removes it.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsWrite {
    /// The operation.
    pub operation: NodeId,
    /// Its new value.
    pub value: Option<serde_json::Map<String, serde_json::Value>>,
}

/// The register `key` as plain values, `None` when absent or not a plain map.
pub(crate) fn stored_at(meta: &LoroMap, key: &str) -> Option<serde_json::Value> {
    match meta.get(key)? {
        ValueOrContainer::Value(value) => json_of(&value),
        ValueOrContainer::Container(_) => None,
    }
}

impl Document {
    /// The meta maps of the operations of `writes`, each a live operation that is no grid row.
    fn settings_targets(&self, writes: &[SettingsWrite]) -> Result<Vec<LoroMap>, OperationError> {
        writes
            .iter()
            .map(|write| self.writable_operation_meta(write.operation))
            .collect()
    }

    /// The meta map of the live operation `id`, refused for a grid row.
    pub(crate) fn writable_operation_meta(&self, id: NodeId) -> Result<LoroMap, OperationError> {
        let meta = self.operation_meta(id)?;
        if grid_switch(&meta) != Some(false) {
            return Err(OperationError::GridRow);
        }
        Ok(meta)
    }

    /// Writes each value that differs from the stored one, uncommitted; whether any did.
    pub(crate) fn write_settings(metas: &[LoroMap], writes: &[SettingsWrite]) -> bool {
        let mut changed = false;
        for (meta, write) in metas.iter().zip(writes) {
            let now = stored_at(meta, KEY_OP_SETTINGS);
            match &write.value {
                Some(value)
                    if now.as_ref().and_then(serde_json::Value::as_object) != Some(value) =>
                {
                    write_plain_map(meta, KEY_OP_SETTINGS, value);
                    changed = true;
                }
                None if meta.get(KEY_OP_SETTINGS).is_some() => {
                    let _ = meta.delete(KEY_OP_SETTINGS);
                    changed = true;
                }
                _ => {}
            }
        }
        changed
    }

    /// Writes the settings of one or several operations in one history step `step`. `Ok(false)`
    /// and nothing written when every value is already stored.
    ///
    /// # Errors
    /// [`OperationError::NoSuchOperation`] when an id names no live operation;
    /// [`OperationError::GridRow`] for a test grid row, which has no settings (ADR 0054 §4).
    pub fn write_operation_settings(
        &self,
        step: SettingsStep,
        writes: &[SettingsWrite],
    ) -> Result<bool, OperationError> {
        let metas = self.settings_targets(writes)?;
        if !Self::write_settings(&metas, writes) {
            return Ok(false);
        }
        self.commit_with_label(step.label());
        Ok(true)
    }

    /// Writes the settings `writes` and the whole `op_options` maps `options` of operations in one
    /// history step `step` (`specs/qg91-machine-heads` criteria 19, 20: Scale power converts the
    /// powers of `op_settings` and an Image operation's lowest power of `op_options` together).
    /// `Ok(false)` and nothing written when every value is already stored.
    ///
    /// # Errors
    /// As [`Document::write_operation_settings`]; nothing is written then.
    pub fn write_operation_settings_and_options(
        &self,
        step: SettingsStep,
        writes: &[SettingsWrite],
        options: &[(NodeId, serde_json::Map<String, serde_json::Value>)],
    ) -> Result<bool, OperationError> {
        let metas = self.settings_targets(writes)?;
        let option_metas = options
            .iter()
            .map(|(id, _)| self.writable_operation_meta(*id))
            .collect::<Result<Vec<_>, _>>()?;
        let mut changed = Self::write_settings(&metas, writes);
        for (meta, (_, value)) in option_metas.iter().zip(options) {
            let now = stored_at(meta, KEY_OP_OPTIONS);
            if now.as_ref().and_then(serde_json::Value::as_object) != Some(value) {
                write_plain_map(meta, KEY_OP_OPTIONS, value);
                changed = true;
            }
        }
        if !changed {
            return Ok(false);
        }
        self.commit_with_label(step.label());
        Ok(true)
    }

    /// The pick "Material for all operations" (`specs/0150` criteria 31, 34; `adrs.md` decision
    /// 11): the settings `writes` and the page register `x.<process>.default_material` of the
    /// laser page `manufacturing` (`None` deletes it) in one history step, so one undo returns
    /// both. The step is "Use material for all operations" with a default, "Use own numbers for
    /// all operations" without. `Ok(false)` and nothing written when nothing differs.
    ///
    /// # Errors
    /// [`OperationError::NoSuchManufacturing`]; as [`Document::write_operation_settings`]. Nothing
    /// is written then.
    pub fn use_material_for_all(
        &self,
        manufacturing: NodeId,
        default: Option<&str>,
        writes: &[SettingsWrite],
    ) -> Result<bool, OperationError> {
        let metas = self.settings_targets(writes)?;
        let (page, key) = self.output_register(manufacturing, DEFAULT_MATERIAL_FIELD)?;
        let stored = match page.get(&key) {
            Some(ValueOrContainer::Value(value)) => Some(value),
            Some(ValueOrContainer::Container(_)) => Some(LoroValue::Null),
            None => None,
        };
        let wanted = default.map(LoroValue::from);
        let mut changed = Self::write_settings(&metas, writes);
        if stored != wanted {
            match wanted {
                Some(value) => page.insert(&key, value),
                None => page.delete(&key),
            }
            .map_err(|_| OperationError::NoSuchManufacturing)?;
            changed = true;
        }
        if !changed {
            return Ok(false);
        }
        self.commit_with_label(if default.is_some() {
            USE_MATERIAL_ALL_COMMIT_LABEL
        } else {
            USE_OWN_NUMBERS_ALL_COMMIT_LABEL
        });
        Ok(true)
    }

    /// Writes the whole `op_options` map `value` of the operation `operation` in one history step
    /// "Edit settings" (ADR 0056 §6: one commit per field or toggle). `Ok(false)` and nothing
    /// written when it is already stored.
    ///
    /// # Errors
    /// [`OperationError::NoSuchOperation`] when the id names no live operation;
    /// [`OperationError::GridRow`] for a test grid row.
    pub fn write_operation_options(
        &self,
        operation: NodeId,
        value: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<bool, OperationError> {
        let meta = self.writable_operation_meta(operation)?;
        let now = stored_at(&meta, KEY_OP_OPTIONS);
        if now.as_ref().and_then(serde_json::Value::as_object) == Some(value) {
            return Ok(false);
        }
        write_plain_map(&meta, KEY_OP_OPTIONS, value);
        self.commit_with_label(EDIT_OPERATION_SETTINGS_COMMIT_LABEL);
        Ok(true)
    }

    /// The document part of a material edit made in this project (ADR 0054 §3, ADR 0055 §9): the
    /// root marker `x.curvyo.laser.material_edit` = `{ id, modified }` and the refreshed settings of
    /// every operation that points to the material, in one history step `step`. The stored
    /// `modified` is at least one more than the last marker's, so every edit is a step.
    ///
    /// # Errors
    /// As [`Document::write_operation_settings`]; nothing is written then.
    pub fn commit_material_edit(
        &self,
        step: MaterialStep,
        material_id: &str,
        modified: u64,
        refreshed: &[SettingsWrite],
    ) -> Result<(), OperationError> {
        let metas = self.settings_targets(refreshed)?;
        Self::write_settings(&metas, refreshed);
        self.write_edit_marker(material_id, modified);
        self.commit_with_label(step.label());
        Ok(())
    }

    /// The document part of a machine record edit in the Machines tab (ADR 0098 decision 4, the
    /// marker generalised): the root marker `{ id, modified }` of [`Self::commit_material_edit`]
    /// with the record's id, in one history step `step`.
    pub fn commit_machine_edit(&self, step: MachineStep, record_id: &str, modified: u64) {
        self.write_edit_marker(record_id, modified);
        self.commit_with_label(step.label());
    }

    /// Writes the root marker, uncommitted. It only makes the step exist: it moves on past the
    /// stored one, so an edit in the same whole second as the last one (a delete right after an
    /// edit) is a step too.
    fn write_edit_marker(&self, id: &str, modified: u64) {
        let last = self
            .material_edit_marker()
            .and_then(|m| m.get("modified").and_then(serde_json::Value::as_u64));
        let modified = last.map_or(modified, |last| modified.max(last.saturating_add(1)));
        let mut marker = serde_json::Map::new();
        marker.insert("id".to_owned(), id.into());
        marker.insert("modified".to_owned(), modified.into());
        write_plain_map(&self.loro().get_map(ROOT_MAP), KEY_MATERIAL_EDIT, &marker);
    }

    /// The save refresh (Frage 187 C, ADR 0054 §3): writes the refreshed settings as one commit
    /// with the reserved label `refresh_material_numbers`, which is no step of the stacks and no
    /// row of the history list. Nothing is committed when nothing differs; `Ok(false)` then.
    ///
    /// # Errors
    /// As [`Document::write_operation_settings`]; nothing is written then.
    pub fn refresh_material_numbers(
        &self,
        refreshed: &[SettingsWrite],
    ) -> Result<bool, OperationError> {
        let metas = self.settings_targets(refreshed)?;
        let mut changed = false;
        self.commit_reserved(LABEL_REFRESH_MATERIAL_NUMBERS, |_| {
            changed = Self::write_settings(&metas, refreshed);
        });
        Ok(changed)
    }

    /// The root marker of the last material edit, as plain values (for tests and the goldens).
    #[must_use]
    pub fn material_edit_marker(&self) -> Option<serde_json::Value> {
        match self.loro().get_map(ROOT_MAP).get(KEY_MATERIAL_EDIT)? {
            ValueOrContainer::Value(value @ LoroValue::Map(_)) => json_of(&value),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "operation_settings_commands_tests.rs"]
mod tests;
