//! A Circular item's own centre on the active embroidery page (`specs/0160-embroidery` criteria
//! 84, 92, 93; `ux-notes.md` 21.7): the centre each leaf takes from its item's `centres.<key>`
//! register or the live drag, the handles of the selected items, their drag, Reset centre and the
//! item part's readout.

use std::collections::{BTreeMap, HashMap};

use curvyo_document_core::own_centres::{OwnCentre, read_own_centre};
use curvyo_document_core::{
    ItemRecord, MOVE_CENTRE_COMMIT_LABEL, NodeId, OperationSnapshot, Point,
    RESET_CENTRE_COMMIT_LABEL, RecordWrite, member_key_text,
};
use curvyo_embroidery_core::{OpKind, PlanItem, area_bounds, circular_centre};
use curvyo_render_core::{
    DrawList, TransformDecorationInput, TransformGlyphKind, TransformHandleGlyph,
    build_transform_draw_list,
};
use serde_json::{Value, json};

use super::super::Session;
use super::super::operations::family_effects::family_members;
use super::super::operations::index::IndexedLeaf;
use super::super::output::select_id;
use super::EmbroideryPage;

/// A press and release closer than this on screen is a click, not a drag.
const DEAD_ZONE_PX: f64 = 3.0;
/// Beyond this many selected Circular items no handle shows (the tab-handle rule of `0139`).
const MAX_HANDLES: usize = 50;

/// The box a centre is stored in: the area's top-left and bottom-right corners in page mm.
type Bounds = (Point, Point);

/// Which item's centre in which operation, and the area (leaf node) the handle sits on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::session) struct CentreRef {
    pub(in crate::session) op: NodeId,
    pub(in crate::session) key: String,
    pub(in crate::session) area: NodeId,
}

/// A centre drag in flight: where it was pressed, where the pointer is (document mm) and the
/// box the centre is stored in.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session) struct CentreDrag {
    at: CentreRef,
    from: Point,
    to: Point,
    live: bool,
    bounds: Bounds,
    origin: Point,
}

impl CentreDrag {
    /// The centre the pointer gives, kept inside the box.
    fn centre(&self) -> OwnCentre {
        let (lo, hi) = self.bounds;
        let p = Point::new(self.to.x - self.origin.x, self.to.y - self.origin.y);
        OwnCentre::clamped((p.x - lo.x) / (hi.x - lo.x), (p.y - lo.y) / (hi.y - lo.y))
    }
}

/// The current centre handle and its drag (session state, no step).
#[derive(Debug, Default)]
pub(in crate::session) struct CentreState {
    current: Option<CentreRef>,
    drag: Option<CentreDrag>,
}

/// One centre handle drawn now.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session) struct CentreHandle {
    pub(in crate::session) at: CentreRef,
    /// The centre in document mm.
    pub(in crate::session) point: Point,
    /// Whether the item has an own centre (or one is being dragged).
    pub(in crate::session) own: bool,
    bounds: Bounds,
}

/// The stored centres of a page's Circular operations, by operation and item key text.
pub(in crate::session) type CentreRecords = HashMap<NodeId, BTreeMap<String, Value>>;

/// The membership key text of the item `leaf` runs as in `op`: the nearest key of its chain the
/// operation holds.
pub(super) fn target_key(op: &OperationSnapshot, leaf: &IndexedLeaf) -> Option<String> {
    leaf.chain
        .iter()
        .find(|key| op.members.contains(key))
        .map(|key| member_key_text(key))
}

pub(super) fn in_box(centre: OwnCentre, (lo, hi): Bounds) -> Point {
    Point::new(
        lo.x + (hi.x - lo.x) * centre.u(),
        lo.y + (hi.y - lo.y) * centre.v(),
    )
}

fn circular(op: &OperationSnapshot) -> bool {
    EmbroideryPage::kind_of(op) == Some(OpKind::Circular)
}

impl Session {
    /// The live centre drag, once it has left the dead zone.
    pub(in crate::session) fn centre_drag_live(&self) -> bool {
        self.manufacturing
            .embroidery
            .centre
            .drag
            .as_ref()
            .is_some_and(|d| d.live)
    }

    /// The stored centres of `page`'s Circular operations.
    pub(in crate::session) fn centre_records(&self, page: &EmbroideryPage) -> CentreRecords {
        page.operations
            .iter()
            .filter(|op| circular(op))
            .filter_map(|op| {
                let records = self
                    .document
                    .operation_records(op.id, ItemRecord::Centre)
                    .ok()?;
                (!records.is_empty()).then_some((op.id, records))
            })
            .collect()
    }

    /// The own centre (page mm) the area `item` of `leaf` takes in the Circular operation `op`,
    /// and whether its register is damaged (it then takes its centroid, criterion 92): the live
    /// drag's, else the stored one in the area's box; `None` and `false` in any other kind.
    pub(in crate::session) fn own_centre_of(
        &self,
        records: &CentreRecords,
        op: &OperationSnapshot,
        leaf: &IndexedLeaf,
        item: &PlanItem,
    ) -> (Option<Point>, bool) {
        if !circular(op) {
            return (None, false);
        }
        let (Some(key), Some(bounds)) = (target_key(op, leaf), area_bounds(item)) else {
            return (None, false);
        };
        if let Some(drag) = self
            .manufacturing
            .embroidery
            .centre
            .drag
            .as_ref()
            .filter(|d| d.live && d.at.op == op.id && d.at.key == key)
        {
            return (Some(in_box(drag.centre(), bounds)), false);
        }
        match records.get(&op.id).and_then(|r| r.get(&key)) {
            None => (None, false),
            Some(value) => match read_own_centre(value) {
                Ok(centre) => (Some(in_box(centre, bounds)), false),
                Err(_) => (None, true),
            },
        }
    }

    /// The centre handles of the selected items in Circular operations (UX 21.7): none in the
    /// Toolpath view, during a transform drag or beyond 50 items.
    pub(in crate::session) fn centre_handles(&self) -> Vec<CentreHandle> {
        let selected = self.selection.ids();
        if selected.is_empty() || self.toolpath_view_on() || self.select.drag_in_flight() {
            return Vec::new();
        }
        let Some(page) = self.active_embroidery() else {
            return Vec::new();
        };
        if !page.operations.iter().any(circular) {
            return Vec::new();
        }
        let Some(manufacturing) = self.document.manufacturing(page.id) else {
            return Vec::new();
        };
        let leaves = self.output_leaves(&manufacturing);
        let geometry = self.leaf_geometries(&manufacturing, &leaves);
        let records = self.centre_records(&page);
        let is_selected = |node: NodeId| {
            selected.contains(&node)
                || self
                    .document
                    .node_chain(node)
                    .iter()
                    .any(|id| selected.contains(id))
        };
        let origin = page.page.origin;
        let mut out = Vec::new();
        let members = family_members(&page.operations, &leaves);
        for (op, members) in page.operations.iter().zip(&members) {
            if !circular(op) {
                continue;
            }
            let settings = page.effective(OpKind::Circular, op).0;
            for &at in members {
                let leaf = &leaves[at];
                let (Some(area), Some(key)) = (select_id(leaf), target_key(op, leaf)) else {
                    continue;
                };
                if !is_selected(area) {
                    continue;
                }
                let (mut items, _) = self.embroidery_items(&[at], &leaves, &geometry);
                let Some(mut item) = items.pop() else {
                    continue;
                };
                let Some(bounds) = area_bounds(&item) else {
                    continue;
                };
                item.centre = self.own_centre_of(&records, op, leaf, &item).0;
                let Some(centre) = circular_centre(settings, &item) else {
                    continue;
                };
                out.push(CentreHandle {
                    at: CentreRef {
                        op: op.id,
                        key,
                        area,
                    },
                    point: Point::new(origin.x + centre.x, origin.y + centre.y),
                    own: item.centre.is_some(),
                    bounds,
                });
                if out.len() > MAX_HANDLES {
                    return Vec::new();
                }
            }
        }
        out
    }

    fn centre_handle_at(&self, point: Point) -> Option<CentreHandle> {
        let radius = self.transform_handle_tolerances().param_hit.as_mm();
        self.centre_handles()
            .into_iter()
            .map(|h| (h.point.vector_to(point).length(), h))
            .filter(|(d, _)| *d <= radius)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, h)| h)
    }

    /// A press on a centre handle: it becomes current and its drag starts. Whether it took it.
    pub(in crate::session) fn centre_press(&mut self, point: Point) -> bool {
        let Some(handle) = self.centre_handle_at(point) else {
            self.manufacturing.embroidery.centre.current = None;
            // Then a start or end marker (criteria 107, 108).
            return self.sewing_marker_press(point);
        };
        self.manufacturing.embroidery.markers = super::marker_drag::MarkerState::default();
        let Some(origin) = self.active_embroidery().map(|p| p.page.origin) else {
            return false;
        };
        let state = &mut self.manufacturing.embroidery.centre;
        state.current = Some(handle.at.clone());
        state.drag = Some(CentreDrag {
            at: handle.at,
            from: point,
            to: handle.point,
            live: false,
            bounds: handle.bounds,
            origin,
        });
        true
    }

    /// Whether the pointer at `point` is over a centre handle or one is held.
    pub(in crate::session) fn centre_hovered(&self, point: Point) -> bool {
        self.manufacturing.embroidery.centre.drag.is_some()
            || self.centre_handle_at(point).is_some()
            || self.sewing_marker_hovered(point)
    }

    /// The pointer moved to `point` with a centre held: it follows freely, no snap (UX 21.7), and
    /// the item's rows redraw from it. Whether one is held.
    pub(in crate::session) fn centre_drag_move(&mut self, point: Point) -> bool {
        let scale = self.view().scale();
        let Some(drag) = self.manufacturing.embroidery.centre.drag.as_mut() else {
            return self.sewing_marker_drag_move(point);
        };
        if !drag.live {
            if drag.from.vector_to(point).length() * scale < DEAD_ZONE_PX {
                return true;
            }
            drag.live = true;
        }
        drag.to = point;
        true
    }

    /// The release of a centre drag: one step "Move centre" when it moved.
    pub(in crate::session) fn centre_drag_end(&mut self, point: Point) -> bool {
        if self.manufacturing.embroidery.centre.drag.is_none() {
            return self.sewing_marker_drag_end(point);
        }
        if !self.centre_drag_move(point) {
            return false;
        }
        let Some(drag) = self.manufacturing.embroidery.centre.drag.take() else {
            return false;
        };
        if !drag.live {
            return true;
        }
        let writes: Vec<RecordWrite> = vec![(
            ItemRecord::Centre,
            drag.at.key.clone(),
            Some(drag.centre().to_map()),
        )];
        self.write_item_records(drag.at.op, &writes, MOVE_CENTRE_COMMIT_LABEL);
        true
    }

    /// Escape or a lost pointer during a centre drag: nothing is written.
    pub(in crate::session) fn cancel_centre_drag(&mut self) -> bool {
        self.manufacturing.embroidery.centre.drag.take().is_some()
            | self.cancel_sewing_marker_drag()
    }

    /// Escape: clears the current centre handle; whether there was one.
    pub(in crate::session) fn centre_escape(&mut self) -> bool {
        self.manufacturing
            .embroidery
            .centre
            .current
            .take()
            .is_some()
            | self.sewing_marker_escape()
    }

    /// Delete or Backspace with a current centre handle: its own centre goes ("Reset centre"),
    /// never the item. Whether a handle was current.
    pub(in crate::session) fn reset_current_centre(&mut self) -> bool {
        let Some(current) = self.manufacturing.embroidery.centre.current.take() else {
            return self.delete_current_sewing_marker();
        };
        // A handle no longer shown (the selection or the page changed) leaves Delete alone.
        if !self.centre_handles().iter().any(|h| h.at == current) {
            return false;
        }
        let writes: Vec<RecordWrite> = vec![(ItemRecord::Centre, current.key, None)];
        self.write_item_records(current.op, &writes, RESET_CENTRE_COMMIT_LABEL);
        true
    }

    /// Reset centre of the item part: the selected items of `op` take their centroid again, one
    /// step "Reset centre". Whether anything changed.
    pub(in crate::session) fn reset_selection_centres(&mut self, op: NodeId) -> bool {
        let mut writes: Vec<RecordWrite> = Vec::new();
        for handle in self.centre_handles() {
            if handle.at.op == op
                && handle.own
                && !writes.iter().any(|(_, key, _)| *key == handle.at.key)
            {
                writes.push((ItemRecord::Centre, handle.at.key, None));
            }
        }
        self.write_item_records(op, &writes, RESET_CENTRE_COMMIT_LABEL)
    }

    /// The item part of the unfolded Circular row `op` while a selected item runs in it
    /// (UX 21.7): `{ own }`, whether one of them has an own centre; `None` otherwise.
    pub(in crate::session) fn item_centre_view(&self, op: NodeId) -> Option<Value> {
        let handles: Vec<CentreHandle> = self
            .centre_handles()
            .into_iter()
            .filter(|h| h.at.op == op)
            .collect();
        (!handles.is_empty()).then(|| json!({ "own": handles.iter().any(|h| h.own) }))
    }

    /// The centre handles over the drawing: the Parameter handle, filled while held, the hover
    /// ground under the pointer.
    pub(in crate::session) fn centre_handles_draw_list(&self) -> DrawList {
        let handles = self.centre_handles();
        if handles.is_empty() {
            return DrawList::default();
        }
        let state = &self.manufacturing.embroidery.centre;
        let held = state.drag.as_ref().map(|d| &d.at);
        let hovered = self
            .pointer_position
            .filter(|_| held.is_none())
            .and_then(|p| self.centre_handle_at(p))
            .map(|h| h.at);
        let glyphs = handles
            .iter()
            .map(|h| TransformHandleGlyph {
                position: h.point,
                kind: TransformGlyphKind::Parameter,
                dragging: held == Some(&h.at),
                hovered: hovered.as_ref() == Some(&h.at),
            })
            .collect();
        build_transform_draw_list(
            self.view(),
            &TransformDecorationInput {
                handles: glyphs,
                device_pixel_ratio: self.device_pixel_ratio,
                ..TransformDecorationInput::default()
            },
        )
    }
}
