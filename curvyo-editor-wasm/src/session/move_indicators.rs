//! What `Session` reports about a move drag in flight, for the draw list, the
//! readout and the DOM badges (`specs/0010-edit-interaction-polish/adrs.md`,
//! decision 5; criteria 26, 27, 33, 37).

use curvyo_document_core::{ObjectSnapshot, Point, Vec2};
use curvyo_render_core::{LockedAxis, MoveAxes};
use curvyo_ui_core::{Axis, PressTarget, classify_press_with_artwork};

use super::shapes::LiveReadout;
use super::{Session, Tool};

/// The canvas size assumed before the host's first size report, CSS pixels.
const FALLBACK_CANVAS_PX: f64 = 4096.0;

/// The two modifier badges of a move, a pure read of the cached modifiers, the
/// pointer, the press classification and the drag: the DOM places them and
/// carries no rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveIndicators {
    /// The plus badge: a copy drag runs, or a press with Ctrl held here would
    /// start a move.
    pub copy_badge: bool,
    /// The minus badge: a Ctrl marquee or lasso runs, or a press with Ctrl
    /// held here would arm one. It removes from the selection what the
    /// gesture finds (`advanced-selection`).
    pub remove_badge: bool,
    /// The lock badge: the axis a move past the dead zone is locked to.
    pub lock: Option<Axis>,
}

impl Session {
    /// The badges to show right now. The plus badge follows Ctrl and the
    /// press's own classification (never on empty canvas, where Ctrl belongs
    /// to the marquee); it stays while Ctrl is held after Escape cancelled a
    /// drag, because it is recomputed from the held key. The lock badge shows
    /// only while a move drag past the dead zone is locked, never before the
    /// press (before it Shift means "add to selection").
    #[must_use]
    pub fn move_indicators(&self) -> MoveIndicators {
        let none = MoveIndicators {
            copy_badge: false,
            remove_badge: false,
            lock: None,
        };
        // Sketch has no Vector move or marquee: Ctrl locks a drawing direction there, shown by
        // the angle lock badge (`Session::sketch_angle_lock_badge`).
        if self.workbench() == super::Workbench::Sketch {
            return none;
        }
        if self.tool == Tool::Node {
            // The lock badge of a segment bend (`0031` criterion 13).
            // The minus badge of a Ctrl node marquee (`0053` UX notes).
            return MoveIndicators {
                lock: self
                    .live_bend()
                    .and_then(|bend| bend.axis)
                    .or_else(|| self.live_node_move().and_then(|live| live.axis)),
                remove_badge: self.node_remove_badge(),
                ..none
            };
        }
        if self.tool == Tool::Trace {
            // The minus badge while a subtracted region is drawn: a rectangle from its press, a
            // lasso from its first corner (`specs/0114` criterion 8, UX notes §5).
            return MoveIndicators {
                remove_badge: self.trace_mask_drawing_subtracted(),
                ..none
            };
        }
        if self.tool == Tool::Offset {
            // A drag that makes a new object shows the copy's plus (`specs/0038-path-offset`
            // criterion 15).
            return MoveIndicators {
                copy_badge: self.offset_drag_makes_copy(),
                ..none
            };
        }
        if self.tool != Tool::Select {
            return none;
        }
        let Some(pointer) = self.pointer_position else {
            return none;
        };
        let snap_offset = self
            .snapping
            .last_result()
            .map_or(curvyo_document_core::Vec2::ZERO, |r| r.offset);
        let lock = self
            .select
            .live_move_snapped(
                pointer,
                self.held.shift,
                self.held.ctrl && !self.held.alt,
                snap_offset,
            )
            .and_then(|live| live.axis);
        // A parameter handle drag with Shift held writes a copy: the plus badge, never before
        // the press (`specs/0073-parameter-handle-clone` criterion 5).
        if self.select.param_copy_in_flight() {
            return MoveIndicators {
                copy_badge: true,
                ..none
            };
        }
        // With Ctrl held a press either begins a move (copy: plus), or arms
        // a marquee or, with Alt, a lasso (remove: minus), never both, as
        // `classify_press` is the very rule the press acts on.
        let (copy_badge, remove_badge) = if !self.held.ctrl {
            (false, false)
        } else if self.select.drag_in_flight() {
            (
                self.select.move_in_flight() && !self.held.alt,
                self.select.gesture_kind().is_some(),
            )
        } else {
            let (objects, pickable) = (self.objects(), self.pickable_objects());
            let artwork = |path: &_| self.width_artwork(path);
            let target = classify_press_with_artwork(
                &objects,
                &pickable,
                &self.selection,
                pointer,
                self.object_tolerance(),
                self.transform_handle_tolerances(),
                self.held,
                &artwork,
                self.units().clip_mask(),
            );
            // A CNC page's stock moves by its outline only (`specs/5mrn-cnc-stock-on-canvas` 4).
            let target = self.select.outline_only_press(
                target,
                &objects,
                &self.selection,
                &pickable,
                pointer,
                self.object_tolerance(),
                &artwork,
            );
            (
                target.begins_move(),
                matches!(target, PressTarget::Empty | PressTarget::Lasso),
            )
        };
        MoveIndicators {
            copy_badge,
            remove_badge,
            lock,
        }
    }

    /// The origin axes of an axis-locked move: through the selection's start
    /// centre (where the centre handle was at the press), spanning the whole
    /// viewport. `None` unless a move past the dead zone is locked.
    pub(super) fn move_axes_in(&self, objects: &[ObjectSnapshot]) -> Option<MoveAxes> {
        if self.tool != Tool::Select {
            return None;
        }
        let pointer = self.pointer_position?;
        let snap_offset = self
            .snapping
            .last_result()
            .map_or(curvyo_document_core::Vec2::ZERO, |r| r.offset);
        let live = self.select.live_move_snapped(
            pointer,
            self.held.shift,
            self.held.ctrl && !self.held.alt,
            snap_offset,
        )?;
        let locked = match live.axis? {
            Axis::X => LockedAxis::Horizontal,
            Axis::Y => LockedAxis::Vertical,
        };
        let centre = self.selection_centre(objects)?;
        Some(self.axes_through(centre, locked))
    }

    /// The two full-viewport origin axes through `centre`, `locked` the one in force.
    fn axes_through(&self, centre: Point, locked: LockedAxis) -> MoveAxes {
        let (width, height) = self.viewport.canvas_size();
        let (width, height) = if width > 0.0 && height > 0.0 {
            (width, height)
        } else {
            (FALLBACK_CANVAS_PX, FALLBACK_CANVAS_PX)
        };
        let view = self.view();
        let (top_left, bottom_right) = (
            view.screen_to_document(0.0, 0.0),
            view.screen_to_document(width, height),
        );
        MoveAxes {
            horizontal: (
                Point::new(top_left.x, centre.y),
                Point::new(bottom_right.x, centre.y),
            ),
            vertical: (
                Point::new(centre.x, top_left.y),
                Point::new(centre.x, bottom_right.y),
            ),
            locked,
            device_pixel_ratio: self.device_pixel_ratio,
        }
    }

    /// The node or handle drag in flight past the drag threshold, as the pointer now would
    /// resolve it (`0172` criteria 1, 4, 6).
    pub(super) fn live_node_move(&self) -> Option<curvyo_ui_core::LiveNodeMove> {
        if self.tool != Tool::Node {
            return None;
        }
        let pointer = self.pointer_position?;
        self.node
            .live_node_move(pointer, self.held.shift, self.node_snap_offset())
    }

    /// The origin axes of an axis-locked node or handle drag: through the dragged node (for a
    /// handle, its end) at the press, spanning the viewport (`0172` criterion 6).
    pub(super) fn node_move_axes(&self) -> Option<MoveAxes> {
        let live = self.live_node_move()?;
        let locked = match live.axis? {
            Axis::X => LockedAxis::Horizontal,
            Axis::Y => LockedAxis::Vertical,
        };
        Some(self.axes_through(live.origin, locked))
    }

    /// The readout of a node or handle drag past the drag threshold: the displacement from the
    /// press after any lock, the locked axis reading 0.0 (`0172` criterion 6).
    pub(super) fn node_move_readout(&self) -> Option<LiveReadout> {
        let anchor = self.pointer_position?;
        let live = self.live_node_move()?;
        Some(LiveReadout {
            text: move_readout_text(live.offset, false),
            anchor,
        })
    }

    /// The centre of the box around the selected objects as they are
    /// committed: the centre handle's position.
    fn selection_centre(&self, objects: &[ObjectSnapshot]) -> Option<Point> {
        // A multi-selection: the centre of the group box, where its centre
        // handle is (`specs/0019-multi-object-transform/` criterion 17).
        if let Some(centre) = self.group_centre(objects) {
            return Some(centre);
        }
        let mut corners = Vec::new();
        for object in objects
            .iter()
            .filter(|object| self.selection.contains(object.id()))
        {
            corners.extend(self.cached_oriented_bounds(object)?.document_corners());
        }
        let (first, rest) = corners.split_first()?;
        let (low, high) = rest.iter().fold((*first, *first), |(low, high), p| {
            (
                Point::new(low.x.min(p.x), low.y.min(p.y)),
                Point::new(high.x.max(p.x), high.y.max(p.y)),
            )
        });
        Some(Point::new(
            f64::midpoint(low.x, high.x),
            f64::midpoint(low.y, high.y),
        ))
    }

    /// The readout of a segment bend past the drag threshold: the displacement from the press,
    /// after any axis lock (`0031` criterion 16).
    pub(super) fn bend_readout(&self) -> Option<LiveReadout> {
        let anchor = self.pointer_position?;
        let bend = self.live_bend()?;
        Some(LiveReadout {
            text: move_readout_text(bend.displacement, false),
            anchor,
        })
    }

    /// The readout of a move drag past the dead zone: the offset a release
    /// would commit, after any axis lock, with " Copy" in copy mode.
    pub(super) fn move_readout(&self) -> Option<LiveReadout> {
        let anchor = self.pointer_position?;
        let snap_offset = self
            .snapping
            .last_result()
            .map_or(curvyo_document_core::Vec2::ZERO, |r| r.offset);
        let live = self.select.live_move_snapped(
            anchor,
            self.held.shift,
            self.held.ctrl && !self.held.alt,
            snap_offset,
        )?;
        // Over a laser page the Drop badge says Copy: the readout does not say it again
        // (`specs/0100` UX review).
        let copy_word = live.copy
            && self
                .clone_drop_answer()
                .is_none_or(|a| a.badge == super::DropBadge::None);
        Some(LiveReadout {
            text: move_readout_text(live.offset, copy_word),
            anchor,
        })
    }
}

/// `Δ 12.5, −3.0 mm`, with ` Copy` for a copy: X right, Y down, one decimal,
/// a real minus sign (U+2212) in the readout only.
pub(super) fn move_readout_text(offset: Vec2, copy: bool) -> String {
    let suffix = if copy { " Copy" } else { "" };
    format!(
        "Δ {}, {} mm{suffix}",
        signed_mm(offset.x),
        signed_mm(offset.y)
    )
}

/// One decimal; a value that rounds to zero shows no sign.
fn signed_mm(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded == 0.0 {
        "0.0".to_string()
    } else if rounded < 0.0 {
        format!("\u{2212}{:.1}", -rounded)
    } else {
        format!("{rounded:.1}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_readout_uses_a_real_minus_and_one_decimal() {
        assert_eq!(
            move_readout_text(Vec2::new(12.5, -3.0), false),
            "Δ 12.5, \u{2212}3.0 mm"
        );
        assert_eq!(
            move_readout_text(Vec2::new(30.0, 0.0), true),
            "Δ 30.0, 0.0 mm Copy"
        );
        assert_eq!(
            move_readout_text(Vec2::new(-0.04, 0.04), false),
            "Δ 0.0, 0.0 mm",
            "no negative zero"
        );
    }
}
