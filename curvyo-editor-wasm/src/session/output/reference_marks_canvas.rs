//! The reference marks of a laser page on the canvas: where they are drawn, which one a press
//! grabs, and where a drag puts one (`specs/x0k2-continue-job` criterion 36, ux-notes 18.3, 18.4).

use curvyo_document_core::Point;
use curvyo_laser_core::job::{ARM_UM, MoveKind, PointUm, mm_of_um, moved_pair, um_of_mm};
use curvyo_laser_core::operations::OperationKind;
use curvyo_ui_core::{PressTarget, classify_press_with_artwork};
use serde::Serialize;

use super::super::{Session, Tool};

/// A cross is never drawn smaller than this across, in screen px, so half of it (ux-notes 18.3).
const LEAST_HALF_PX: f64 = 6.0;
/// How near a press must be to a cross to grab it, in screen px: the object hit tolerance (18.4).
const GRAB_PX: f64 = 8.0;

/// The marks as the canvas draws them, in canvas CSS px.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MarksOnCanvas {
    /// Whether the operation that burns them is a Cut (the red line), else the ink line.
    pub cut: bool,
    /// Half the length of one arm, at least 6 px.
    pub half: f64,
    /// The centres of mark 1 and mark 2.
    pub marks: [[f64; 2]; 2],
    /// A mill's spot is a disc of this radius (at least 4 px: 8 px across); a laser's mark is a
    /// cross and has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disc: Option<f64>,
}

impl Session {
    /// The marks of the held job in canvas px, mark `held` (0 or 1) standing where a pointer at
    /// `(x, y)` would drop it. `None` off a laser page, in the Toolpath view (they are moves there)
    /// or when the job makes none. Reads the held job and builds none.
    #[must_use]
    pub fn reference_marks_canvas(&self, held: Option<(usize, f64, f64)>) -> Option<MarksOnCanvas> {
        if self.active_cnc().is_some() {
            return self.cnc_reference_marks_canvas(held);
        }
        let page = self.active_manufacturing()?.page.clone()?;
        let job = self.held_laser_job().filter(|_| !self.toolpath_view_on())?;
        let mut centres = job.built.job.marks?;
        if let Some((index, x, y)) = held.filter(|h| h.0 < 2) {
            let to = self.page_point_of_screen(x, y)?;
            centres = moved_pair(centres, index, to, job.built.job.frame, job.built.job.shift);
        }
        let view = self.view();
        let screen = |p: PointUm| {
            let at = view.document_to_screen(Point::new(
                page.origin.x + mm_of_um(p.x),
                page.origin.y + mm_of_um(p.y),
            ));
            [at.0, at.1]
        };
        let burn = job
            .built
            .job
            .moves
            .iter()
            .find(|m| m.kind == MoveKind::Mark)?;
        Some(MarksOnCanvas {
            cut: job
                .built
                .job
                .blocks
                .get(burn.block)
                .is_some_and(|b| b.kind == OperationKind::Cut),
            half: (mm_of_um(ARM_UM) * view.scale()).max(LEAST_HALF_PX),
            marks: centres.map(screen),
            disc: None,
        })
    }

    /// [`Session::reference_marks_canvas`] as JSON, `null` when there is nothing to draw; a
    /// negative `held` shows the marks where they are.
    #[must_use]
    pub fn reference_marks_canvas_json(&self, held: i32, x: f64, y: f64) -> String {
        let held = usize::try_from(held).ok().map(|i| (i, x, y));
        serde_json::to_string(&self.reference_marks_canvas(held))
            .unwrap_or_else(|_| "null".to_owned())
    }

    /// The mark (0 or 1) a press at canvas px `(x, y)` grabs, or -1: in the Select tool only, within
    /// 8 px of a cross or disc, and only where no object or handle is hit (objects win, ux-notes 18.4).
    #[must_use]
    pub fn reference_mark_at(&self, x: f64, y: f64) -> i32 {
        if self.tool != Tool::Select {
            return -1;
        }
        let Some(drawn) = self.reference_marks_canvas(None) else {
            return -1;
        };
        let near = |c: [f64; 2]| {
            let (dx, dy) = ((x - c[0]).abs(), (y - c[1]).abs());
            match drawn.disc {
                // A mill's spot is grabbed within 8 px of its disc, also at its diagonals.
                Some(radius) => libm::hypot(dx, dy) <= radius + GRAB_PX,
                None => {
                    (dy <= GRAB_PX && dx <= drawn.half + GRAB_PX)
                        || (dx <= GRAB_PX && dy <= drawn.half + GRAB_PX)
                }
            }
        };
        // Mark 2 first: the later cross is the one on top when two lie together.
        let Some(index) = [1_usize, 0].into_iter().find(|&i| near(drawn.marks[i])) else {
            return -1;
        };
        let point = self.view().screen_to_document(x, y);
        let hit = classify_press_with_artwork(
            &self.objects(),
            &self.pickable_objects(),
            &self.selection,
            point,
            self.object_tolerance(),
            self.transform_handle_tolerances(),
            self.held,
            &|path| self.width_artwork(path),
            self.units().clip_mask(),
        );
        if hit == PressTarget::Empty {
            i32::try_from(index).unwrap_or(-1)
        } else {
            -1
        }
    }

    /// Drops mark `index` where a pointer at canvas px `(x, y)` stands: one step "Move reference
    /// mark" (see [`Session::move_reference_mark`]).
    pub fn drop_reference_mark(&mut self, index: u32, x: f64, y: f64) -> bool {
        let Some(at) = self.page_point_of_screen(x, y) else {
            return false;
        };
        self.move_reference_mark(index, mm_of_um(at.x), mm_of_um(at.y))
    }

    /// The point of canvas px `(x, y)` on the active page, page µm (the page's corner at 0, 0).
    pub(in crate::session) fn page_point_of_screen(&self, x: f64, y: f64) -> Option<PointUm> {
        let origin = match self.active_cnc() {
            Some(cnc) => cnc.page.origin,
            None => self.active_manufacturing()?.page.clone()?.origin,
        };
        let at = self.view().screen_to_document(x, y);
        (at.x.is_finite() && at.y.is_finite())
            .then(|| PointUm::new(um_of_mm(at.x - origin.x), um_of_mm(at.y - origin.y)))
    }
}
