//! Where a fixture's origin lies as a reference point (`specs/0140-laser-positioning` criterion 14,
//! `adrs.md` P3): in the job file's work coordinates and in machine millimetres.

use curvyo_document_core::Point;
use curvyo_geometry_core::um_of_mm;
use curvyo_library_core::MachineMm;

use crate::job_input::PointUm;
use crate::job_moves::Frame;

/// The job file's coordinates of the page point `at` (millimetres from the page's top left, Y
/// down): measured from the origin corner with the axes into the bed, rounded to whole µm.
#[must_use]
pub fn work_point_of_page(frame: &Frame, at: Point) -> PointUm {
    frame.machine_point(PointUm::new(um_of_mm(at.x), um_of_mm(at.y)))
}

/// The machine millimetres of the work point `work` under the work offset `wco` the controller
/// last reported: `machine = job + WCO`, the inverse of `work_point_of` (`adrs.md` P3). The offset
/// is taken as 0 by the caller when none was reported.
#[must_use]
pub fn machine_mm_of_work(work: PointUm, wco: PointUm) -> (MachineMm, MachineMm) {
    #[allow(clippy::cast_precision_loss)] // ±10 m in µm is far below 2^53
    let mm = |um: i64| MachineMm(um as f64 / 1_000.0);
    (mm(work.x + wco.x), mm(work.y + wco.y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::work_point_of;
    use crate::machine_profile::OriginCorner;

    fn frame(corner: OriginCorner) -> Frame {
        Frame {
            corner,
            width: 400_000,
            height: 300_000,
        }
    }

    #[test]
    fn a_page_point_is_measured_from_each_origin_corner() {
        let at = |c| work_point_of_page(&frame(c), Point::new(100.0, 40.0));
        assert_eq!(at(OriginCorner::TopLeft), PointUm::new(100_000, 40_000));
        assert_eq!(at(OriginCorner::TopRight), PointUm::new(300_000, 40_000));
        assert_eq!(at(OriginCorner::BottomLeft), PointUm::new(100_000, 260_000));
        assert_eq!(
            at(OriginCorner::BottomRight),
            PointUm::new(300_000, 260_000)
        );
    }

    #[test]
    fn a_page_point_rounds_to_whole_micrometres() {
        let p = work_point_of_page(
            &frame(OriginCorner::TopLeft),
            Point::new(0.000_4, 12.345_678),
        );
        assert_eq!(p, PointUm::new(0, 12_346));
    }

    #[test]
    fn the_machine_point_adds_the_work_offset_and_inverts_work_point_of() {
        let wco = PointUm::new(-5_250, 12_000);
        let work = PointUm::new(100_000, 260_000);
        let (x, y) = machine_mm_of_work(work, wco);
        assert!((x.0 - 94.75).abs() < 1e-9 && (y.0 - 272.0).abs() < 1e-9);
        assert_eq!(
            work_point_of(x, y, wco),
            work,
            "the conversions are inverse"
        );
        assert_eq!(
            machine_mm_of_work(work, PointUm::new(0, 0)),
            (MachineMm(100.0), MachineMm(260.0))
        );
    }
}
