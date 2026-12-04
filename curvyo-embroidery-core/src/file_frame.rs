//! The page-to-file mapping of a stitch file (`specs/0160-embroidery` criteria 14, 136, 140,
//! `adrs.md` EM10, EM45): page mm (Y down) to whole tenths from the work-area centre (Y up) and
//! back, one pair so an import lands where the export reads it.

use curvyo_document_core::Point;

use crate::stitch::{StitchPoint, TenthMm};

/// The needle position of page point `p` on a page whose work-area centre is `centre`: from the
/// centre, Y up, rounded once to whole tenths (EM3).
#[must_use]
pub fn page_to_file(centre: Point, p: Point) -> StitchPoint {
    StitchPoint {
        x: TenthMm::of_mm(p.x - centre.x),
        y: TenthMm::of_mm(centre.y - p.y),
    }
}

/// The page point of needle position `at` on a page whose work-area centre is `centre`: the
/// inverse of [`page_to_file`].
#[must_use]
pub fn file_to_page(centre: Point, at: StitchPoint) -> Point {
    Point::new(centre.x + at.x.mm(), centre.y - at.y.mm())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_directions_are_inverses_on_whole_tenths() {
        for centre in [Point::new(95.0, 145.0), Point::new(310.25, -12.5)] {
            for (x, y) in [(0, 0), (1, -1), (-1213, 4567), (999_999, -999_999)] {
                let at = StitchPoint::new(x, y);
                assert_eq!(page_to_file(centre, file_to_page(centre, at)), at);
            }
        }
        let centre = Point::new(95.0, 145.0);
        assert_eq!(
            file_to_page(centre, StitchPoint::new(10, 20)),
            Point::new(96.0, 143.0),
            "Y up in the file, Y down on the page"
        );
    }
}
