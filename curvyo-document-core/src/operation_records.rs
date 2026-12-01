//! The reads and writes of the records an operation keeps for one of its items (`specs/0139`
//! adrs L3, L4; `specs/0166` adrs B3; `specs/0160` criterion 84), each write one history step; the
//! registers stay opaque here.

use std::collections::BTreeMap;

use loro::ValueOrContainer;

use crate::document::Document;
use crate::manufacturing_codec::{json_of, write_plain_map};
use crate::operation::OperationError;
use crate::operation_codec::{MEMBER_PREFIX, grid_switch};
use crate::own_item_registers::{BURN_PREFIX, ItemRecord, RecordWrite};
use crate::path_model::NodeId;

/// The label of a tab added by the Tabs tool (`specs/0139` criterion 12).
pub const ADD_TAB_COMMIT_LABEL: &str = "add_tab";
/// The label of a tab handle drag or key slide.
pub const MOVE_TAB_COMMIT_LABEL: &str = "move_tab";
/// The label of a tab deleted.
pub const DELETE_TAB_COMMIT_LABEL: &str = "delete_tab";
/// The label of a tab's own width typed or reset.
pub const TAB_WIDTH_COMMIT_LABEL: &str = "tab_width";
/// The label of the Own press of the Tabs pill.
pub const OWN_TABS_COMMIT_LABEL: &str = "own_tabs";
/// The label of the Operation's press of the Tabs pill.
pub const OPERATIONS_TABS_COMMIT_LABEL: &str = "operations_tabs";
/// The label of the Own press of the Path options pill (`specs/0139` criterion 23).
pub const OWN_PATH_OPTIONS_COMMIT_LABEL: &str = "own_path_options";
/// The label of the Operation's press of the Path options pill.
pub const OPERATIONS_PATH_OPTIONS_COMMIT_LABEL: &str = "operations_path_options";
/// The label of a start marker drag.
pub const MOVE_START_POINT_COMMIT_LABEL: &str = "move_start_point";
/// The label of the Automatic button or Delete on a set start marker.
pub const AUTOMATIC_START_COMMIT_LABEL: &str = "automatic_start";
/// The label of the Direction pick of an open path.
pub const DIRECTION_COMMIT_LABEL: &str = "direction";
/// The label of a fill's End marker drag (`specs/0160` criterion 108).
pub const MOVE_END_POINT_COMMIT_LABEL: &str = "move_end_point";
/// The label of Delete on a set End marker (`specs/0160` criterion 108).
pub const AUTOMATIC_END_COMMIT_LABEL: &str = "automatic_end";
/// The label of an own Burns given to items (`specs/0166` UX notes 10, "Own burn").
pub const OWN_BURN_COMMIT_LABEL: &str = "own_burn";
/// The label of own Burns removed ("Back to the operation's").
pub const OPERATIONS_BURN_COMMIT_LABEL: &str = "operations_burn";
/// The label of a Circular centre handle drag (`specs/0160` criterion 84).
pub const MOVE_CENTRE_COMMIT_LABEL: &str = "move_centre";
/// The label of Reset centre, or Delete on the current centre handle.
pub const RESET_CENTRE_COMMIT_LABEL: &str = "reset_centre";

impl Document {
    /// The own tabs records of the operation `id`, by key text, as plain values (a register that
    /// holds no plain value reads as `null`, damaged for the laser extension).
    ///
    /// # Errors
    /// [`OperationError::NoSuchOperation`].
    pub fn operation_tabs(
        &self,
        id: NodeId,
    ) -> Result<BTreeMap<String, serde_json::Value>, OperationError> {
        self.operation_records(id, ItemRecord::Tabs)
    }

    /// The item records of family `family` of the operation `id`, by key text, as plain values
    /// (a register that holds no plain value reads as `null`, damaged for the laser extension).
    ///
    /// # Errors
    /// [`OperationError::NoSuchOperation`].
    pub fn operation_records(
        &self,
        id: NodeId,
        family: ItemRecord,
    ) -> Result<BTreeMap<String, serde_json::Value>, OperationError> {
        let meta = self.operation_meta(id)?;
        let prefix = family.prefix();
        let mut out = BTreeMap::new();
        meta.for_each(|key, value| {
            let Some(text) = key.strip_prefix(prefix) else {
                return;
            };
            let value = match value {
                ValueOrContainer::Value(value) => {
                    json_of(&value).unwrap_or(serde_json::Value::Null)
                }
                ValueOrContainer::Container(_) => serde_json::Value::Null,
            };
            out.insert(text.to_owned(), value);
        });
        Ok(out)
    }

    /// Writes (`Some`) or removes (`None`) the own tabs record of the item with membership key
    /// text `key` in the operation `id`, one history step `label`. `Ok(false)` and nothing
    /// written when it is already so.
    ///
    /// # Errors
    /// [`OperationError::NoSuchOperation`]; [`OperationError::GridRow`] for a test grid row;
    /// [`OperationError::NoSuchTarget`] when the operation holds no membership `member.<key>`.
    pub fn write_operation_tabs(
        &self,
        id: NodeId,
        key: &str,
        value: Option<&serde_json::Map<String, serde_json::Value>>,
        label: &str,
    ) -> Result<bool, OperationError> {
        self.write_operation_tabs_many(id, &[(key.to_owned(), value.cloned())], label)
    }

    /// [`Document::write_operation_tabs`] for several items of one operation in one step (the
    /// Tabs pill of several selected items).
    ///
    /// # Errors
    /// As [`Document::write_operation_tabs`]; nothing is written then.
    pub fn write_operation_tabs_many(
        &self,
        id: NodeId,
        writes: &[(String, Option<serde_json::Map<String, serde_json::Value>>)],
        label: &str,
    ) -> Result<bool, OperationError> {
        let writes: Vec<RecordWrite> = writes
            .iter()
            .map(|(key, value)| (ItemRecord::Tabs, key.clone(), value.clone()))
            .collect();
        self.write_operation_records(id, &writes, label)
    }

    /// Writes (`Some`) or removes (`None`) item records of any family of the operation `id` in
    /// one history step `label` (`specs/0139` criteria 12, 23): each write names its family, the
    /// item's membership key text and the value. `Ok(false)` and nothing written when every
    /// record is already so.
    ///
    /// # Errors
    /// As [`Document::write_operation_tabs`]; nothing is written then.
    pub fn write_operation_records(
        &self,
        id: NodeId,
        writes: &[RecordWrite],
        label: &str,
    ) -> Result<bool, OperationError> {
        let meta = self.operation_meta(id)?;
        if grid_switch(&meta) != Some(false) {
            return Err(OperationError::GridRow);
        }
        if writes
            .iter()
            .any(|(_, key, _)| meta.get(&format!("{MEMBER_PREFIX}{key}")).is_none())
        {
            return Err(OperationError::NoSuchTarget);
        }
        let mut changed = false;
        for (family, key, value) in writes {
            let record = format!("{}{key}", family.prefix());
            let stored = if let Some(ValueOrContainer::Value(value)) = meta.get(&record) {
                json_of(&value)
            } else {
                None
            };
            if let Some(map) = value {
                if stored.as_ref().and_then(serde_json::Value::as_object) == Some(map) {
                    continue;
                }
                write_plain_map(&meta, &record, map);
            } else {
                if meta.get(&record).is_none() {
                    continue;
                }
                meta.delete(&record)
                    .map_err(|_| OperationError::NoSuchOperation)?;
            }
            changed = true;
        }
        if changed {
            self.member_keys_may_exist.set(true);
            self.commit_with_label(label);
        }
        Ok(changed)
    }

    /// Writes (`Some`) or removes (`None`) the own Burns `burn.<key>` of items of the operation
    /// `id` in one history step `label` (`specs/0166` B3): each write names the item's membership
    /// key text and the stored text. `Ok(false)` and nothing written when every record is
    /// already so.
    ///
    /// # Errors
    /// As [`Document::write_operation_tabs`]; nothing is written then.
    pub fn write_operation_burns(
        &self,
        id: NodeId,
        writes: &[(String, Option<&str>)],
        label: &str,
    ) -> Result<bool, OperationError> {
        let meta = self.operation_meta(id)?;
        if grid_switch(&meta) != Some(false) {
            return Err(OperationError::GridRow);
        }
        if writes
            .iter()
            .any(|(key, _)| meta.get(&format!("{MEMBER_PREFIX}{key}")).is_none())
        {
            return Err(OperationError::NoSuchTarget);
        }
        let mut changed = false;
        for (key, value) in writes {
            let record = format!("{BURN_PREFIX}{key}");
            let stored = match meta.get(&record) {
                Some(ValueOrContainer::Value(loro::LoroValue::String(text))) => {
                    Some(text.to_string())
                }
                Some(_) => Some(String::new()),
                None => None,
            };
            if stored.as_deref() == *value && value.is_some() {
                continue;
            }
            match value {
                Some(text) => {
                    meta.insert(&record, *text)
                        .map_err(|_| OperationError::NoSuchOperation)?;
                }
                None if stored.is_none() => continue,
                None => {
                    meta.delete(&record)
                        .map_err(|_| OperationError::NoSuchOperation)?;
                }
            }
            changed = true;
        }
        if changed {
            self.member_keys_may_exist.set(true);
            self.commit_with_label(label);
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::own_item_registers::member_key_text;
    use crate::{DocumentSize, NewOperation, NewOutputPage, Point, RectBounds, pack, unpack};
    use serde_json::json;

    fn page_with_cut() -> (Document, NodeId, NodeId) {
        let d = Document::new(1);
        let laser = d
            .add_output_page(NewOutputPage {
                process: "curvyo.laser",
                label: "Laser",
                profile: None,
                work_area: DocumentSize::from_mm(400.0, 300.0),
            })
            .unwrap();
        let m = laser.kind.manufacturing().unwrap();
        let rect = d.create_rect(RectBounds::from_corners(
            Point::new(10.0, 10.0),
            Point::new(50.0, 50.0),
        ));
        let op = d
            .add_operation(
                m,
                &NewOperation {
                    kind: "cut",
                    name: "Cut 1",
                    settings: None,
                },
                0,
                &[vec![rect]],
            )
            .unwrap();
        (d, op, rect)
    }

    fn undo(d: &Document) {
        let last = d.own_steps().last().unwrap().step;
        d.undo_step(last).unwrap();
    }

    fn record() -> serde_json::Map<String, serde_json::Value> {
        json!({ "0": [{ "at": 250_000_000 }] })
            .as_object()
            .unwrap()
            .clone()
    }

    #[test]
    fn a_record_is_written_read_back_saved_and_undone_as_one_step() {
        let (d, op, rect) = page_with_cut();
        let key = member_key_text(&[rect]);
        assert!(
            d.write_operation_tabs(op, &key, Some(&record()), ADD_TAB_COMMIT_LABEL)
                .unwrap()
        );
        assert!(
            !d.write_operation_tabs(op, &key, Some(&record()), ADD_TAB_COMMIT_LABEL)
                .unwrap(),
            "the same value writes nothing"
        );
        assert_eq!(
            d.operation_tabs(op).unwrap().get(&key),
            Some(&serde_json::Value::Object(record()))
        );
        assert_eq!(d.own_steps().last().unwrap().label, ADD_TAB_COMMIT_LABEL);
        let back = unpack(2, &pack(&d, "tabs").unwrap()).unwrap();
        assert_eq!(back.operation_tabs(op).unwrap().len(), 1);
        undo(&d);
        assert_eq!(d.operation_tabs(op).unwrap().len(), 0);
        assert_eq!(
            d.write_operation_tabs(op, "9:9", Some(&record()), ADD_TAB_COMMIT_LABEL),
            Err(OperationError::NoSuchTarget)
        );
    }

    #[test]
    fn the_three_families_are_written_in_one_step_and_go_with_the_membership() {
        let (d, op, rect) = page_with_cut();
        let key = member_key_text(&[rect]);
        let entry = json!({ "0": { "start": 5 } }).as_object().unwrap().clone();
        let writes = vec![
            (ItemRecord::Tabs, key.clone(), Some(record())),
            (ItemRecord::Entry, key.clone(), Some(entry.clone())),
        ];
        assert!(
            d.write_operation_records(op, &writes, MOVE_START_POINT_COMMIT_LABEL)
                .unwrap()
        );
        assert_eq!(
            d.own_steps().last().unwrap().label,
            MOVE_START_POINT_COMMIT_LABEL
        );
        assert_eq!(
            d.operation_records(op, ItemRecord::Entry)
                .unwrap()
                .get(&key),
            Some(&serde_json::Value::Object(entry))
        );
        assert!(
            d.operation_records(op, ItemRecord::PathOwn)
                .unwrap()
                .is_empty()
        );
        d.set_operation_members(op, &[vec![rect]], false).unwrap();
        assert!(
            d.operation_records(op, ItemRecord::Entry)
                .unwrap()
                .is_empty()
        );
        assert_eq!(d.operation_tabs(op).unwrap().len(), 0);
        undo(&d);
        assert_eq!(d.operation_records(op, ItemRecord::Entry).unwrap().len(), 1);
    }

    /// `specs/0166` B3: an own Burns is a plain text, one step, saved, and goes with the
    /// membership like the other families.
    #[test]
    fn an_own_burn_is_written_saved_and_goes_with_the_membership() {
        let (d, op, rect) = page_with_cut();
        let key = member_key_text(&[rect]);
        let writes = vec![(key.clone(), Some("stroke"))];
        assert!(
            d.write_operation_burns(op, &writes, OWN_BURN_COMMIT_LABEL)
                .unwrap()
        );
        assert!(
            !d.write_operation_burns(op, &writes, OWN_BURN_COMMIT_LABEL)
                .unwrap()
        );
        assert_eq!(d.own_steps().last().unwrap().label, OWN_BURN_COMMIT_LABEL);
        let back = unpack(2, &pack(&d, "burn").unwrap()).unwrap();
        assert_eq!(
            back.operation_records(op, ItemRecord::Burn)
                .unwrap()
                .get(&key),
            Some(&json!("stroke"))
        );
        let clear = vec![(key.clone(), None)];
        assert!(
            d.write_operation_burns(op, &clear, OPERATIONS_BURN_COMMIT_LABEL)
                .unwrap()
        );
        assert!(
            d.operation_records(op, ItemRecord::Burn)
                .unwrap()
                .is_empty()
        );
        undo(&d);
        d.set_operation_members(op, &[vec![rect]], false).unwrap();
        assert!(
            d.operation_records(op, ItemRecord::Burn)
                .unwrap()
                .is_empty()
        );
        undo(&d);
        d.delete_objects(&[rect]).unwrap();
        assert!(
            d.operation_records(op, ItemRecord::Burn)
                .unwrap()
                .is_empty()
        );
    }

    /// `specs/0160` criterion 84: an own centre is written, saved and undone as one step and goes
    /// with the membership and the item.
    #[test]
    fn an_own_centre_is_written_saved_and_goes_with_the_membership() {
        let (d, op, rect) = page_with_cut();
        let key = member_key_text(&[rect]);
        let centre = crate::own_centres::OwnCentre::new(0.75, 0.5)
            .unwrap()
            .to_map();
        let writes = vec![(ItemRecord::Centre, key.clone(), Some(centre.clone()))];
        assert!(
            d.write_operation_records(op, &writes, MOVE_CENTRE_COMMIT_LABEL)
                .unwrap()
        );
        assert_eq!(
            d.own_steps().last().unwrap().label,
            MOVE_CENTRE_COMMIT_LABEL
        );
        let back = unpack(2, &pack(&d, "centre").unwrap()).unwrap();
        assert_eq!(
            back.operation_records(op, ItemRecord::Centre)
                .unwrap()
                .get(&key),
            Some(&serde_json::Value::Object(centre))
        );
        let reset = vec![(ItemRecord::Centre, key.clone(), None)];
        assert!(
            d.write_operation_records(op, &reset, RESET_CENTRE_COMMIT_LABEL)
                .unwrap()
        );
        assert!(
            d.operation_records(op, ItemRecord::Centre)
                .unwrap()
                .is_empty()
        );
        undo(&d);
        d.set_operation_members(op, &[vec![rect]], false).unwrap();
        assert!(
            d.operation_records(op, ItemRecord::Centre)
                .unwrap()
                .is_empty()
        );
        undo(&d);
        d.delete_objects(&[rect]).unwrap();
        assert!(
            d.operation_records(op, ItemRecord::Centre)
                .unwrap()
                .is_empty()
        );
        undo(&d);
        assert_eq!(
            d.operation_records(op, ItemRecord::Centre).unwrap().len(),
            1
        );
    }

    #[test]
    fn an_unassign_and_a_delete_take_the_record_in_their_step() {
        let (d, op, rect) = page_with_cut();
        let key = member_key_text(&[rect]);
        d.write_operation_tabs(op, &key, Some(&record()), ADD_TAB_COMMIT_LABEL)
            .unwrap();
        d.set_operation_members(op, &[vec![rect]], false).unwrap();
        assert_eq!(d.operation_tabs(op).unwrap().len(), 0);
        undo(&d);
        assert_eq!(
            d.operation_tabs(op).unwrap().len(),
            1,
            "undo brings it back"
        );
        d.delete_objects(&[rect]).unwrap();
        assert_eq!(d.operation_tabs(op).unwrap().len(), 0);
        undo(&d);
        assert_eq!(d.operation_tabs(op).unwrap().len(), 1);
    }
}
