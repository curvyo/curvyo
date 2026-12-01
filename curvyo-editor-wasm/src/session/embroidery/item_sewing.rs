//! The item part of slice 9 on an embroidery page (`specs/0160-embroidery` criteria 106 to 108,
//! `ux-notes.md` 23.2, 23.4): the selected items of an operation with their Direction, start
//! points and fill markers, the commands that set them and the row's readout.

use curvyo_document_core::own_centres::OwnCentre;
use curvyo_document_core::own_entries::{Direction, Entry, EntryRegister, read_entry_register};
use curvyo_document_core::own_fill_ends::{FillEnds, read_fill_ends};
use curvyo_document_core::{ItemRecord, NodeId, OperationSnapshot, Point, RecordWrite};
use curvyo_embroidery_core::{OpKind, PlanItem, area_bounds};
use serde_json::{Value, json};

use super::super::Session;
use super::super::operations::family_effects::family_members;
use super::super::output::select_id;
use super::EmbroideryPage;
use super::centres::target_key;

use curvyo_document_core::{
    AUTOMATIC_END_COMMIT_LABEL as AUTOMATIC_END_LABEL,
    AUTOMATIC_START_COMMIT_LABEL as AUTOMATIC_START_LABEL,
    DIRECTION_COMMIT_LABEL as DIRECTION_LABEL,
    EDIT_OPERATION_SETTINGS_COMMIT_LABEL as EDIT_SETTINGS_LABEL,
    MOVE_END_POINT_COMMIT_LABEL as MOVE_END_LABEL,
    MOVE_START_POINT_COMMIT_LABEL as MOVE_START_LABEL,
};

/// One selected item of an operation: its membership key text, its node, the item as the plan
/// reads it (page mm), its area's box in page mm and its stored registers (a damaged one reads as
/// Automatic).
pub(super) struct Selected {
    pub(super) key: String,
    pub(super) node: NodeId,
    pub(super) item: PlanItem,
    pub(super) outlines: usize,
    pub(super) bounds: Option<(Point, Point)>,
    pub(super) entries: EntryRegister,
    pub(super) ends: FillEnds,
}

impl Selected {
    /// The write that stores `marker` at `at` (page mm) in this item's box, `None` when it is
    /// already there or the item has no area.
    pub(super) fn fill_marker_write(&self, marker: Marker, at: Point) -> Option<RecordWrite> {
        let (lo, hi) = self.bounds?;
        let fraction = |v: f64, a: f64, b: f64| {
            if b > a {
                ((v - a) / (b - a)).clamp(0.0, 1.0)
            } else {
                0.5
            }
        };
        let centre = OwnCentre::new(fraction(at.x, lo.x, hi.x), fraction(at.y, lo.y, hi.y))?;
        let mut ends = self.ends;
        match marker {
            Marker::Start => ends.start = Some(centre),
            Marker::End => ends.end = Some(centre),
        }
        (ends != self.ends).then(|| fill_ends_write(self.key.clone(), ends))
    }
}

/// Which fill marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum Marker {
    Start,
    End,
}

impl Session {
    /// The operation `op` of the active embroidery page and its kind.
    pub(super) fn sewing_op(
        &self,
        op: NodeId,
    ) -> Option<(EmbroideryPage, OperationSnapshot, OpKind)> {
        let page = self.active_embroidery()?;
        let snapshot = page.operations.iter().find(|o| o.id == op)?.clone();
        let kind = EmbroideryPage::kind_of(&snapshot)?;
        Some((page, snapshot, kind))
    }

    /// The selected items that run in `op` on `page`.
    pub(super) fn selected_in(
        &self,
        page: &EmbroideryPage,
        op: &OperationSnapshot,
    ) -> Vec<Selected> {
        let selected = self.selection.ids();
        if selected.is_empty() {
            return Vec::new();
        }
        let Some(manufacturing) = self.document.manufacturing(page.id) else {
            return Vec::new();
        };
        let leaves = self.output_leaves(&manufacturing);
        let geometry = self.leaf_geometries(&manufacturing, &leaves);
        let members = family_members(&page.operations, &leaves);
        let Some(at) = page.operations.iter().position(|o| o.id == op.id) else {
            return Vec::new();
        };
        let records = |kind| {
            self.document
                .operation_records(op.id, kind)
                .unwrap_or_default()
        };
        let (entries, ends) = (records(ItemRecord::Entry), records(ItemRecord::FillEnds));
        let is_selected = |node: NodeId| {
            selected.contains(&node)
                || self
                    .document
                    .node_chain(node)
                    .iter()
                    .any(|id| selected.contains(id))
        };
        let mut out: Vec<Selected> = Vec::new();
        for &leaf_at in &members[at] {
            let leaf = &leaves[leaf_at];
            let (Some(node), Some(key)) = (select_id(leaf), target_key(op, leaf)) else {
                continue;
            };
            if !is_selected(node) || out.iter().any(|s| s.key == key) {
                continue;
            }
            let (mut items, _) = self.embroidery_items(&[leaf_at], &leaves, &geometry);
            let Some(item) = items.pop() else {
                continue;
            };
            out.push(Selected {
                node,
                outlines: item.outlines.len(),
                bounds: area_bounds(&item),
                entries: entries
                    .get(&key)
                    .and_then(|v| read_entry_register(v).ok())
                    .unwrap_or_default(),
                ends: ends
                    .get(&key)
                    .and_then(|v| read_fill_ends(v).ok())
                    .unwrap_or_default(),
                key,
                item,
            });
        }
        out
    }

    /// The Direction pick of the item part (criterion 106): the selected items of the line
    /// operation `op` sew `word` (`automatic`, `as_drawn`, `reversed`) on every outline, their
    /// start points kept, one step "Direction". Whether anything changed.
    pub fn set_embroidery_direction(&mut self, op: NodeId, word: &str) -> bool {
        let Some((page, snapshot, kind)) = self.sewing_op(op) else {
            return false;
        };
        let direction = match word {
            "automatic" => None,
            other => match Direction::of_str(other) {
                Some(d) => Some(d),
                None => return false,
            },
        };
        if kind.is_fill() {
            return false;
        }
        let mut writes: Vec<RecordWrite> = Vec::new();
        for item in self.selected_in(&page, &snapshot) {
            let mut register = item.entries.clone();
            for i in 0..item.outlines {
                let start = register.get(&i.to_string()).and_then(|e| e.start);
                register.set(i.to_string(), Entry::new(start, direction));
            }
            if register != item.entries {
                writes.push(entry_write(item.key, &register));
            }
        }
        self.write_item_records(op, &writes, DIRECTION_LABEL)
    }

    /// Automatic of the item part, or Delete on a set marker (criteria 107, 108): the selected
    /// items of `op` lose their set start points and, with `marker` `None`, their fill Start and
    /// End, or only the one named; one step "Automatic start" or "Automatic end".
    pub(in crate::session) fn automatic_embroidery_start(
        &mut self,
        op: NodeId,
        marker: Option<Marker>,
    ) -> bool {
        let Some((page, snapshot, _)) = self.sewing_op(op) else {
            return false;
        };
        let mut writes: Vec<RecordWrite> = Vec::new();
        for item in self.selected_in(&page, &snapshot) {
            if marker != Some(Marker::End) {
                let mut register = item.entries.clone();
                let references: Vec<String> = register.iter().map(|(r, _)| r.to_owned()).collect();
                for reference in references {
                    let direction = register.get(&reference).and_then(|e| e.direction);
                    register.set(reference, Entry::new(None, direction));
                }
                if register != item.entries {
                    writes.push(entry_write(item.key.clone(), &register));
                }
            }
            let ends = FillEnds {
                start: item.ends.start.filter(|_| marker == Some(Marker::End)),
                end: item.ends.end.filter(|_| marker == Some(Marker::Start)),
            };
            if ends != item.ends {
                writes.push(fill_ends_write(item.key, ends));
            }
        }
        let label = if marker == Some(Marker::End) {
            AUTOMATIC_END_LABEL
        } else {
            AUTOMATIC_START_LABEL
        };
        self.write_item_records(op, &writes, label)
    }

    /// A released fill marker (criterion 108): the Start or End of the selected items of the fill
    /// operation `op` at `point` (document mm), stored in each item's box, one step "Move start
    /// point" or "Move end point". End only where the kind takes one.
    pub(in crate::session) fn set_embroidery_fill_marker(
        &mut self,
        op: NodeId,
        marker: Marker,
        point: Point,
    ) -> bool {
        let Some((page, snapshot, kind)) = self.sewing_op(op) else {
            return false;
        };
        if !kind.is_fill() || (marker == Marker::End && !kind.takes_end()) {
            return false;
        }
        let at = Point::new(point.x - page.page.origin.x, point.y - page.page.origin.y);
        let mut writes: Vec<RecordWrite> = Vec::new();
        for item in self.selected_in(&page, &snapshot) {
            writes.extend(item.fill_marker_write(marker, at));
        }
        let label = match marker {
            Marker::Start => MOVE_START_LABEL,
            Marker::End => MOVE_END_LABEL,
        };
        self.write_item_records(op, &writes, label)
    }

    /// The item part's and the Output group's fields (`ux-notes.md` 23.2, 23.4, 23.6):
    /// `item_direction` (a Direction word), `item_automatic_start`, `item_automatic_end`,
    /// `item_fill_start` and `item_fill_end` (`x,y` in document mm) on operation `op`, and
    /// `trim_over_mm` on the active page.
    ///
    /// # Errors
    /// The field message of a Trim over that does not read or is out of its range.
    pub(in crate::session) fn edit_embroidery_sewing(
        &mut self,
        op: NodeId,
        field: &str,
        text: &str,
    ) -> Result<bool, String> {
        let point = || {
            let (x, y) = text.split_once(',')?;
            Some(Point::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
        };
        Ok(match field {
            "item_direction" => self.set_embroidery_direction(op, text),
            "item_automatic_start" => self.automatic_embroidery_start(op, None),
            "item_automatic_end" => self.automatic_embroidery_start(op, Some(Marker::End)),
            "item_fill_start" => {
                point().is_some_and(|p| self.set_embroidery_fill_marker(op, Marker::Start, p))
            }
            "item_fill_end" => {
                point().is_some_and(|p| self.set_embroidery_fill_marker(op, Marker::End, p))
            }
            "trim_over_mm" => self.set_embroidery_trim_over(text)?,
            _ => false,
        })
    }

    /// Trim over in the Output group (criterion 111): `text` in mm, 1 to 50, one step "Edit
    /// settings".
    ///
    /// # Errors
    /// "Trim over is 1 to 50 mm." for a value that does not read or is out of range.
    pub fn set_embroidery_trim_over(&mut self, text: &str) -> Result<bool, String> {
        const MESSAGE: &str = "Trim over is 1 to 50 mm.";
        let page = self.active_embroidery().ok_or_else(String::new)?;
        let mm: f64 = text.trim().parse().map_err(|_| MESSAGE.to_owned())?;
        if !(1.0..=50.0).contains(&mm) || !mm.is_finite() {
            return Err(MESSAGE.to_owned());
        }
        let value = serde_json::Value::from((mm * 100.0).round() / 100.0);
        let (now, _) = super::sewing::read_trim_over(Some(&value));
        if now == page.trim_over && page.trim_damaged == 0 {
            return Ok(false);
        }
        Ok(self.recording_unguarded(|this| {
            this.document
                .set_process_register(
                    page.id,
                    super::sewing::TRIM_OVER_FIELD,
                    Some(&value),
                    EDIT_SETTINGS_LABEL,
                )
                .unwrap_or(false)
        }))
    }

    /// The item part of the unfolded row `op` while a selected item runs in it (`ux-notes.md`
    /// 23.2): the Start and End readouts, the Direction pick's word (`mixed` when the items
    /// differ) and whether any start or end is set; `None` otherwise.
    pub(in crate::session) fn item_sewing_view(&self, op: NodeId) -> Option<Value> {
        let (page, snapshot, kind) = self.sewing_op(op)?;
        let items = self.selected_in(&page, &snapshot);
        if items.is_empty() {
            return None;
        }
        let set_starts = items
            .iter()
            .filter(|i| i.entries.iter().any(|(_, e)| e.start.is_some()) || i.ends.start.is_some())
            .count();
        let set_ends = items.iter().filter(|i| i.ends.end.is_some()).count();
        let readout = |set: usize| match set {
            0 => "Automatic".to_owned(),
            n if n == items.len() => "Set".to_owned(),
            n => format!("Set on {n} of {} items", items.len()),
        };
        let words: Vec<&str> = items
            .iter()
            .map(|i| {
                let first = i.entries.iter().find_map(|(_, e)| e.direction);
                first.map_or("automatic", Direction::as_str)
            })
            .collect();
        let direction = if words.windows(2).all(|w| w[0] == w[1]) {
            words[0]
        } else {
            "mixed"
        };
        Some(json!({
            "start": readout(set_starts),
            "end": kind.takes_end().then(|| readout(set_ends)),
            "direction": (!kind.is_fill()).then_some(direction),
            "anySet": set_starts + set_ends > 0,
        }))
    }
}

pub(super) fn entry_write(key: String, register: &EntryRegister) -> RecordWrite {
    let value = (!register.is_empty())
        .then(|| register.to_value().as_object().cloned())
        .flatten();
    (ItemRecord::Entry, key, value)
}

pub(super) fn fill_ends_write(key: String, ends: FillEnds) -> RecordWrite {
    (
        ItemRecord::FillEnds,
        key,
        (!ends.is_automatic()).then(|| ends.to_map()),
    )
}
