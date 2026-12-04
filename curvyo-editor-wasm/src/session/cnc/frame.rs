//! The frame of the active CNC page (`specs/0161-cnc-output` criteria 95, 98; `ux-notes.md` 23.1):
//! the Frame button's view, the frame text for the connector and where its head ring stands.

use curvyo_cnc_core::{FrameHeader, FrameShape, frame_outline, write_frame};
use curvyo_document_core::Point;
use curvyo_laser_core::job::FrameShape as PickedShape;

use super::super::Session;
use super::super::output::FrameView;
use super::CncPage;
use super::job::{CncBuild, CncJobView};

/// The CNC shape of the Frame row's pick.
const fn shape_of(picked: PickedShape) -> FrameShape {
    match picked {
        PickedShape::Rectangle => FrameShape::Rectangle,
        PickedShape::RubberBand => FrameShape::RubberBand,
    }
}

/// The page's cause for a frame, `None` when it can be framed: a cut to trace, no part outside
/// the work area, no other block (the laser's causes, W31).
fn frame_cause(job: &CncJobView) -> Option<&'static str> {
    if frame_outline(&job.job, FrameShape::Rectangle).is_none() {
        Some("Nothing to frame")
    } else if !job.outside_page.is_empty() || !job.outside_area.is_empty() {
        Some("Outside the work area")
    } else if job.blocked() {
        Some("Nothing to frame")
    } else {
        None
    }
}

impl Session {
    /// The Frame button of the CNC page `page`.
    pub(in crate::session) fn cnc_frame_view(&self, page: &CncPage) -> FrameView {
        let cause = frame_cause(&self.cnc_job(page, CncBuild::Cached));
        FrameView {
            enabled: cause.is_none(),
            cause,
        }
    }

    /// The frame text of the active CNC page in `picked`'s shape; `None` off a CNC page or while
    /// it cannot be framed. Nothing is written to the project.
    pub(in crate::session) fn cnc_frame_bytes(&self, picked: PickedShape) -> Option<Vec<u8>> {
        let page = self.active_cnc()?;
        let job = self.cnc_job(&page, CncBuild::Cached);
        frame_cause(&job).is_none().then_some(())?;
        let values = &page.copy.values;
        let header = FrameHeader {
            page: &page.page.name,
            safe: values.safe_height,
            max_rate: values.max_rate,
        };
        write_frame(&job.job, shape_of(picked), &header).map(String::into_bytes)
    }

    /// The document point of the work position `(x_mm, y_mm)` on the active CNC page: work Y
    /// counts up from the page's bottom edge (criterion 12).
    pub(in crate::session) fn cnc_frame_head_place(&self, x_mm: f64, y_mm: f64) -> Option<Point> {
        let page = self.active_cnc()?;
        let height = page.page.size.height.as_mm();
        Some(Point::new(
            page.page.origin.x + x_mm,
            page.page.origin.y + height - y_mm,
        ))
    }
}
