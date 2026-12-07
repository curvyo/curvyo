//! The Select tool's two selection gestures (`specs/0014-advanced-selection/
//! specification.md`): the marquee a press on empty canvas arms (criteria
//! 8 to 15) and the lasso a press with Alt held arms (criteria 16 to 20). The
//! kind is chosen once, at the press, and is the variant of `SelectDrag`, so
//! there is no transition between the two. Both resolve on release with the
//! modifiers of that moment. Since `specs/s4h2-select-lasso-area/` the lasso is
//! a closed area, not a touch line.

use curvyo_document_core::{NodeId, ObjectSnapshot, Point, Tolerance};
use curvyo_geometry_core::LassoEnvelope;

use super::cycle::ClickCycle;
use super::lasso_area::LassoArea;
use super::{SelectDrag, SelectTool};
use crate::lasso_line::LassoLine;
use crate::marquee::{MarqueeMode, units_in_marquee_with_artwork};
use crate::modifiers::Modifiers;
use crate::object_selection::{ObjectSelection, SelectionCombine};
use crate::transform_drag::DragOrigin;

/// The slack of the marquee's box comparisons, millimetres: an edge exactly
/// on the rectangle counts as inside, and rounding does not decide it.
const BOX_TOLERANCE: Tolerance = Tolerance::from_mm(1e-6);

/// A marquee in flight: armed by a press on empty canvas with Alt up.
#[derive(Debug, Clone)]
pub(super) struct MarqueeDrag {
    pub(super) origin: DragOrigin,
}

/// What the lasso selects at one pointer position: its outer envelope and the units in it.
#[derive(Debug, Clone)]
struct LassoResult {
    envelope: LassoEnvelope,
    inside: Vec<NodeId>,
}

/// A lasso in flight: armed by a press with Alt down, anywhere. The candidates are read once at
/// the press. The result for a pointer position (envelope and selected units) is computed the
/// first time something reads it and kept until the pointer moves, so the overlay, the rings,
/// the legend and the release share one computation and events no frame reads cost nothing.
#[derive(Debug, Clone)]
pub(super) struct LassoDrag {
    pub(super) line: LassoLine,
    /// The hit tolerance at the press, used by the Alt-click.
    tolerance: Tolerance,
    area: std::sync::Arc<LassoArea>,
    /// The pointer position the result is for; `None` before the dead zone is left.
    at: Option<Point>,
    result: std::cell::OnceCell<LassoResult>,
}

impl LassoDrag {
    pub(super) fn new(origin: DragOrigin, tolerance: Tolerance, area: LassoArea) -> Self {
        Self {
            line: LassoLine::new(origin),
            tolerance,
            area: std::sync::Arc::new(area),
            at: None,
            result: std::cell::OnceCell::new(),
        }
    }

    /// Records the pointer; once the drag has left the dead zone the result is for this point.
    fn pointer_moved(&mut self, point: Point) {
        self.line.note(point);
        if self.line.origin.is_active_at(point) && self.at != Some(point) {
            self.at = Some(point);
            self.result = std::cell::OnceCell::new();
        }
    }

    /// The result at the last pointer position; `None` before the dead zone is left.
    fn result(&self) -> Option<&LassoResult> {
        let at = self.at?;
        Some(self.result.get_or_init(|| {
            let line = self.line.line_to(at);
            let envelope = LassoEnvelope::of(&line);
            let inside = self.area.units_in(&line, &envelope);
            LassoResult { envelope, inside }
        }))
    }
}

/// The geometry of a gesture for drawing it.
#[derive(Debug, Clone, PartialEq)]
pub enum GestureShape {
    /// The marquee rectangle from the press `from` to the pointer `to`, with
    /// the mode that decides its colour and what it selects.
    Box {
        /// The press point.
        from: Point,
        /// The pointer.
        to: Point,
        /// What the box selects right now (direction, inverted by Alt).
        mode: MarqueeMode,
    },
    /// The lasso's closed area: the freehand line ending at the pointer, closed back to the
    /// press by a straight segment.
    Area(Vec<Point>),
}

/// A gesture past its dead zone, as it would resolve with the modifiers of
/// this moment: read live for the overlay and the legend, so a modifier
/// change reaches them with the pointer at rest (criterion 14).
#[derive(Debug, Clone, PartialEq)]
pub struct LiveGesture {
    /// What to draw.
    pub shape: GestureShape,
    /// How the result combines with the selection on release.
    pub combine: SelectionCombine,
}

/// Which selection gesture a press armed, from the press on (the cursor
/// follows it before any movement).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureKind {
    /// A marquee box.
    Marquee,
    /// A closed lasso area.
    Lasso,
}

impl SelectTool {
    /// Records the pointer for a gesture in flight.
    pub(super) fn gesture_pointer_moved(&mut self, point: Point) {
        match &mut self.drag {
            SelectDrag::Marquee(drag) => drag.origin.note(point),
            SelectDrag::Lasso(drag) => drag.pointer_moved(point),
            SelectDrag::None
            | SelectDrag::Moving(_)
            | SelectDrag::Transforming(_)
            | SelectDrag::GroupTransforming(_) => {}
        }
    }

    /// Ends a marquee or lasso in flight without resolving it (the tool was
    /// switched away from): its legend and overlay must not return with the
    /// Select tool. A move or transform drag is left as it is.
    pub fn cancel_gesture(&mut self) {
        if self.gesture_kind().is_some() {
            self.drag = SelectDrag::None;
        }
    }

    /// Ends the Alt-click cycle: the selection was cleared by Escape, so the
    /// next Alt-click starts again at the nearest candidate.
    pub fn end_cycle(&mut self) {
        self.cycle = None;
    }

    /// The marquee or lasso armed by the press in flight, even before it has
    /// left the dead zone.
    #[must_use]
    pub const fn gesture_kind(&self) -> Option<GestureKind> {
        match self.drag {
            SelectDrag::Marquee(_) => Some(GestureKind::Marquee),
            SelectDrag::Lasso(_) => Some(GestureKind::Lasso),
            SelectDrag::None
            | SelectDrag::Moving(_)
            | SelectDrag::Transforming(_)
            | SelectDrag::GroupTransforming(_) => None,
        }
    }

    /// The gesture in flight as a release at `pointer` with `modifiers` would
    /// resolve it, or `None` when none runs or it has not left the 3 px dead
    /// zone (it is still a click).
    #[must_use]
    pub fn live_gesture(&self, pointer: Point, modifiers: Modifiers) -> Option<LiveGesture> {
        let combine = SelectionCombine::from_modifiers(modifiers.shift, modifiers.ctrl);
        match &self.drag {
            SelectDrag::Marquee(drag) if drag.origin.is_active_at(pointer) => Some(LiveGesture {
                shape: GestureShape::Box {
                    from: drag.origin.down_at,
                    to: pointer,
                    mode: MarqueeMode::for_drag(drag.origin.down_at, pointer, modifiers.alt),
                },
                combine,
            }),
            SelectDrag::Lasso(drag) if drag.line.origin.is_active_at(pointer) => {
                Some(LiveGesture {
                    shape: GestureShape::Area(drag.line.line_to(pointer)),
                    combine,
                })
            }
            _ => None,
        }
    }

    /// The release of a marquee at `point`. A release inside the dead zone is
    /// a click on empty canvas: it clears the selection, unless Shift or Ctrl
    /// is held (criterion 8; slice 4 criterion 15). A drag selects what its
    /// box finds in the mode in effect now and combines it with the selection
    /// by the modifiers of this moment (criteria 9 to 13).
    pub(super) fn finish_marquee(
        &mut self,
        drag: &MarqueeDrag,
        objects: &[ObjectSnapshot],
        selection: &mut ObjectSelection,
        point: Point,
        modifiers: Modifiers,
        artwork: &crate::VariableArtworkLookup<'_>,
    ) {
        let combine = SelectionCombine::from_modifiers(modifiers.shift, modifiers.ctrl);
        if !drag.origin.is_active_at(point) {
            if combine == SelectionCombine::Replace {
                selection.clear();
            }
            return;
        }
        self.cycle = None;
        let from = drag.origin.down_at;
        let mode = MarqueeMode::for_drag(from, point, modifiers.alt);
        let pickable = self.hit_objects(objects);
        // A group takes its hidden and locked members along (criterion 21).
        let found = self.units.widen(&units_in_marquee_with_artwork(
            pickable,
            &self.units,
            from,
            point,
            mode,
            BOX_TOLERANCE,
            artwork,
        ));
        selection.retain_existing(objects);
        selection.apply(combine, &found);
    }

    /// The units the lasso in flight selects right now (a leaf, or a group as one object), in
    /// z-order; empty while no lasso runs or it has not left the dead zone. Read by the rings
    /// and the legend.
    #[must_use]
    pub fn lasso_inside(&self) -> &[NodeId] {
        match &self.drag {
            SelectDrag::Lasso(drag) => drag.result().map_or(&[], |r| &r.inside),
            _ => &[],
        }
    }

    /// The outer envelope of the lasso in flight at the pointer's last position (the overlay's
    /// fill), `None` while no lasso runs or it has not left the dead zone.
    #[must_use]
    pub fn lasso_envelope(&self) -> Option<&LassoEnvelope> {
        match &self.drag {
            SelectDrag::Lasso(drag) => drag.result().map(|r| &r.envelope),
            _ => None,
        }
    }

    /// The release of a lasso at `point`. Inside the dead zone it is an
    /// Alt-click: one step of the candidate cycle (criteria 4 to 7), which
    /// replaces the selection with that candidate. Past it, every object the
    /// closed area crosses or encloses (`specs/s4h2-select-lasso-area/`) is combined with the
    /// selection by the modifiers of this moment (`0014` criteria 19 and 20).
    pub(super) fn finish_lasso(
        &mut self,
        mut drag: LassoDrag,
        objects: &[ObjectSnapshot],
        selection: &mut ObjectSelection,
        point: Point,
        modifiers: Modifiers,
        artwork: &crate::VariableArtworkLookup<'_>,
    ) {
        let tolerance = drag.tolerance;
        if !drag.line.origin.is_active_at(point) {
            let at = drag.line.origin.down_at;
            let mut cycle = match self.cycle.take() {
                Some(cycle) if cycle.continues_at(at, tolerance) => cycle,
                _ => ClickCycle::fresh(at),
            };
            let units = std::sync::Arc::clone(&self.units);
            let pickable = units.visible_at(self.hit_objects(objects), at);
            if let Some(chosen) = cycle.advance(&pickable, tolerance, &self.units, artwork) {
                selection.set(&self.units.leaves_of_unit(chosen));
                self.cycle = Some(cycle);
            }
            return;
        }
        self.cycle = None;
        drag.pointer_moved(point);
        let found: Vec<NodeId> = drag
            .result()
            .map(|r| r.inside.as_slice())
            .unwrap_or_default()
            .iter()
            .flat_map(|&unit| self.units.leaves_of_unit(unit))
            .collect();
        selection.retain_existing(objects);
        selection.apply(
            SelectionCombine::from_modifiers(modifiers.shift, modifiers.ctrl),
            &found,
        );
    }
}
