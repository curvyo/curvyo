//! The Pencil's edit target (`specs/0158-pen-display` slice 3 criteria 13 to 22, 35; Frage 471
//! A): which selected plain path a stroke may continue or redraw, where a stroke starts on it, the
//! Pencil tap that selects, and the cues over it.

use curvyo_document_core::{
    Length, NodeId, ObjectSnapshot, PathEnd, PathSnapshot, Point, ViewTransform,
};
use curvyo_render_core::{DrawList, PencilCue};
use curvyo_ui_core::{EditReach, LinePoint, StrokeStart};

use super::Session;

/// Around an end node, screen px (`0034`).
const END_REACH_PX: f64 = 16.0;

/// Where the stroke in progress started on the target.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct EditStart {
    pub(super) path: NodeId,
    pub(super) start: StrokeStart,
    /// For a continue: whether the join at `E` is smooth, once the pen has left it 1 mm.
    pub(super) smooth: Option<bool>,
}

impl Session {
    /// The 16 px and 8 px reaches of the edit at this zoom.
    pub(super) fn edit_reach(&self) -> EditReach {
        EditReach {
            end: Length::from_mm(END_REACH_PX / self.view().scale()),
            line: Length::from_mm(self.object_tolerance().as_mm()),
        }
    }

    /// The edit target: with Edit selected path on, the one selected object when it is a plain
    /// path (one outline, Bézier curves, visible and unlocked) selected on purpose, which the
    /// stroke the Pencil just drew is not (Frage 471 A).
    pub(super) fn pencil_target(&self) -> Option<PathSnapshot> {
        // An outline brush never continues or redraws a path (slice 4 criterion 11).
        if self.pencil.options.edit_off || self.drawing_settings().brush.is_outline() {
            return None;
        }
        let [id] = self.selection.ids() else {
            return None;
        };
        if self.pencil.fresh == Some((*id, self.selection.changes())) {
            return None;
        }
        let objects = self.pickable_objects();
        let ObjectSnapshot::Path(path) = objects.iter().find(|o| o.id() == *id)? else {
            return None;
        };
        // A generated object is drawn as a path but its parameters are its shape (`0141`); a
        // Spiro path is picked as its Bézier curve, so its kind is read from the stored path.
        if self.document.is_generated(path.id)
            || !self.document.path(path.id)?.curve_kind.is_bezier()
        {
            return None;
        }
        let plain = !path.is_compound() && path.curve_kind.is_bezier() && path.anchors.len() >= 2;
        // A profiled path in a shared project cannot exist (ADR 0053); it is no target there.
        let editable = !self.extended_edits_blocked() || path.width_points.is_empty();
        (plain && editable).then(|| path.clone())
    }

    /// The stroke just started at `point`: on the target's end it continues it from `E` (the
    /// stroke is pinned there, criterion 15), on its line it may redraw.
    pub(super) fn pencil_begin_edit(&mut self, point: Point) {
        self.pencil.edit = None;
        let Some(target) = self.pencil_target() else {
            return;
        };
        let start = curvyo_ui_core::classify_start(&target, point, self.edit_reach());
        if let StrokeStart::Continue { node, .. } = &start
            && let Some(stroke) = self.pencil.tool.stroke_mut()
        {
            stroke.pin_start(node.point, None);
        }
        if start != StrokeStart::New {
            self.pencil.edit = Some(EditStart {
                path: target.id,
                start,
                smooth: None,
            });
        }
    }

    /// Once the pen has left `E` by 1 mm, decides whether the continue joins smoothly and forces
    /// the path's direction there (criterion 14).
    pub(super) fn pencil_decide_join(&mut self, pen: Point) {
        let Some(EditStart {
            path,
            start: StrokeStart::Continue { end, node },
            smooth: None,
        }) = self.pencil.edit.clone()
        else {
            return;
        };
        let away = node.point.vector_to(pen);
        if away.length() < curvyo_ui_core::DIRECTION_RUN_MM {
            return;
        }
        let Some(target) = self.document.path(path) else {
            return;
        };
        let join = curvyo_ui_core::smooth_join(&target, end, away);
        if let (Some(direction), Some(stroke)) = (join, self.pencil.tool.stroke_mut()) {
            stroke.pin_tangent(direction);
        }
        if let Some(edit) = self.pencil.edit.as_mut() {
            edit.smooth = Some(join.is_some());
        }
    }

    /// The redraw a lift at `pen` would make: the start and end on the target's line, 8 px or
    /// more apart along it (criteria 19, 22).
    pub(super) fn armed_redraw(&self, pen: Point) -> Option<(PathSnapshot, LinePoint, LinePoint)> {
        let EditStart {
            path,
            start: StrokeStart::OnLine(start),
            ..
        } = self.pencil.edit.as_ref()?
        else {
            return None;
        };
        let target = self.document.path(*path)?;
        let reach = self.edit_reach();
        let end = curvyo_ui_core::near_line(&target, pen, reach.line)?;
        let total = curvyo_ui_core::path_length(&target);
        let along = (end.arc.as_mm() - start.arc.as_mm()).abs();
        let along = if target.closed {
            along.min(total - along)
        } else {
            along
        };
        (along >= reach.line.as_mm()).then_some((target, *start, end))
    }

    /// A deliberate selection gesture (a Select or Node tool release, a Layers row press): the
    /// stroke the Pencil just drew is a target from now on while it stays selected, even when
    /// the selection did not change (criterion 13, Frage 471 A).
    pub(super) fn pencil_selection_gesture(&mut self) {
        self.pencil.fresh = None;
    }

    /// A contact too short to draw (criterion 35): selects what the 8 px rule hits, topmost, as a
    /// Select-tool click does, which makes a plain path the edit target; on empty canvas clears
    /// the selection. Nothing is written.
    pub(super) fn pencil_tap(&mut self, point: Point) {
        let hits = curvyo_ui_core::hit_test_objects(
            &self.pickable_objects(),
            point,
            self.object_tolerance(),
        );
        self.pencil_selection_gesture();
        match hits.first() {
            Some(&id) => {
                let units = self.units();
                self.selection.set(units.leaves_with(&id));
            }
            None => self.selection.clear(),
        }
    }

    /// The cues over the target: its end glyphs, the ring where the pen is near an end, the cut
    /// squares and connectors of an armed redraw or close; and the veil under the preview.
    pub(super) fn pencil_cue_lists(&self, view: ViewTransform) -> (DrawList, DrawList) {
        let Some(target) = self.pencil_target().or_else(|| {
            let id = self.pencil.edit.as_ref()?.path;
            self.document.path(id)
        }) else {
            return (DrawList::default(), DrawList::default());
        };
        let mut cue = PencilCue::default();
        let reach = self.edit_reach().end.as_mm();
        let pen = self.pointer_position;
        let near = |p: Point| pen.is_some_and(|q| q.vector_to(p).length() <= reach);
        if !target.closed {
            let ends = [target.anchors[0], target.anchors[target.anchors.len() - 1]];
            cue.ends = ends.iter().map(|a| (a.point, a.kind)).collect();
            let continuing = matches!(
                self.pencil.edit.as_ref().map(|e| &e.start),
                Some(StrokeStart::Continue { .. })
            );
            for end in ends {
                let on_e = matches!(
                    self.pencil.edit.as_ref().map(|e| &e.start),
                    Some(StrokeStart::Continue { node, .. }) if node.id == end.id
                );
                if on_e || (!self.pencil.tool.in_contact() && near(end.point)) {
                    cue.rings.push(end.point);
                }
            }
            if continuing && let Some(f) = self.closing_end(&target) {
                cue.rings.push(f);
                if let (Some(tip), Some(_)) = (self.pencil_last_tip(), pen) {
                    cue.connectors.push((tip, f));
                }
            }
        }
        let mut veil = DrawList::default();
        if let Some((path, start, end)) = pen.and_then(|p| self.armed_redraw(p)) {
            let (a, b, _) = curvyo_ui_core::replaced_stretch(&path, start, end);
            cue.cuts = vec![a.point, b.point];
            let stretch = curvyo_ui_core::stretch_points(&path, a, b);
            veil = curvyo_render_core::build_redraw_veil(
                &stretch,
                path.style.stroke.width.as_mm(),
                curvyo_render_core::CANVAS_BG,
                view,
            );
            if let Some(stroke) = self.pencil.tool.stroke() {
                let tips = stroke.tips();
                if let (Some(first), Some(last)) = (tips.first(), tips.last()) {
                    cue.connectors.push((start.point, first.point));
                    cue.connectors.push((last.point, end.point));
                }
            }
        }
        (veil, curvyo_render_core::build_pencil_cue(&cue, view))
    }

    /// The other end `F` when the continuing stroke would close on it now (criterion 17).
    pub(super) fn closing_end(&self, target: &PathSnapshot) -> Option<Point> {
        let Some(EditStart {
            start: StrokeStart::Continue { end, .. },
            ..
        }) = self.pencil.edit.as_ref()
        else {
            return None;
        };
        let stroke = self.pencil.tool.stroke()?;
        let last = *stroke.points().last()?;
        let closes =
            curvyo_ui_core::closes(target, *end, last, stroke.length_mm(), self.edit_reach());
        let f = match end {
            PathEnd::Last => target.anchors[0].point,
            PathEnd::First => target.anchors[target.anchors.len() - 1].point,
        };
        closes.then_some(f)
    }

    fn pencil_last_tip(&self) -> Option<Point> {
        self.pencil.tool.stroke()?.tips().last().map(|t| t.point)
    }
}
