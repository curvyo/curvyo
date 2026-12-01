//! The drags of the sewing markers on an embroidery page (`specs/0160-embroidery` criteria 107,
//! 108, 113, 117; `ux-notes.md` 23.3, 23.4): a press makes a marker current, a closed line's start
//! slides along its path, a fill's marker moves inside its area, the item redraws on every move,
//! and a release or Delete writes one step for the dragged item only.

use curvyo_document_core::own_entries::Entry;
use curvyo_document_core::own_tabs::PathFraction;
use curvyo_document_core::{
    AUTOMATIC_END_COMMIT_LABEL, AUTOMATIC_START_COMMIT_LABEL, MOVE_END_POINT_COMMIT_LABEL,
    MOVE_START_POINT_COMMIT_LABEL, NodeId, Point, RecordWrite,
};
use curvyo_embroidery_core::ItemSewing;

use super::super::Session;
use super::item_sewing::{Marker, Selected, entry_write, fill_ends_write};
use super::markers::{MarkerPath, MarkerRef, SewingMarker, Which};
use super::marks_geometry::{inside, nearest_on, nearest_on_rings, point_at};

/// A press and release closer than this on screen is a click, not a drag.
const DEAD_ZONE_PX: f64 = 3.0;
/// A start snaps to a node within this along the path (criterion 107).
const SNAP_PX: f64 = 8.0;
/// A marker's hit radius (UX 23.4).
const HIT_PX: f64 = 12.0;

/// A marker drag in flight: the marker, where it was pressed, the arc along a ring or the point
/// in an area it is at now.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::session) struct MarkerDrag {
    pub(super) marker: SewingMarker,
    pub(super) from: Point,
    pub(super) live: bool,
    pub(super) arc: f64,
    pub(super) to: Point,
    pub(super) snapped: bool,
}

impl MarkerDrag {
    /// Where the held marker is now, document mm, and its tip direction.
    pub(super) fn now(&self) -> (Point, (f64, f64)) {
        match &self.marker.path {
            MarkerPath::Ring { ring, reversed, .. } => {
                let (p, (dx, dy)) = point_at(ring, self.arc);
                (p, if *reversed { (-dx, -dy) } else { (dx, dy) })
            }
            MarkerPath::Area { .. } => (self.to, self.marker.direction),
        }
    }
}

/// The current marker and its drag (session state, no step).
#[derive(Debug, Default)]
pub(in crate::session) struct MarkerState {
    pub(super) current: Option<MarkerRef>,
    pub(super) drag: Option<MarkerDrag>,
}

impl Session {
    fn sewing_marker_at(&self, point: Point) -> Option<SewingMarker> {
        let radius = HIT_PX / self.view().scale().max(f64::MIN_POSITIVE);
        self.sewing_marks()
            .markers
            .into_iter()
            .map(|m| (m.point.vector_to(point).length(), m))
            .filter(|(d, _)| *d <= radius)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, m)| m)
    }

    /// A press on a sewing marker: it becomes current and its drag starts. Whether it took it.
    pub(in crate::session) fn sewing_marker_press(&mut self, point: Point) -> bool {
        let Some(marker) = self.sewing_marker_at(point) else {
            self.manufacturing.embroidery.markers.current = None;
            return false;
        };
        let arc = match &marker.path {
            MarkerPath::Ring { ring, .. } => nearest_on(ring, marker.point).0,
            MarkerPath::Area { .. } => 0.0,
        };
        let state = &mut self.manufacturing.embroidery.markers;
        state.current = Some(marker.at.clone());
        state.drag = Some(MarkerDrag {
            to: marker.point,
            marker,
            from: point,
            live: false,
            arc,
            snapped: false,
        });
        true
    }

    /// Whether the pointer at `point` is over a sewing marker or one is held.
    pub(in crate::session) fn sewing_marker_hovered(&self, point: Point) -> bool {
        self.manufacturing.embroidery.markers.drag.is_some()
            || self.sewing_marker_at(point).is_some()
    }

    /// The pointer moved to `point` with a marker held: a closed line's start slides along its
    /// path and snaps to a node within 8 px unless Alt is held; a fill's marker follows inside the
    /// area and holds at its nearest point outside it. Whether one is held.
    pub(in crate::session) fn sewing_marker_drag_move(&mut self, point: Point) -> bool {
        let scale = self.view().scale();
        let alt = self.held.alt;
        let Some(drag) = self.manufacturing.embroidery.markers.drag.as_mut() else {
            return false;
        };
        if !drag.live {
            if drag.from.vector_to(point).length() * scale < DEAD_ZONE_PX {
                return true;
            }
            drag.live = true;
        }
        match &drag.marker.path {
            MarkerPath::Ring {
                ring, nodes, total, ..
            } => {
                let (mut arc, _) = nearest_on(ring, point);
                drag.snapped = false;
                if !alt {
                    let snap = SNAP_PX / scale;
                    let near = nodes
                        .iter()
                        .map(|&node| {
                            let d = (node - arc).abs();
                            (d.min(total - d), node)
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((d, node)) = near
                        && d <= snap
                    {
                        arc = node;
                        drag.snapped = true;
                    }
                }
                drag.arc = arc;
            }
            MarkerPath::Area { rings } => {
                drag.to = if inside(rings, point) {
                    point
                } else {
                    nearest_on_rings(rings, point).unwrap_or(drag.to)
                };
            }
        }
        true
    }

    /// The release of a marker drag: one step "Move start point" or "Move end point" when it
    /// moved, for the dragged item only.
    pub(in crate::session) fn sewing_marker_drag_end(&mut self, point: Point) -> bool {
        if !self.sewing_marker_drag_move(point) {
            return false;
        }
        let Some(drag) = self.manufacturing.embroidery.markers.drag.take() else {
            return false;
        };
        if !drag.live {
            return true;
        }
        let at = &drag.marker.at;
        let Some(origin) = self.active_embroidery().map(|p| p.page.origin) else {
            return true;
        };
        let write = match (&drag.marker.path, at.which) {
            (MarkerPath::Ring { total, .. }, Which::Outline(i)) => {
                let fraction = PathFraction::of(drag.arc / total.max(f64::MIN_POSITIVE));
                self.entry_start_write(at, i, Some(fraction))
            }
            (MarkerPath::Area { .. }, Which::Fill(marker)) => {
                let page_point = Point::new(drag.to.x - origin.x, drag.to.y - origin.y);
                self.marker_item(at)
                    .and_then(|item| item.fill_marker_write(marker, page_point))
            }
            _ => None,
        };
        let label = if at.which == Which::Fill(Marker::End) {
            MOVE_END_POINT_COMMIT_LABEL
        } else {
            MOVE_START_POINT_COMMIT_LABEL
        };
        if let Some(write) = write {
            self.write_item_records(at.op, &[write], label);
        }
        true
    }

    /// The selected item a marker belongs to.
    fn marker_item(&self, at: &MarkerRef) -> Option<Selected> {
        let (page, snapshot, _) = self.sewing_op(at.op)?;
        self.selected_in(&page, &snapshot)
            .into_iter()
            .find(|s| s.key == at.key)
    }

    /// The write that sets outline `index`'s start of the marker's item to `start`, its
    /// direction kept; `None` when nothing changes.
    fn entry_start_write(
        &self,
        at: &MarkerRef,
        index: usize,
        start: Option<PathFraction>,
    ) -> Option<RecordWrite> {
        let item = self.marker_item(at)?;
        let mut register = item.entries.clone();
        let reference = index.to_string();
        let direction = register.get(&reference).and_then(|e| e.direction);
        register.set(reference, Entry::new(start, direction));
        (register != item.entries).then(|| entry_write(item.key, &register))
    }

    /// Escape or a lost pointer during a marker drag: nothing is written.
    pub(in crate::session) fn cancel_sewing_marker_drag(&mut self) -> bool {
        self.manufacturing.embroidery.markers.drag.take().is_some()
    }

    /// Escape: clears the current marker; whether there was one.
    pub(in crate::session) fn sewing_marker_escape(&mut self) -> bool {
        self.manufacturing
            .embroidery
            .markers
            .current
            .take()
            .is_some()
    }

    /// Delete or Backspace with a current marker: a set one returns to Automatic ("Automatic
    /// start" or "Automatic end"), never the item. Whether a shown marker was current.
    pub(in crate::session) fn delete_current_sewing_marker(&mut self) -> bool {
        let Some(current) = self.manufacturing.embroidery.markers.current.take() else {
            return false;
        };
        // A marker no longer shown (the selection or the page changed) leaves Delete alone; an
        // Automatic one takes it and writes nothing, never deleting the item.
        let Some(set) = self
            .sewing_marks()
            .markers
            .iter()
            .find(|m| m.at == current)
            .map(|m| m.set)
        else {
            return false;
        };
        if !set {
            return true;
        }
        let (write, label) = match current.which {
            Which::Outline(i) => (
                self.entry_start_write(&current, i, None),
                AUTOMATIC_START_COMMIT_LABEL,
            ),
            Which::Fill(marker) => {
                let write = self.marker_item(&current).map(|item| {
                    let mut ends = item.ends;
                    match marker {
                        Marker::Start => ends.start = None,
                        Marker::End => ends.end = None,
                    }
                    fill_ends_write(item.key, ends)
                });
                let label = if marker == Marker::End {
                    AUTOMATIC_END_COMMIT_LABEL
                } else {
                    AUTOMATIC_START_COMMIT_LABEL
                };
                (write, label)
            }
        };
        if let Some(write) = write {
            self.write_item_records(current.op, &[write], label);
        }
        true
    }

    /// The readout of a closed line's start drag: "Start · 12.50 mm" along the path, " · node".
    pub(in crate::session) fn sewing_marker_readout(
        &self,
    ) -> Option<super::super::shapes::LiveReadout> {
        let drag = self.manufacturing.embroidery.markers.drag.as_ref()?;
        if !matches!(drag.marker.path, MarkerPath::Ring { .. }) {
            return None;
        }
        let mut text = format!("Start · {:.2} mm", drag.arc);
        if drag.snapped {
            text.push_str(" · node");
        }
        Some(super::super::shapes::LiveReadout {
            text,
            anchor: self.pointer_position?,
        })
    }

    /// The live drag's marker on the item `key` of `op` (criteria 113, 117: the item redraws on
    /// every pointer move): its start fraction or fill marker in place of the stored one.
    pub(in crate::session) fn live_marker_sewing(
        &self,
        op: NodeId,
        key: &str,
        origin: Point,
        sewing: &mut ItemSewing,
    ) {
        let Some(drag) = self
            .manufacturing
            .embroidery
            .markers
            .drag
            .as_ref()
            .filter(|d| d.live && d.marker.at.op == op && d.marker.at.key == key)
        else {
            return;
        };
        match (&drag.marker.path, drag.marker.at.which) {
            (MarkerPath::Ring { total, .. }, Which::Outline(i)) => {
                if sewing.entries.len() <= i {
                    sewing.entries.resize(i + 1, None);
                }
                let fraction = PathFraction::of(drag.arc / total.max(f64::MIN_POSITIVE));
                let direction = sewing.entries[i].and_then(|e| e.direction);
                sewing.entries[i] = Entry::new(Some(fraction), direction);
            }
            (MarkerPath::Area { .. }, Which::Fill(marker)) => {
                let at = Point::new(drag.to.x - origin.x, drag.to.y - origin.y);
                match marker {
                    Marker::Start => sewing.fill_start = Some(at),
                    Marker::End => sewing.fill_end = Some(at),
                }
            }
            _ => {}
        }
    }
}
