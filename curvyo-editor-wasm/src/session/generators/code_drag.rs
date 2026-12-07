//! The box a press and drag draws with the QR code tool (`specs/nnm2-qr-code-tool` criterion 2):
//! the code's Width follows the box, the code is square for QR code and Data Matrix and keeps its
//! own proportions for a 1D barcode, Shift draws from the press point as the centre.

use curvyo_document_core::{Length, Point};
use curvyo_extension_core::ParamValue;
use curvyo_ui_core::instance_preview::ghost_tile;

use super::Preview;
use crate::session::shapes::LiveReadout;
use crate::session::{Session, Tool};

/// The Width key of every code kind (QR code, Data Matrix and the 1D barcodes).
const WIDTH: &str = "width";

/// A press of the QR code tool and the box its drag shows.
#[derive(Debug, Clone)]
pub(in crate::session) struct CodeDrag {
    press: Point,
    shown: Option<CodeBox>,
}

/// The code a release would place: its Width, centre and size.
#[derive(Debug, Clone, Copy)]
struct CodeBox {
    width_mm: f64,
    centre: Point,
    size: (f64, f64),
}

/// The drag's sign along one axis: a zero drag extends right and down.
fn sign(delta: f64) -> f64 {
    if delta < 0.0 { -1.0 } else { 1.0 }
}

impl Session {
    /// Starts the box at a press of the QR code tool with a code armed.
    pub(super) fn begin_code_drag(&mut self, point: Point) {
        self.generators.drag = (self.tool == Tool::QrCode).then_some(CodeDrag {
            press: point,
            shown: None,
        });
    }

    /// Whether the press has left the click threshold, so the release draws a box.
    fn left_threshold(&self, press: Point, point: Point) -> bool {
        press.vector_to(point).length() >= self.drag_threshold().as_mm()
    }

    /// The box of a drag from `press` to `point`; `None` when the width cannot be set.
    fn code_box(&self, press: Point, point: Point, shift: bool) -> Option<CodeBox> {
        let kind = self.generator_kind();
        let (dx, dy) = (point.x - press.x, point.y - press.y);
        let factor = if shift { 2.0 } else { 1.0 };
        // The box of a code of Width `width`: Width itself across and the outline's proportions
        // down (the quiet zone scales with the code).
        let sized = |across: f64| -> Option<(f64, (f64, f64), bool)> {
            let wanted = across * factor;
            let plan = self
                .plan_pending_typed(&kind, WIDTH, &ParamValue::Length(Length::from_mm(wanted)))
                .ok()?;
            let tile = ghost_tile(&plan.record)?;
            let square = (tile.width - tile.height).abs() <= 1e-6 * tile.width.max(1.0);
            let height = wanted * tile.height / tile.width;
            Some((wanted, (wanted, height), square))
        };
        // A square code takes the larger side; a barcode keeps its own proportions, so only the
        // width of the drag counts.
        let reach = dx.abs().max(dy.abs());
        let (box_width, size, _) = match sized(reach).filter(|found| found.2) {
            Some(found) => found,
            None => sized(dx.abs())?,
        };
        let centre = if shift {
            press
        } else {
            Point::new(
                press.x + sign(dx) * size.0 / 2.0,
                press.y + sign(dy) * size.1 / 2.0,
            )
        };
        Some(CodeBox {
            width_mm: box_width,
            centre,
            size,
        })
    }

    /// The pointer moved with the press down: the ghost shows the code the release would place.
    pub(super) fn code_drag_move(&mut self, point: Point) {
        let Some(press) = self.generators.drag.as_ref().map(|drag| drag.press) else {
            return;
        };
        let shown = if self.left_threshold(press, point) {
            self.code_box(press, point, self.held.shift)
        } else {
            None
        };
        self.generators.preview = shown.and_then(|shown| {
            let kind = self.generator_kind();
            let plan = self
                .plan_pending_typed(
                    &kind,
                    WIDTH,
                    &ParamValue::Length(Length::from_mm(shown.width_mm)),
                )
                .ok()?;
            Some(Preview {
                id: curvyo_document_core::NodeId::NONE,
                record: plan.record,
                frame: super::pending::NO_FRAME,
                overlay: false,
                refused: false,
                edit: None,
            })
        });
        if let Some(drag) = self.generators.drag.as_mut() {
            drag.shown = shown;
        }
    }

    /// The release of a drag: the box's Width goes into the pending code and the centre is where it
    /// lands; a click (or a box that cannot be drawn) places at the point.
    pub(super) fn code_drag_release(&mut self, point: Point, shift: bool) -> Point {
        let drag = self.generators.drag.take();
        self.generators.preview = None;
        let Some(drag) = drag else {
            return point;
        };
        let Some(shown) = self
            .left_threshold(drag.press, point)
            .then(|| self.code_box(drag.press, point, shift))
            .flatten()
        else {
            return drag.press;
        };
        let kind = self.generator_kind();
        if let Ok(plan) = self.plan_pending_typed(
            &kind,
            WIDTH,
            &ParamValue::Length(Length::from_mm(shown.width_mm)),
        ) {
            self.remember_params(&kind, &plan.record.params);
            self.generators.pending = Some(plan.record);
        }
        shown.centre
    }

    /// Escape while the box is drawn: the press is dropped and nothing is placed.
    pub(in crate::session) fn cancel_code_drag(&mut self) -> bool {
        self.generators.preview = None;
        self.generators.pressed = false;
        self.generators.drag.take().is_some()
    }

    /// Where the ghost is drawn while a box is shown: the box's centre.
    pub(super) fn code_drag_centre(&self) -> Option<Point> {
        self.generators
            .drag
            .as_ref()
            .and_then(|drag| drag.shown)
            .map(|shown| shown.centre)
    }

    /// The readout of the drawn box ("W × H mm"), anchored at the pointer.
    pub(in crate::session) fn code_drag_readout(&self) -> Option<LiveReadout> {
        let shown = self.generators.drag.as_ref()?.shown?;
        Some(LiveReadout {
            text: format!("{:.1} × {:.1} mm", shown.size.0, shown.size.1),
            anchor: self.pointer_position?,
        })
    }
}
