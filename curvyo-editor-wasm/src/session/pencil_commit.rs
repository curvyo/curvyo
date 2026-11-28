//! What a finished Pencil stroke writes (`specs/0158-pen-display` slice 1 criteria 1, 5, 7, 13,
//! slice 3 criteria 9, 12 to 24): a continue or a redraw of the edit target, or else a new path,
//! each in one step.

use curvyo_document_core::{NewAnchor, PathEnd, PathSnapshot, StyleEdit};
use curvyo_geometry_core::FittedStroke;
use curvyo_ui_core::{PencilStroke, StrokeStart, WidthSource, fitted_anchor};

use super::Session;
use super::pencil::{PENCIL_STROKE_LABEL, SHARED_PRESSURE_NOTICE};

/// The commit label of a continue ("Continue stroke" in the history).
pub(super) const CONTINUE_STROKE_LABEL: &str = "continue_stroke";
/// The commit label of a redraw ("Redraw stroke" in the history).
pub(super) const REDRAW_STROKE_LABEL: &str = "redraw_stroke";

impl Session {
    /// Fits the finished stroke and writes it: a continue when it started on an end of the edit
    /// target, a redraw when it started and ended on its line, else a new path (criteria 14, 19,
    /// 21).
    pub(super) fn commit_pencil(&mut self, stroke: &mut PencilStroke) {
        let profiled = stroke.source() != WidthSource::Uniform;
        let Some(mut fitted) = stroke.fitted() else {
            return;
        };
        if !profiled {
            fitted.profile = None;
        }
        let last = stroke.points().last().copied();
        let edit = self.pencil.edit.clone();
        let target = edit.as_ref().and_then(|e| self.document.path(e.path));
        if let (Some(edit), Some(target), Some(last)) = (edit, target, last) {
            let done = match edit.start {
                StrokeStart::Continue { end, .. } => {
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
                    self.commit_redraw(&target, (a, b), &fitted, profiled)
                }),
                StrokeStart::New => false,
            };
            if done {
                return;
            }
        }
        self.commit_new_stroke(stroke, &fitted, profiled);
    }

    /// The once-per-session notice of a pressure stroke in a shared project (2a criterion 23);
    /// whether the project is shared.
    fn shared_pressure(&mut self, profiled: bool) -> bool {
        let shared = self.extended_edits_blocked();
        if shared && profiled && !self.pencil.shared_notice_shown {
            self.pencil.shared_notice_shown = true;
            *self.unsupported_width_notice.borrow_mut() = Some(SHARED_PRESSURE_NOTICE.to_owned());
        }
        shared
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
