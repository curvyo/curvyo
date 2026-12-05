//! Removing an object from an operation by its symbol in the canvas pill (`specs/0165-laser-page-
//! polish` criterion 6): a symbol whose operation holds the object by its own key shows an × under
//! the pointer, a press arms it, a second press on the armed cell removes the object from that
//! operation in one step "Remove from `<name>`"; leaving the cell, Escape or a press elsewhere
//! disarms it. Only the Select tool's pointer reaches the pills (Proposal).

use std::cell::RefCell;
use std::collections::HashMap;

use curvyo_document_core::{NodeId, Point};
use curvyo_render_core::{CellMark, Glyph, MarkedCell};

use super::super::{Session, Tool};
use super::family_kinds::family_glyph;
use super::family_look::operations_of;
use super::look::operation_glyph;

/// One symbol cell of one drawn pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) struct PillTarget {
    /// The object the pill belongs to (a picture clone's pills all name the clone).
    pub(in crate::session) item: NodeId,
    /// The symbol of the cell.
    pub(in crate::session) glyph: Glyph,
    /// The pill's index among the items drawn in that frame.
    pill: usize,
}

/// A screen rectangle `(x0, y0, x1, y1)`, pixels.
type ScreenRect = (f64, f64, f64, f64);

/// The pill cells' state: the hovered and the armed cell, and the removable cells of the last
/// frame drawn, in screen pixels (what the pointer hits is what was shown).
#[derive(Debug, Default)]
pub(in crate::session) struct PillRemove {
    hover: Option<PillTarget>,
    armed: Option<PillTarget>,
    cells: RefCell<Vec<(PillTarget, ScreenRect)>>,
}

impl PillRemove {
    /// The cell of pill `pill` that shows its ×, if any.
    pub(super) fn mark(&self, pill: usize) -> Option<MarkedCell> {
        let (target, mark) = match (self.armed, self.hover) {
            (Some(armed), _) => (armed, CellMark::Armed),
            (None, Some(hover)) => (hover, CellMark::Remove),
            (None, None) => return None,
        };
        (target.pill == pill).then_some(MarkedCell {
            item: pill,
            glyph: target.glyph,
            mark,
        })
    }

    /// Keeps the removable cells of the frame just drawn: `(item, glyph, pill, rect)`.
    pub(super) fn set_cells(
        &self,
        cells: impl Iterator<Item = (NodeId, Glyph, usize, ScreenRect)>,
    ) {
        *self.cells.borrow_mut() = cells
            .map(|(item, glyph, pill, rect)| (PillTarget { item, glyph, pill }, rect))
            .collect();
    }

    /// Forgets the cells: no pill was drawn this frame.
    pub(super) fn clear_cells(&self) {
        self.cells.borrow_mut().clear();
    }
}

/// The operations of the active output page of any kind with the symbol each is drawn with: the
/// one family-neutral read the pill's cells and its × share (`specs/0171` criterion 13).
pub(super) struct PillOps {
    /// The page's operations in list order.
    pub(super) operations: Vec<curvyo_document_core::OperationSnapshot>,
    /// The pill symbol of each operation, `None` for a kind without one.
    glyphs: Vec<Option<Glyph>>,
}

/// The symbols of each object that an operation holds by the object's own key, with the
/// operations' positions: what a pill's × can remove. Grid rows and operations with Show off are
/// left out (their symbols are not drawn or not the maker's to edit here).
pub(super) fn removable(ops: &PillOps) -> HashMap<NodeId, Vec<(Glyph, usize)>> {
    let mut map: HashMap<NodeId, Vec<(Glyph, usize)>> = HashMap::new();
    for (at, op) in ops.operations.iter().enumerate() {
        if op.grid || !op.show {
            continue;
        }
        let Some(glyph) = ops.glyphs[at] else {
            continue;
        };
        for key in &op.members {
            if let [own] = key.as_slice() {
                map.entry(*own).or_default().push((glyph, at));
            }
        }
    }
    map
}

impl Session {
    /// Forgets the last frame's pill cells; a frame that draws pills keeps its own.
    pub(in crate::session) fn forget_pill_cells(&self) {
        self.operations.pill.clear_cells();
    }

    /// The operations of the active output page, a laser page's or a family page's.
    pub(super) fn pill_operations(&self) -> Option<PillOps> {
        if let Some(active) = self.active_operations() {
            let glyphs = active.operations.iter().map(operation_glyph).collect();
            return Some(PillOps {
                operations: active.operations,
                glyphs,
            });
        }
        let family = self.active_family()?;
        let operations = operations_of(&family).to_vec();
        let glyphs = operations
            .iter()
            .map(|op| family_glyph(&family, op))
            .collect();
        Some(PillOps { operations, glyphs })
    }

    /// The removable cell under the document point `point`, read from the last frame.
    fn pill_target_at(&self, point: Point) -> Option<PillTarget> {
        if self.tool != Tool::Select {
            return None;
        }
        let (x, y) = self.view().document_to_screen(point);
        self.operations
            .pill
            .cells
            .borrow()
            .iter()
            .find(|(_, r)| x >= r.0 && x <= r.2 && y >= r.1 && y <= r.3)
            .map(|(target, _)| *target)
    }

    /// The pointer over the canvas at `point`, or off it (`None`): the cell under it shows its ×;
    /// an armed cell the pointer left is disarmed.
    pub(in crate::session) fn pill_hover(&mut self, point: Option<Point>) {
        let hover = point.and_then(|point| self.pill_target_at(point));
        let pill = &mut self.operations.pill;
        pill.hover = hover;
        if pill.armed.is_some() && pill.armed != hover {
            pill.armed = None;
        }
    }

    /// A press at `point`: on a removable cell it arms it, on the armed cell it removes the object
    /// from the cell's operations; either way the press is taken. A press elsewhere disarms and is
    /// not taken.
    pub(in crate::session) fn pill_press(&mut self, point: Point) -> bool {
        let Some(target) = self.pill_target_at(point) else {
            self.operations.pill.armed = None;
            return false;
        };
        if self.operations.pill.armed == Some(target) {
            self.operations.pill.armed = None;
            self.operations.pill.hover = None;
            self.remove_by_pill(target);
        } else {
            self.operations.pill.armed = Some(target);
        }
        true
    }

    /// Escape: disarms an armed cell; whether one was armed.
    pub(in crate::session) fn pill_escape(&mut self) -> bool {
        self.operations.pill.armed.take().is_some()
    }

    /// Whether a cell is armed now.
    #[cfg(test)]
    pub(in crate::session) fn pill_armed(&self) -> Option<(NodeId, Glyph)> {
        self.operations.pill.armed.map(|t| (t.item, t.glyph))
    }

    /// The centre of each removable cell of the last frame, in document millimetres.
    #[cfg(test)]
    pub(in crate::session) fn pill_cell_centres(&self) -> Vec<(NodeId, Glyph, Point)> {
        self.operations
            .pill
            .cells
            .borrow()
            .iter()
            .map(|(t, r)| {
                let at = self
                    .view()
                    .screen_to_document(f64::midpoint(r.0, r.2), f64::midpoint(r.1, r.3));
                (t.item, t.glyph, at)
            })
            .collect()
    }

    /// Whether the pointer shows a cell's × now.
    #[cfg(test)]
    pub(in crate::session) fn pill_hovered(&self) -> Option<(NodeId, Glyph)> {
        self.operations.pill.hover.map(|t| (t.item, t.glyph))
    }

    /// Removes `target`'s object from every operation of its symbol that holds it by its own key,
    /// one step "Remove from `<name>`" (the name of the first). Whether anything was written.
    fn remove_by_pill(&mut self, target: PillTarget) -> bool {
        let Some(active) = self.pill_operations() else {
            return false;
        };
        let positions: Vec<usize> = removable(&active)
            .remove(&target.item)
            .unwrap_or_default()
            .into_iter()
            .filter(|(glyph, _)| *glyph == target.glyph)
            .map(|(_, at)| at)
            .collect();
        let Some(&first) = positions.first() else {
            return false;
        };
        let ids: Vec<NodeId> = positions
            .iter()
            .map(|&at| active.operations[at].id)
            .collect();
        let name = format!("Remove from {}", active.operations[first].name);
        let summary = self.targets_summary(&[target.item]);
        self.recording_named_counting(name, summary, |this| {
            let key = [vec![target.item]];
            let mut done = false;
            for &id in &ids {
                done |= this
                    .document
                    .set_operation_members(id, &key, false)
                    .unwrap_or(false);
            }
            done
        })
    }
}
