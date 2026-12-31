//! The commands of a laser page's output (ADR 0065 §1, ADR 0064 §11, `specs/0029` criteria 2,
//! 27, 28, 38; `specs/0118` O1, O2): its three process registers and the export step.

use loro::{LoroMap, LoroValue, ValueOrContainer};

use crate::BoxAnchor;
use crate::document::{Document, OBJECTS_TREE};
use crate::manufacturing_codec::{KEY_PROCESS, string};
use crate::operation::OperationError;
use crate::operation_codec::KEY_OP_OUTPUT;
use crate::operation_settings_commands::SettingsWrite;
use crate::path_model::NodeId;

/// The label of the fixture jobs' material pick (criterion 2, Frage 221 B).
pub const SET_FIXTURE_MATERIAL_COMMIT_LABEL: &str = "set_fixture_material";
/// The label of Start set to Machine origin (criterion 38).
pub const SET_START_MACHINE_ORIGIN_COMMIT_LABEL: &str = "set_start_machine_origin";
/// The label of Start set to Head position (criterion 38).
pub const SET_START_HEAD_POSITION_COMMIT_LABEL: &str = "set_start_head_position";
/// The label of Start set to Home, then machine origin (criterion 38).
pub const SET_START_HOME_THEN_ORIGIN_COMMIT_LABEL: &str = "set_start_home_then_origin";
/// The label of Start set to User origin (`specs/0118` criterion 30).
pub const SET_START_USER_ORIGIN_COMMIT_LABEL: &str = "set_start_user_origin";
/// The label of Start set to Stored point (`specs/0140` criterion 12).
pub const SET_START_STORED_POINT_COMMIT_LABEL: &str = "set_start_stored_point";
/// The label of the stored point Start names being picked (`specs/0140` criterion 12).
pub const SET_START_POINT_COMMIT_LABEL: &str = "set_start_point";
/// The label of the pressed anchor: `set_anchor_<spelling>` with the spellings of
/// `BoxAnchor::key`, and [`SET_ANCHOR_NONE_COMMIT_LABEL`] for none (`specs/0140` criterion 11).
pub const SET_ANCHOR_COMMIT_LABELS: [(&str, &str); 9] = [
    ("top_left", "set_anchor_top_left"),
    ("top_centre", "set_anchor_top_centre"),
    ("top_right", "set_anchor_top_right"),
    ("left_middle", "set_anchor_left_middle"),
    ("centre", "set_anchor_centre"),
    ("right_middle", "set_anchor_right_middle"),
    ("bottom_left", "set_anchor_bottom_left"),
    ("bottom_centre", "set_anchor_bottom_centre"),
    ("bottom_right", "set_anchor_bottom_right"),
];
/// The label of the anchor released.
pub const SET_ANCHOR_NONE_COMMIT_LABEL: &str = "set_anchor_none";
/// The label of the user origin stored with Start User origin (`specs/0118` criterion 29).
pub const SET_USER_ORIGIN_COMMIT_LABEL: &str = "set_user_origin";
/// The label of the user origin typed in the X, Y row (`specs/0118` W43), its own step "User origin".
pub const TYPE_USER_ORIGIN_COMMIT_LABEL: &str = "type_user_origin";
/// The largest distance of a user origin from the machine origin on either axis, in µm (10 m).
pub const USER_ORIGIN_LIMIT_UM: i64 = 10_000_000;
/// The label of the Reference marks switched on (`specs/x0k2-continue-job` criterion 35).
pub const REFERENCE_MARKS_ON_COMMIT_LABEL: &str = "reference_marks_on";
/// The label of the Reference marks switched off.
pub const REFERENCE_MARKS_OFF_COMMIT_LABEL: &str = "reference_marks_off";
/// The label of a moved reference mark (criterion 36).
pub const MOVE_REFERENCE_MARK_COMMIT_LABEL: &str = "move_reference_mark";
/// The labels of the page's reference points (`specs/0140-laser-positioning` criteria 9, 10): the
/// typed Add point, Store position, Rename, Set here and Delete, one step each.
pub const ADD_PAGE_POINT_COMMIT_LABEL: &str = "add_page_point";
/// See [`ADD_PAGE_POINT_COMMIT_LABEL`].
pub const STORE_PAGE_POINT_COMMIT_LABEL: &str = "store_page_point";
/// See [`ADD_PAGE_POINT_COMMIT_LABEL`].
pub const RENAME_PAGE_POINT_COMMIT_LABEL: &str = "rename_page_point";
/// See [`ADD_PAGE_POINT_COMMIT_LABEL`].
pub const SET_PAGE_POINT_COMMIT_LABEL: &str = "set_page_point";
/// See [`ADD_PAGE_POINT_COMMIT_LABEL`].
pub const DELETE_PAGE_POINT_COMMIT_LABEL: &str = "delete_page_point";
/// The label of a fixture's origin copied into a page's reference points (`specs/0140` criterion 14).
pub const USE_FIXTURE_POINT_COMMIT_LABEL: &str = "use_fixture_point";
/// The label of the export step (criterion 28).
pub const EXPORT_JOB_COMMIT_LABEL: &str = "export_job";
/// The label of the send step (`specs/0125` criterion S10).
pub const SEND_JOB_COMMIT_LABEL: &str = "send_job";

/// The register field of the fixture jobs' material id.
const FIXTURE_MATERIAL_FIELD: &str = "fixture_material";
/// The register field of Start.
const START_FIELD: &str = "start";
/// The register field of the user origin (`specs/0118` O1).
const USER_ORIGIN_FIELD: &str = "user_origin_um";
/// The spelling of Start User origin.
const USER_ORIGIN_START: &str = "user_origin";
/// The stored spellings of Start with their labels, in the pick's order (ADR 0065 §2).
const STARTS: [(&str, &str); 4] = [
    ("machine_origin", SET_START_MACHINE_ORIGIN_COMMIT_LABEL),
    ("head_position", SET_START_HEAD_POSITION_COMMIT_LABEL),
    ("home_then_origin", SET_START_HOME_THEN_ORIGIN_COMMIT_LABEL),
    (USER_ORIGIN_START, SET_START_USER_ORIGIN_COMMIT_LABEL),
];

/// The stored form of the user origin `point`.
fn origin_value(point: [i64; 2]) -> LoroValue {
    LoroValue::from(vec![LoroValue::I64(point[0]), LoroValue::I64(point[1])])
}

/// The Start register once its value is `start`: what is stored besides the value (the pressed
/// anchor, a point link) stays, so picking a value never drops the anchor (`specs/0140` criterion
/// 11, UX LP23). The plain spelling stays the form while nothing else is stored, so old files stay
/// byte-identical; a damaged or absent register is rewritten as the plain spelling.
pub(crate) fn start_register_value(
    stored: Option<&serde_json::Value>,
    start: &str,
) -> serde_json::Value {
    let mut object = match stored {
        Some(serde_json::Value::Object(object)) => object.clone(),
        _ => serde_json::Map::new(),
    };
    let readable =
        |anchor: &serde_json::Value| anchor.as_str().and_then(BoxAnchor::from_key).is_some();
    if object.get("anchor").is_some_and(|anchor| !readable(anchor)) {
        object.remove("anchor");
    }
    object.insert("start".to_owned(), serde_json::Value::from(start));
    if object.len() == 1 {
        serde_json::Value::from(start)
    } else {
        serde_json::Value::Object(object)
    }
}

/// Whether `value` is a readable user origin: two integers within the limit.
fn readable_origin(value: Option<&ValueOrContainer>) -> bool {
    let Some(ValueOrContainer::Value(LoroValue::List(items))) = value else {
        return false;
    };
    items.len() == 2
        && items
            .iter()
            .all(|item| matches!(item, LoroValue::I64(n) if n.abs() <= USER_ORIGIN_LIMIT_UM))
}

impl Document {
    /// The meta map of the manufacturing `id` and the key `x.<process>.<field>` of its register.
    pub(crate) fn output_register(
        &self,
        id: NodeId,
        field: &str,
    ) -> Result<(LoroMap, String), OperationError> {
        let node = self.manufacturing_node(id)?;
        let meta = self
            .loro()
            .get_tree(OBJECTS_TREE)
            .get_meta(node)
            .map_err(|_| OperationError::NoSuchManufacturing)?;
        let key = format!(
            "x.{}.{field}",
            string(&meta, KEY_PROCESS).unwrap_or_default()
        );
        Ok((meta, key))
    }

    /// Writes the process register `x.<process>.<field>` of the manufacturing `id` as the plain
    /// value `value`, one atomic register (`None` deletes it), in one step `label` (ADR 0033 §3;
    /// the CNC tool list of `specs/0161-cnc-output` `adrs.md` CN2). `Ok(false)` when it is
    /// already stored.
    ///
    /// # Errors
    /// [`OperationError::NoSuchManufacturing`] when `id` names no live manufacturing.
    pub fn set_process_register(
        &self,
        id: NodeId,
        field: &str,
        value: Option<&serde_json::Value>,
        label: &str,
    ) -> Result<bool, OperationError> {
        let value = value.map(crate::manufacturing_codec::loro_of);
        self.write_output_register(id, field, value, label)
    }

    /// Writes several registers `(field, value)` of the page in one step `label` (a `None` value
    /// deletes the register): a page point's edit and the Start link that follows it undo
    /// together. `Ok(false)` when every register already holds its value.
    ///
    /// # Errors
    /// [`OperationError::NoSuchManufacturing`].
    pub fn set_process_registers(
        &self,
        id: NodeId,
        writes: &[(&str, Option<&serde_json::Value>)],
        label: &str,
    ) -> Result<bool, OperationError> {
        let mut changed = false;
        for (field, value) in writes {
            let (meta, key) = self.output_register(id, field)?;
            let value = value.map(crate::manufacturing_codec::loro_of);
            let stored = match meta.get(&key) {
                Some(ValueOrContainer::Value(value)) => Some(value),
                Some(ValueOrContainer::Container(_)) => Some(LoroValue::Null),
                None => None,
            };
            if stored == value {
                continue;
            }
            match value {
                Some(value) => meta.insert(&key, value),
                None => meta.delete(&key),
            }
            .map_err(|_| OperationError::NoSuchManufacturing)?;
            changed = true;
        }
        if changed {
            self.commit_with_label(label);
        }
        Ok(changed)
    }

    /// The save refresh of process registers (ADR 0054 §3, `specs/0160-embroidery` `adrs.md`
    /// EM24: a page's fabric values last seen): writes each `(manufacturing, field, value)` as
    /// [`Document::set_process_register`] does, all in one commit with the reserved label of the
    /// material refresh, which is no step of the stacks and no row of the history list.
    /// `Ok(false)` when every register already holds its value.
    ///
    /// # Errors
    /// [`OperationError::NoSuchManufacturing`] when an id names no live manufacturing; nothing
    /// is written then.
    pub fn refresh_process_registers(
        &self,
        writes: &[(NodeId, &str, serde_json::Value)],
    ) -> Result<bool, OperationError> {
        let mut targets = Vec::with_capacity(writes.len());
        for (id, field, value) in writes {
            let (meta, key) = self.output_register(*id, field)?;
            targets.push((meta, key, crate::manufacturing_codec::loro_of(value)));
        }
        let mut changed = false;
        self.commit_reserved(crate::history::LABEL_REFRESH_MATERIAL_NUMBERS, |_| {
            for (meta, key, value) in targets {
                let stored = match meta.get(&key) {
                    Some(ValueOrContainer::Value(stored)) => Some(stored),
                    _ => None,
                };
                if stored.as_ref() != Some(&value) && meta.insert(&key, value).is_ok() {
                    changed = true;
                }
            }
        });
        Ok(changed)
    }

    /// Writes `value` (`None` deletes the register) in one step `label`; `Ok(false)` when it is
    /// already stored.
    fn write_output_register(
        &self,
        id: NodeId,
        field: &str,
        value: Option<LoroValue>,
        label: &str,
    ) -> Result<bool, OperationError> {
        let (meta, key) = self.output_register(id, field)?;
        let stored = match meta.get(&key) {
            Some(ValueOrContainer::Value(value)) => Some(value),
            Some(ValueOrContainer::Container(_)) => Some(LoroValue::Null),
            None => None,
        };
        if stored == value {
            return Ok(false);
        }
        match value {
            Some(value) => meta.insert(&key, value),
            None => meta.delete(&key),
        }
        .map_err(|_| OperationError::NoSuchManufacturing)?;
        self.commit_with_label(label);
        Ok(true)
    }

    /// Writes the fixture jobs' material pick `x.<process>.fixture_material` of the laser page
    /// `manufacturing` (a material id; `None` removes the pick) in one step "Pick fixture
    /// material". The id is opaque here; the laser extension reads it (ADR 0065 §1).
    ///
    /// # Errors
    /// [`OperationError::NoSuchManufacturing`].
    pub fn set_fixture_material(
        &self,
        manufacturing: NodeId,
        material: Option<&str>,
    ) -> Result<bool, OperationError> {
        self.write_output_register(
            manufacturing,
            FIXTURE_MATERIAL_FIELD,
            material.map(LoroValue::from),
            SET_FIXTURE_MATERIAL_COMMIT_LABEL,
        )
    }

    /// Writes Start `x.<process>.start` (`"machine_origin"`, `"head_position"`,
    /// `"home_then_origin"` or `"user_origin"`) in one step "Start: `<option>`"; `Ok(false)` when
    /// it already holds that spelling. A damaged stored value differs from every spelling, so a
    /// pick rewrites it.
    ///
    /// # Errors
    /// [`OperationError::BadStart`] for another spelling, [`OperationError::NoUserOrigin`] for
    /// `"user_origin"` without a readable stored point, [`OperationError::NoSuchManufacturing`].
    pub fn set_start(&self, manufacturing: NodeId, start: &str) -> Result<bool, OperationError> {
        let (value, label) = STARTS
            .into_iter()
            .find(|(spelling, _)| *spelling == start)
            .ok_or(OperationError::BadStart)?;
        if value == USER_ORIGIN_START {
            let (meta, key) = self.output_register(manufacturing, USER_ORIGIN_FIELD)?;
            if !readable_origin(meta.get(&key).as_ref()) {
                return Err(OperationError::NoUserOrigin);
            }
        }
        let (_, key) = self.output_register(manufacturing, START_FIELD)?;
        let stored = self
            .manufacturing(manufacturing)
            .ok_or(OperationError::NoSuchManufacturing)?
            .process_values;
        let next = start_register_value(stored.get(&key), value);
        self.write_output_register(
            manufacturing,
            START_FIELD,
            Some(crate::manufacturing_codec::loro_of(&next)),
            label,
        )
    }

    /// Stores `point` (µm of the job file's coordinates) as the page's user origin
    /// `x.<process>.user_origin_um` and Start `"user_origin"` in one step "Set origin here"
    /// (`specs/0118` criterion 29, O2), so one undo takes both back; `Ok(false)` when both are
    /// already stored.
    ///
    /// # Errors
    /// [`OperationError::BadUserOrigin`] beyond [`USER_ORIGIN_LIMIT_UM`] on either axis,
    /// [`OperationError::NoSuchManufacturing`].
    pub fn set_user_origin(
        &self,
        manufacturing: NodeId,
        point: [i64; 2],
    ) -> Result<bool, OperationError> {
        self.store_user_origin(manufacturing, point, SET_USER_ORIGIN_COMMIT_LABEL)
    }

    /// The typed X, Y pair of the User origin row: what [`Self::set_user_origin`] stores, as its
    /// own step "User origin" (`specs/0118` W43).
    ///
    /// # Errors
    /// As [`Self::set_user_origin`].
    pub fn type_user_origin(
        &self,
        manufacturing: NodeId,
        point: [i64; 2],
    ) -> Result<bool, OperationError> {
        self.store_user_origin(manufacturing, point, TYPE_USER_ORIGIN_COMMIT_LABEL)
    }

    fn store_user_origin(
        &self,
        manufacturing: NodeId,
        point: [i64; 2],
        label: &str,
    ) -> Result<bool, OperationError> {
        if point.iter().any(|n| n.abs() > USER_ORIGIN_LIMIT_UM) {
            return Err(OperationError::BadUserOrigin);
        }
        let (meta, origin_key) = self.output_register(manufacturing, USER_ORIGIN_FIELD)?;
        let (_, start_key) = self.output_register(manufacturing, START_FIELD)?;
        let value = origin_value(point);
        let registers = self
            .manufacturing(manufacturing)
            .ok_or(OperationError::NoSuchManufacturing)?
            .process_values;
        let start = crate::manufacturing_codec::loro_of(&start_register_value(
            registers.get(&start_key),
            USER_ORIGIN_START,
        ));
        let stored = |key: &str| match meta.get(key) {
            Some(ValueOrContainer::Value(value)) => Some(value),
            _ => None,
        };
        if stored(&origin_key) == Some(value.clone()) && stored(&start_key) == Some(start.clone()) {
            return Ok(false);
        }
        meta.insert(&origin_key, value)
            .and_then(|()| meta.insert(&start_key, start))
            .map_err(|_| OperationError::NoSuchManufacturing)?;
        self.commit_with_label(label);
        Ok(true)
    }

    /// The export or send step (criterion 28 a, b; ADR 0064 §11; `0125` S10), labelled `label`
    /// ([`EXPORT_JOB_COMMIT_LABEL`] or [`SEND_JOB_COMMIT_LABEL`]): switches Output off
    /// on every fixture job of `fixture_jobs_off` and writes the refreshed stored numbers
    /// `refreshed`, in one history step. An id that names no live fixture job or operation (gone
    /// while the save dialog was open) is skipped. Whether anything was written; nothing is
    /// committed when nothing differs.
    pub fn export_job(
        &self,
        label: &str,
        fixture_jobs_off: &[NodeId],
        refreshed: &[SettingsWrite],
    ) -> bool {
        let jobs: Vec<LoroMap> = fixture_jobs_off
            .iter()
            .filter_map(|&id| self.job_meta(id).ok().map(|(meta, _)| meta))
            .filter(|meta| {
                matches!(
                    meta.get(KEY_OP_OUTPUT),
                    Some(ValueOrContainer::Value(LoroValue::Bool(true)))
                )
            })
            .collect();
        let (metas, writes): (Vec<LoroMap>, Vec<SettingsWrite>) = refreshed
            .iter()
            .filter_map(|write| {
                self.writable_operation_meta(write.operation)
                    .ok()
                    .map(|meta| (meta, write.clone()))
            })
            .unzip();
        let mut changed = false;
        for meta in &jobs {
            changed |= meta.insert(KEY_OP_OUTPUT, false).is_ok();
        }
        changed |= Self::write_settings(&metas, &writes);
        if changed {
            self.commit_with_label(label);
        }
        changed
    }
}

#[cfg(test)]
#[path = "laser_output_commands_tests.rs"]
mod tests;
