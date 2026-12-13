//! The height map's cell per page (`specs/aavx-cnc-3d-preview-panel` criteria 13, 14, 16,
//! `adrs.md` PV4): the finest cell whose grid stays within the cell cap and whose build stays
//! within the visit cap.

use super::grid::{Grid, MAX_CELLS};
use super::job::{MapSegment, MapTool};

/// The cells the rule tries, finest first (criterion 14).
pub const CELLS_MM: [f64; 5] = [0.05, 0.1, 0.15, 0.2, 0.25];

/// The most cell visits a page's full build may take (PV4: the visits the reference build, the
/// job of 1,000 Profile items of criterion 115 at 0.05 mm, sweeps in 1,500 ms of thread CPU time,
/// less 20 %). **Unmeasured in a release build:** measured 2026-12-13 in a test build only
/// (`aavx_c16_...` in the editor's budget tests), 27 million visits per second, which would give 32
/// million; the release run PV4 names did not build. 47 million is kept as a **Proposal** so no
/// page gets a cell coarser than the 0.25 mm of today's criterion 115 job (`docs/technical-debt.md`,
/// "The height map's visit cap is not measured in a release build").
pub const VISIT_CAP: f64 = 47_000_000.0;

/// The area in mm² the job's cutting segments sweep inside the extent `origin`, `size`: each
/// segment's box grown by its tool's reach at its depth, clipped to the extent. A segment above
/// the material sweeps nothing, as the build skips it.
#[must_use]
pub fn swept_mm2(
    segments: &[MapSegment],
    tools: &[MapTool],
    (origin, size): ((f64, f64), (f64, f64)),
) -> f64 {
    let (x_lo, y_lo) = origin;
    let (x_hi, y_hi) = (origin.0 + size.0, origin.1 + size.1);
    segments
        .iter()
        .filter_map(|s| {
            let low = s.from.z().min(s.to.z());
            if low >= 0.0 {
                return None;
            }
            let reach = tools.get(s.tool)?.shape.reach(-low);
            let w = (s.from.x().max(s.to.x()) + reach).min(x_hi)
                - (s.from.x().min(s.to.x()) - reach).max(x_lo);
            let h = (s.from.y().max(s.to.y()) + reach).min(y_hi)
                - (s.from.y().min(s.to.y()) - reach).max(y_lo);
            (w > 0.0 && h > 0.0).then_some(w * h)
        })
        .sum()
}

/// The cells of a grid of `cell` mm over `size`.
fn cells(size: (f64, f64), cell: f64) -> usize {
    let g = Grid::over((0.0, 0.0), size, cell);
    g.cols() * g.rows()
}

/// The cell for an extent of `size` mm whose job sweeps `swept` mm² (criterion 14): the finest
/// of [`CELLS_MM`] with at most [`MAX_CELLS`] cells and at most [`VISIT_CAP`] visits; when none
/// fits, 0.5 mm, 1 mm and on doubling until both hold, so no page is refused.
#[must_use]
pub fn choose_cell(size: (f64, f64), swept: f64) -> f64 {
    let fits = |cell: f64| cells(size, cell) <= MAX_CELLS && swept / (cell * cell) <= VISIT_CAP;
    if let Some(&cell) = CELLS_MM.iter().find(|&&c| fits(c)) {
        return cell;
    }
    let mut cell = 0.5;
    while !fits(cell) {
        cell *= 2.0;
    }
    cell
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::height_map::ToolShape;
    use crate::work::WorkPoint;

    fn cut(from: (f64, f64), to: (f64, f64), z: f64) -> MapSegment {
        MapSegment {
            from: WorkPoint::mm(from.0, from.1, z),
            to: WorkPoint::mm(to.0, to.1, z),
            rapid: false,
            tool: 0,
            move_index: 0,
            operation: 0,
            drilled: false,
        }
    }

    #[test]
    fn c14_the_rule_is_a_table_of_extents_and_swept_areas() {
        // (extent, swept mm², cell): the cell cap decides the empty jobs, the visit cap the
        // busy ones (PV4's examples).
        let table = [
            ((100.0, 100.0), 0.0, 0.05),         // 4 million cells
            ((200.0, 150.0), 0.0, 0.05),         // 12 million
            ((300.0, 300.0), 0.0, 0.1),          // 0.05 would be 36 million; 9 million
            ((600.0, 400.0), 0.0, 0.15),         // 10.7 million
            ((1_000.0, 1_000.0), 0.0, 0.25),     // 16 million
            ((2_000.0, 1_500.0), 0.0, 0.5),      // none of the table; 12 million
            ((100.0, 100.0), 10_000.0, 0.05),    // 4 million visits
            ((100.0, 100.0), 200_000.0, 0.1),    // 80 million at 0.05, 20 million at 0.1
            ((300.0, 300.0), 1_500_000.0, 0.2),  // 66.7 million at 0.15, 37.5 at 0.2
            ((300.0, 300.0), 90_000_000.0, 2.0), // 90 at 1 mm, 22.5 at 2 mm
        ];
        for (size, swept, want) in table {
            assert_eq!(choose_cell(size, swept), want, "{size:?} {swept}");
        }
        assert_eq!(cells((100.0, 100.0), 0.05), 4_000_000);
    }

    #[test]
    fn c14_the_swept_area_is_each_cutting_box_grown_by_the_reach_and_clipped() {
        let tools = [MapTool {
            shape: ToolShape::Flat { r: 1.0 },
            step_down: None,
        }];
        let extent = ((0.0, 0.0), (100.0, 100.0));
        // A 10 mm cut: 12 x 2 mm.
        let one = [cut((10.0, 10.0), (20.0, 10.0), -1.0)];
        assert!((swept_mm2(&one, &tools, extent) - 24.0).abs() < 1e-9);
        // Above the material it sweeps nothing; at the edge its box is clipped.
        let above = [cut((10.0, 10.0), (20.0, 10.0), 1.0)];
        assert_eq!(swept_mm2(&above, &tools, extent), 0.0);
        let edge = [cut((0.0, 50.0), (10.0, 50.0), -1.0)];
        assert!((swept_mm2(&edge, &tools, extent) - 22.0).abs() < 1e-9);
        // Off a stock box that starts at (50, 50), nothing.
        let off = ((50.0, 50.0), (20.0, 20.0));
        assert_eq!(swept_mm2(&one, &tools, off), 0.0);
    }
}
