//! What a finished Pencil stroke writes (`specs/0158-pen-display` slice 1 criteria 1, 5, 7, 13,
//! slice 3 criteria 9, 12 to 24): a continue or a redraw of the edit target, or else a new path,
//! each in one step.

use curvyo_document_core::{NewAnchor, PathEnd, PathSnapshot, StyleEdit};
use curvyo_geometry_core::FittedStroke;
use curvyo_ui_core::{
    DrawProfile, PencilStroke, StrokeStart, WidthPreset, WidthSource, fitted_anchor,
};

use super::Session;
use super::pencil::{PENCIL_STROKE_LABEL, SHARED_PRESSURE_NOTICE, SHARED_PROFILE_NOTICE};

/// The commit label of a continue ("Continue stroke" in the history).
pub(super) const CONTINUE_STROKE_LABEL: &str = "continue_stroke";
/// The commit label of a redraw ("Redraw stroke" in the history).
pub(super) const REDRAW_STROKE_LABEL: &str = "redraw_stroke";

impl Session {
    /// Fits the finished stroke and writes it: a continue when it started on an end of the edit
    /// target, a redraw when it started and ended on its line, else a new path (criteria 14, 19,
    /// 21).
    pub(super) fn commit_pencil(&mut self, stroke: &mut PencilStroke) {
        // A scribble over objects deletes them instead (slice 5 criterion 27).
        if self.scribble_lift(stroke) {
            return;
        }
        // An outline brush always writes a new shape (slice 4 criterion 11).
        if stroke.settings().brush.is_outline() {
            self.commit_outline_stroke(stroke);
            return;
        }
        // A preset shapes new paths only; a continue or redraw holds the junction's width
        // (slice 4 criterion 25).
        let preset = match stroke.settings().draw_profile() {
            DrawProfile::Preset(preset) => Some(preset),
            DrawProfile::Pressure => None,
        };
        let profiled = preset.is_none() && stroke.source() != WidthSource::Uniform;
        let Some(mut fitted) = stroke.fitted() else {
            return;
        };
        self.pencil.last_centre.clone_from(&fitted.anchors);
        if !profiled {
            fitted.profile = None;
        }
        let last = stroke.points().last().copied();
        let edit = self.pencil.edit.clone();
        let target = edit.as_ref().and_then(|e| self.document.path(e.path));
        // A stroke that continues or redraws the target is an edit, never a shape (criterion 9).
        let mut edit_tried = false;
        if let (Some(edit), Some(target), Some(last)) = (edit, target, last) {
            let done = match edit.start {
                StrokeStart::Continue { end, .. } => {
                    edit_tried = true;
                    let close = curvyo_ui_core::closes(
                        &target,
                        end,
                        last,
                        stroke.length_mm(),
                        self.edit_reach(),
                    );
                    let smooth = edit.smooth.unwrap_or(false);
                    self.commit_continue(&target, end, &fitted, (smooth, close), profiled)
                }
                StrokeStart::OnLine(_) => self.armed_redraw(last).is_some_and(|(_, a, b)| {
                    edit_tried = true;
                    self.commit_redraw(&target, (a, b), &fitted, profiled)
                }),
                StrokeStart::New => false,
            };
            if done {
                return;
            }
        }
        let drawn = if edit_tried {
            None
        } else {
            self.conversion_of(stroke)
        };
        self.commit_new_then_convert(stroke, &fitted, (preset, profiled), drawn);
    }

    /// Writes the new path of `stroke` and, when `drawn` is given, converts it in a second step
    /// (slice 5 criterion 1); a converted pressure stroke in a shared project says nothing
    /// (criterion 12).
    fn commit_new_then_convert(
        &mut self,
        stroke: &PencilStroke,
        fitted: &FittedStroke,
        (preset, profiled): (Option<WidthPreset>, bool),
        drawn: Option<curvyo_geometry_core::DrawnShape>,
    ) {
        let before = (self.pencil.fresh, self.pencil.shared_notices);
        let notice = self.unsupported_width_notice.borrow().clone();
        match preset {
            Some(preset) => self.commit_preset_stroke(stroke, fitted, preset),
            None => self.commit_new_stroke(stroke, fitted, profiled),
        }
        let Some(drawn) = drawn else {
            return;
        };
        if let Some((path, _)) = self.pencil.fresh
            && self.pencil.fresh != before.0
            && self.convert_to_shape(path, &drawn)
        {
            self.pencil.shared_notices = before.1;
            *self.unsupported_width_notice.borrow_mut() = notice;
        }
    }

    /// The once-per-session notice of a pressure stroke in a shared project (2a criterion 23);
    /// whether the project is shared.
    fn shared_pressure(&mut self, profiled: bool) -> bool {
        let shared = self.extended_edits_blocked();
        if shared && profiled && !self.pencil.shared_notices.pressure {
            self.pencil.shared_notices.pressure = true;
            *self.unsupported_width_notice.borrow_mut() = Some(SHARED_PRESSURE_NOTICE.to_owned());
        }
        shared
    }

    /// Writes the fitted stroke as a new path in one step "Pencil stroke" with stroke width Max
    /// and the ramps of the Style panel's `preset` (slice 4 criteria 24, 26): Uniform without
    /// width points; in a shared project a Taper is uniform at Max and the first one says so once.
    fn commit_preset_stroke(
        &mut self,
        stroke: &PencilStroke,
        fitted: &FittedStroke,
        preset: WidthPreset,
    ) {
        let max = stroke.settings().widths.max();
        let anchors: Vec<NewAnchor> = fitted
            .anchors
            .iter()
            .map(|triple| fitted_anchor(self.minter.mint(), triple))
            .collect();
        let mut points: Vec<(curvyo_document_core::AnchorId, f64, f64)> = preset
            .points()
            .iter()
            .map(|&(at, multiplier)| (self.minter.mint(), at, multiplier))
            .collect();
        if !points.is_empty() && self.extended_edits_blocked() {
            points.clear();
            if !self.pencil.shared_notices.profile {
                self.pencil.shared_notices.profile = true;
                *self.unsupported_width_notice.borrow_mut() =
                    Some(SHARED_PROFILE_NOTICE.to_owned());
            }
        }
        self.recording_unguarded(|this| {
            let created = this.document.batch(PENCIL_STROKE_LABEL, |doc| {
                let id = doc.create_path(&anchors, false);
                doc.edit_style(&[id], &StyleEdit::StrokeWidth(max)).ok()?;
                if !points.is_empty() {
                    doc.set_width_profiles(&[(id, points)]).ok()?;
                }
                Some(id)
            });
            if let Some(id) = created {
                this.selection.select_single(id);
                this.pencil.fresh = Some((id, this.selection.changes()));
            }
        });
    }

    /// Continues (or closes) the target in one step "Continue stroke"; false when it was refused
    /// and nothing was written.
    fn commit_continue(
        &mut self,
        target: &PathSnapshot,
        end: PathEnd,
        fitted: &FittedStroke,
        (smooth, close): (bool, bool),
        profiled: bool,
    ) -> bool {
        let shared = self.shared_pressure(profiled);
        let Some(plan) = curvyo_ui_core::plan_continue(
            target,
            end,
            fitted,
            (smooth, close),
            (profiled, shared),
            &mut self.minter,
        ) else {
            return false;
        };
        self.recording_unguarded(|this| {
            this.document
                .batch(CONTINUE_STROKE_LABEL, |doc| {
                    if plan.close {
                        doc.close_paths(&[plan.growth])
                    } else {
                        doc.extend_path(&plan.growth)
                    }
                })
                .is_ok()
        })
    }

    /// Redraws the target between `cuts` in one step "Redraw stroke"; false when it was refused
    /// and nothing was written.
    fn commit_redraw(
        &mut self,
        target: &PathSnapshot,
        cuts: (curvyo_ui_core::LinePoint, curvyo_ui_core::LinePoint),
        fitted: &FittedStroke,
        profiled: bool,
    ) -> bool {
        let shared = self.shared_pressure(profiled);
        let Some(plan) =
            curvyo_ui_core::plan_redraw(target, cuts, fitted, (profiled, shared), &mut self.minter)
        else {
            return false;
        };
        self.recording_unguarded(|this| {
            this.document
                .batch(REDRAW_STROKE_LABEL, |doc| doc.replace_stretch(&plan.edit))
                .is_ok()
        })
    }

    /// Writes the fitted stroke as one path in one step "Pencil stroke": the new Pen path's style
    /// and layer, its stroke width Max with the profile on it, or the style's width and no profile
    /// for a stroke without pressure (criteria 1, 5, 7, 13). In a shared project, where width
    /// profiles are refused (ADR 0053), a pressure stroke is a uniform stroke at Max and the first
    /// one says so once (slice 2a criterion 23). The path is selected, but is not an edit target
    /// (Frage 471 A); the tool stays the Pencil.
    fn commit_new_stroke(&mut self, stroke: &PencilStroke, fitted: &FittedStroke, profiled: bool) {
        let settings = *stroke.settings();
        let anchors: Vec<NewAnchor> = fitted
            .anchors
            .iter()
            .map(|triple| fitted_anchor(self.minter.mint(), triple))
            .collect();
        let max = settings.widths.max();
        // The profile on the path's width Max: each point's multiplier is its width over Max.
        let scale = fitted.width.as_mm() / max.as_mm();
        let points: Vec<(curvyo_document_core::AnchorId, f64, f64)> = fitted
            .profile
            .iter()
            .flat_map(|profile| {
                profile
                    .positions()
                    .map(|at| (at, profile.sample(at).unwrap_or(1.0) * scale))
                    .collect::<Vec<_>>()
            })
            .map(|(at, multiplier)| (self.minter.mint(), at, multiplier))
            .collect();
        let uniform_at_max = self.shared_pressure(profiled && !points.is_empty());
        self.recording_unguarded(|this| {
            let created = this.document.batch(PENCIL_STROKE_LABEL, |doc| {
                let id = doc.create_path(&anchors, false);
                if !points.is_empty() {
                    doc.edit_style(&[id], &StyleEdit::StrokeWidth(max)).ok()?;
                    if !uniform_at_max {
                        doc.set_width_profiles(&[(id, points)]).ok()?;
                    }
                }
                Some(id)
            });
            if let Some(id) = created {
                this.selection.select_single(id);
                this.pencil.fresh = Some((id, this.selection.changes()));
            }
        });
    }
}
