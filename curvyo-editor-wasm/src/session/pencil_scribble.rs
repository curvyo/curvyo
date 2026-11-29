//! Scribble delete in the session (`specs/0158-pen-display` slice 5 criteria 25 to 31; ADR 0095
//! amendment H5, UX notes 14.4): the legs' hits cached per final leg, the highlight while the
//! stroke qualifies, and the one step "Scribble delete" or the cap refusal at the lift.

use curvyo_document_core::{NodeId, Point};
use curvyo_geometry_core::recognise_timed_stroke;
use curvyo_ui_core::{PencilStroke, SCRIBBLE_MAX_OBJECTS, scribble_hits, scribble_legs};

use super::Session;

/// The commit label of a scribble ("Scribble delete" in the history).
pub(super) const SCRIBBLE_DELETE_LABEL: &str = "scribble_delete";

/// The scribble of the stroke in progress.
#[derive(Debug, Default, Clone)]
pub(super) struct ScribbleState {
    /// The objects of the context (a group as a whole) each final leg touches, in order.
    leg_hits: Vec<Vec<NodeId>>,
    /// The leg count at which the recogniser last answered, and whether it was sure.
    shape_checked: Option<(usize, bool)>,
    /// The leaves the scribble would delete now, every member of a hit group; empty while it does
    /// not qualify.
    pub(super) hits: Vec<NodeId>,
    /// Whether the stroke qualifies as a scribble now (its preview dims).
    pub(super) qualifies: bool,
}

/// The cap refusal (criterion 27, UX notes 14.4).
fn cap_notice(count: usize) -> String {
    format!(
        "The scribble touches {count} objects, more than {SCRIBBLE_MAX_OBJECTS}. Nothing was \
         changed."
    )
}

impl Session {
    /// The objects the scribble in progress would delete at the lift, for their hover boxes
    /// (criterion 28); empty while it does not qualify.
    #[must_use]
    pub fn pencil_scribble_hits(&self) -> &[NodeId] {
        &self.pencil.scribble.hits
    }

    /// Whether the stroke in progress can be a scribble: Shape mode on and a Round stroke.
    fn scribble_watched(&self) -> bool {
        self.shape_mode_on()
            && self
                .pencil
                .tool
                .stroke()
                .is_some_and(|stroke| !stroke.settings().brush.is_outline())
    }

    /// The objects of the context `line` touches by the 8 px hit rule, visible, unlocked, on the
    /// active page: a group as a whole when a member is touched (criterion 26, the eraser's Object
    /// rule).
    fn scribble_touches(&self, line: &[Point]) -> Vec<NodeId> {
        let units = self.units();
        let mut touched: Vec<NodeId> = Vec::new();
        for leaf in curvyo_ui_core::hit_test_objects_along(
            &self.pickable_objects(),
            line,
            self.object_tolerance(),
        ) {
            let unit = units.unit_of(leaf);
            if !touched.contains(&unit) {
                touched.push(unit);
            }
        }
        touched
    }

    /// The leaves of the objects of the context `hits`, for the highlight.
    fn scribble_leaves(&self, hits: &[NodeId]) -> Vec<NodeId> {
        let units = self.units();
        hits.iter()
            .flat_map(|&unit| units.leaves_of_unit(unit))
            .collect()
    }

    /// Once per frame while a stroke runs: the new final legs are hit-tested once, and the
    /// highlight follows whether the stroke qualifies (criterion 28).
    pub(super) fn scribble_frame(&mut self) {
        if !self.scribble_watched() {
            self.pencil.scribble = ScribbleState::default();
            return;
        }
        let Some(stroke) = self.pencil.tool.stroke() else {
            return;
        };
        let (tips, times) = (stroke.recognition_tips(), stroke.recognition_times());
        let read = scribble_legs(&tips);
        let finals = read.legs.len().saturating_sub(1);
        while self.pencil.scribble.leg_hits.len() < finals {
            let leg = &read.legs[self.pencil.scribble.leg_hits.len()];
            let hits = self.scribble_touches(leg);
            self.pencil.scribble.leg_hits.push(hits);
        }
        let qualifies = read.zigzags && !self.scribble_is_shape(&tips, &times, read.legs.len());
        let hits = if qualifies {
            self.scribble_leaves(&scribble_hits(&self.pencil.scribble.leg_hits))
        } else {
            Vec::new()
        };
        let state = &mut self.pencil.scribble;
        state.qualifies = qualifies;
        state.hits = hits;
    }

    /// Whether the recogniser is sure of the stroke, asked at most once per new leg.
    fn scribble_is_shape(&mut self, tips: &[Point], times: &[f64], legs: usize) -> bool {
        if let Some((at, sure)) = self.pencil.scribble.shape_checked
            && at == legs
        {
            return sure;
        }
        let sure = recognise_timed_stroke(tips, times).is_some();
        self.pencil.scribble.shape_checked = Some((legs, sure));
        sure
    }

    /// The lift of a Round stroke with Shape mode on: a scribble that hits 1 to 20 objects
    /// deletes them in one step "Scribble delete" and leaves nothing selected; above 20 it
    /// changes nothing and says so. True when the stroke was taken (no path is written); false
    /// for a stroke that is no scribble or hits nothing (criterion 27).
    pub(super) fn scribble_lift(&mut self, stroke: &PencilStroke) -> bool {
        let watched = self.shape_mode_on() && !stroke.settings().brush.is_outline();
        let mut state = std::mem::take(&mut self.pencil.scribble);
        if !watched {
            return false;
        }
        let tips = stroke.recognition_tips();
        let read = scribble_legs(&tips);
        if !read.zigzags || recognise_timed_stroke(&tips, &stroke.recognition_times()).is_some() {
            return false;
        }
        for leg in &read.legs[state.leg_hits.len().min(read.legs.len())..] {
            state.leg_hits.push(self.scribble_touches(leg));
        }
        let hits = scribble_hits(&state.leg_hits);
        if hits.is_empty() {
            return false;
        }
        if hits.len() > SCRIBBLE_MAX_OBJECTS {
            *self.unsupported_width_notice.borrow_mut() = Some(cap_notice(hits.len()));
            return true;
        }
        self.recording_unguarded(|this| {
            let deleted = this.document.batch(SCRIBBLE_DELETE_LABEL, |doc| {
                doc.delete_objects(&hits).is_ok()
            });
            if deleted {
                this.selection.set(&[]);
            }
        });
        true
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_cap_notice_ends_with_nothing_was_changed() {
        assert_eq!(
            super::cap_notice(25),
            "The scribble touches 25 objects, more than 20. Nothing was changed."
        );
    }
}
