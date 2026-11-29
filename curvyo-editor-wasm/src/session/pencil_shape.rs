//! A recognised Pencil stroke becoming a shape (`specs/0158-pen-display` slice 5 criteria 1, 2, 9,
//! 10, 12 to 14, 20, 21; ADR 0095 amendment H4): the Shape switches and the second step "Convert
//! to shape" after the stroke's own step.

use curvyo_document_core::{NewAnchor, NodeId};
use curvyo_geometry_core::{DrawnShape, recognise_timed_stroke};
use curvyo_ui_core::{BuiltShape, PencilStroke, build_shape};

use super::Session;

/// The commit label of a conversion ("Convert to shape" in the history).
pub(super) const CONVERT_TO_SHAPE_LABEL: &str = "convert_to_shape";

impl Session {
    /// Whether Shape mode is on in this window (the main window's switch, criterion 15).
    #[must_use]
    pub const fn pencil_shape(&self) -> bool {
        self.pencil.options.shape.mode
    }

    /// Turns Shape mode on or off; from the next stroke.
    pub fn set_pencil_shape(&mut self, on: bool) {
        self.pencil.options.shape.mode = on;
    }

    /// Whether the pen window's Shapes tool is on: the Pencil with Shape mode on and the Round
    /// brush, whatever the Pencil's brush is (criterion 15).
    #[must_use]
    pub const fn pencil_shapes_tool(&self) -> bool {
        self.pencil.options.shape.tool
    }

    /// Turns the pen window's Shapes tool on or off; ends a stroke in progress as Escape does.
    /// The Pencil's brush is kept and returns with the Pencil.
    pub fn set_pencil_shapes_tool(&mut self, on: bool) {
        if self.pencil.options.shape.tool != on {
            self.pencil_reset();
            self.pencil.options.shape.tool = on;
        }
    }

    /// The settings a new stroke is drawn with: the Pencil's, the Round brush under the Shapes
    /// tool.
    pub(super) const fn drawing_settings(&self) -> curvyo_ui_core::PencilSettings {
        let mut settings = self.pencil.settings;
        if self.pencil.options.shape.tool || self.pencil.write.on {
            settings.brush = curvyo_ui_core::Brush::Round;
        }
        // Ink is Round and uniform at Max, pressure ignored (slice 6 criterion 2).
        if self.pencil.write.on {
            settings.profile =
                curvyo_ui_core::DrawProfile::Preset(curvyo_ui_core::WidthPreset::Uniform);
        }
        settings
    }

    /// Whether every sure Round stroke converts at the lift (criterion 20).
    pub(super) const fn shape_mode_on(&self) -> bool {
        !self.pencil.write.on && (self.pencil.options.shape.mode || self.pencil.options.shape.tool)
    }

    /// What the finished `stroke` converts to: the held preview, or with Shape mode on what the
    /// recogniser is sure of; only for a Round stroke (criteria 5a, 16, 20).
    pub(super) fn conversion_of(&self, stroke: &PencilStroke) -> Option<DrawnShape> {
        if stroke.settings().brush.is_outline() {
            return None;
        }
        if let Some(held) = self.pencil.hold.preview {
            return Some(held);
        }
        if !self.shape_mode_on() {
            return None;
        }
        let (tips, times) = self.shape_tips(stroke);
        recognise_timed_stroke(&tips, &times)
    }

    /// Replaces the path `stroke` of the step just written by `drawn` in a second step "Convert
    /// to shape" (criteria 1, 2): the path's style with the stroke width Max, Fill None and no
    /// width profile, its place and its own operation memberships; the shape is selected.
    /// Nothing is written when the path is gone or the shape is out of range.
    pub(super) fn convert_to_shape(&mut self, stroke: NodeId, drawn: &DrawnShape) -> bool {
        let Some(built) = build_shape(drawn) else {
            return false;
        };
        let Some(path) = self.document.path(stroke) else {
            return false;
        };
        let mut style = path.style;
        style.stroke.width = self.pencil.settings.widths.max();
        style.fill.enabled = false;
        let memberships = self.operation_memberships(&[stroke]);
        let line = match built {
            BuiltShape::Line { from, to } => Some(vec![
                NewAnchor::corner(self.minter.mint(), from),
                NewAnchor::corner(self.minter.mint(), to),
            ]),
            BuiltShape::Primitive { .. } => None,
        };
        self.recording_unguarded(|this| {
            let created = this.document.batch(CONVERT_TO_SHAPE_LABEL, |doc| {
                let id = match (built, line) {
                    (BuiltShape::Primitive { shape, rotation }, _) => doc
                        .replace_with_primitive(
                            stroke,
                            shape,
                            rotation,
                            &style,
                            CONVERT_TO_SHAPE_LABEL,
                        )
                        .ok()?,
                    (BuiltShape::Line { .. }, Some(anchors)) => doc
                        .replace_with_fresh_path_at(
                            &[stroke],
                            &style,
                            stroke,
                            &[(anchors, false)],
                            CONVERT_TO_SHAPE_LABEL,
                        )
                        .ok()?,
                    (BuiltShape::Line { .. }, None) => return None,
                };
                for (operation, _) in &memberships {
                    doc.set_operation_members(*operation, &[vec![id]], true)
                        .ok()?;
                }
                Some(id)
            });
            if let Some(id) = created {
                this.selection.select_single(id);
                this.pencil.fresh = Some((id, this.selection.changes()));
            }
            created.is_some()
        })
    }
}
