//! One straight move of a tool stamped into the height map (`specs/0161-cnc-output` criterion
//! 108, `adrs.md` CN44): each cell takes `min over t of z(t) + profile(|p - c(t)|)`.

use super::grid::CellZ;
use super::map::HeightMap;
use super::shape::ToolShape;

/// The golden-section search stops when the bracket is this short along the move, in mm.
const SEARCH_MM: f64 = 0.000_5;

/// What one stamp did.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Stamp {
    /// The cells visited (the move's box grown by the tool's reach).
    pub(crate) visits: usize,
    /// The most a cell half a cell inside the tool's reach was lowered, in mm, and that
    /// cell's centre in work mm.
    pub(crate) deepest: Option<(f64, (f64, f64))>,
}

impl Stamp {
    fn lowered(&mut self, by: f64, at: (f64, f64)) {
        if self.deepest.is_none_or(|(d, _)| by > d) {
            self.deepest = Some((by, at));
        }
    }
}

/// A straight move in the XY plane seen from a cell: the cell less the move's start, the
/// move's XY step and its squared length.
#[derive(Clone, Copy)]
struct Seen {
    rel: (f64, f64),
    step: (f64, f64),
    len2: f64,
}

impl Seen {
    /// The squared XY distance from the cell to the point `t` along the move.
    fn dist2_at(self, t: f64) -> f64 {
        let (x, y) = (self.rel.0 - t * self.step.0, self.rel.1 - t * self.step.1);
        x * x + y * y
    }

    /// The `t` in `[0, 1]` nearest the cell; 0 for a move without XY motion.
    fn nearest(self) -> f64 {
        if self.len2 < 1e-18 {
            return 0.0;
        }
        ((self.rel.0 * self.step.0 + self.rel.1 * self.step.1) / self.len2).clamp(0.0, 1.0)
    }

    /// The `t` in `[0, 1]` where the move lies within `radius` of the cell.
    fn within(self, radius: f64) -> Option<(f64, f64)> {
        let along = self.rel.0 * self.step.0 + self.rel.1 * self.step.1;
        let rel2 = self.rel.0 * self.rel.0 + self.rel.1 * self.rel.1;
        let disc = along * along - self.len2 * (rel2 - radius * radius);
        if disc < 0.0 {
            return None;
        }
        let root = disc.sqrt();
        let first = ((along - root) / self.len2).max(0.0);
        let last = ((along + root) / self.len2).min(1.0);
        (first <= last).then_some((first, last))
    }
}

/// The lowest `z(t) + profile(|cell - c(t)|)` over `t` in `span` with `z(t) = start + t rise`;
/// convex for every shape, found by golden-section search to [`SEARCH_MM`] along a move of
/// `length` mm.
fn lowest_on(
    shape: ToolShape,
    seen: Seen,
    (start, rise): (f64, f64),
    span: (f64, f64),
    length: f64,
) -> f64 {
    let radius = shape.radius();
    let surface = |t: f64| {
        let dist = seen.dist2_at(t).sqrt().min(radius);
        start + t * rise + shape.profile(dist).unwrap_or(radius)
    };
    let ratio = 0.5 * (5.0_f64.sqrt() - 1.0);
    let (mut lo, mut hi) = span;
    let mut best = surface(lo).min(surface(hi));
    let (mut left, mut right) = (hi - ratio * (hi - lo), lo + ratio * (hi - lo));
    let (mut at_left, mut at_right) = (surface(left), surface(right));
    while (hi - lo) * length > SEARCH_MM {
        if at_left <= at_right {
            hi = right;
            right = left;
            at_right = at_left;
            left = hi - ratio * (hi - lo);
            at_left = surface(left);
        } else {
            lo = left;
            left = right;
            at_left = at_right;
            right = lo + ratio * (hi - lo);
            at_right = surface(right);
        }
        best = best.min(at_left).min(at_right);
    }
    best
}

/// The cells a sweep of segment `s` of `job` visits on `map`'s grid, without sweeping.
pub(crate) fn visits_of(
    map: &HeightMap,
    job: &super::job::MapJob,
    s: &super::job::MapSegment,
) -> usize {
    let (from, to) = (s.from, s.to);
    let low = from.z().min(to.z());
    if low >= CellZ::TOP.get() {
        return 0;
    }
    let reach = job.tools()[s.tool].shape.reach(CellZ::TOP.get() - low);
    let grid = map.grid();
    let cols = grid.cols_within(from.x().min(to.x()) - reach, from.x().max(to.x()) + reach);
    let rows = grid.rows_within(from.y().min(to.y()) - reach, from.y().max(to.y()) + reach);
    cols.len() * rows.len()
}

/// Stamps the tool `shape` moving straight from `from` to `to` (work mm) into `map`.
pub(crate) fn sweep(map: &mut HeightMap, from: [f64; 3], to: [f64; 3], shape: ToolShape) -> Stamp {
    let mut stamp = Stamp::default();
    let low = from[2].min(to[2]);
    let top = CellZ::TOP.get();
    if low >= top {
        return stamp;
    }
    let reach = shape.reach(top - low);
    let grid = map.grid();
    let cols = grid.cols_within(from[0].min(to[0]) - reach, from[0].max(to[0]) + reach);
    let rows = grid.rows_within(from[1].min(to[1]) - reach, from[1].max(to[1]) + reach);
    stamp.visits = cols.len() * rows.len();
    let step = (to[0] - from[0], to[1] - from[1]);
    let rise = to[2] - from[2];
    let len2 = step.0 * step.0 + step.1 * step.1;
    let length = (len2 + rise * rise).sqrt();
    let level = len2 < 1e-18 || rise.abs() < 1e-12;
    let reach2 = reach * reach;
    let inner2 = {
        let v = (reach - grid.cell_mm() / 2.0).max(0.0);
        v * v
    };
    for row in rows {
        for col in cols.clone() {
            let centre = grid.centre(col, row);
            let seen = Seen {
                rel: (centre.0 - from[0], centre.1 - from[1]),
                step,
                len2,
            };
            let nearest2 = seen.dist2_at(seen.nearest());
            let z = if level {
                // A level move or a plunge: the tip at its lowest where the move is nearest.
                if nearest2 > reach2 {
                    continue;
                }
                let Some(h) = shape.profile(nearest2.sqrt()) else {
                    continue;
                };
                low + h
            } else {
                let Some(span) = seen.within(reach) else {
                    continue;
                };
                if shape.is_flat() {
                    (from[2] + span.0 * rise).min(from[2] + span.1 * rise)
                } else {
                    lowest_on(shape, seen, (from[2], rise), span, length)
                }
            };
            let (tile, i) = grid.slot(col, row);
            #[allow(clippy::cast_possible_truncation)] // a Z within the machine travel fits an f32
            // A warning reads only cells half a cell inside the tool's reach, so an arc fit
            // within its tolerance does not leave a sliver that reads as a deep cut.
            if let Some(old) = map.lower(tile, i, z as f32)
                && nearest2 <= inner2
            {
                stamp.lowered(f64::from(old) - z, centre);
            }
        }
    }
    stamp
}

#[cfg(test)]
mod tests {
    use super::super::grid::Grid;
    use super::*;

    fn map() -> HeightMap {
        HeightMap::new(Grid::for_area(20.0, 20.0))
    }

    /// The exact surface `min over t` of the move, by brute force over 20,000 steps.
    fn exact(shape: ToolShape, from: [f64; 3], to: [f64; 3], p: (f64, f64)) -> f64 {
        let mut best = f64::INFINITY;
        for k in 0..=20_000 {
            let t = f64::from(k) / 20_000.0;
            let c = (
                from[0] + t * (to[0] - from[0]),
                from[1] + t * (to[1] - from[1]),
            );
            if let Some(h) = shape.profile(libm::hypot(p.0 - c.0, p.1 - c.1)) {
                best = best.min(from[2] + t * (to[2] - from[2]) + h);
            }
        }
        best.min(0.0)
    }

    #[test]
    fn c113_every_shape_on_level_sloped_and_plunging_moves_matches_the_exact_surface() {
        let shapes = [
            ToolShape::Flat { r: 1.5875 },
            ToolShape::Ball { r: 1.5875 },
            ToolShape::Vee {
                half_tan: 1.0,
                tip_r: 0.1,
                r: 6.35,
            },
            ToolShape::Drill { r: 1.5 },
        ];
        let moves = [
            ([5.0, 10.0, -1.0], [15.0, 10.0, -1.0]),
            ([4.0, 5.0, -0.2], [16.0, 14.0, -2.5]),
            ([10.0, 10.0, 0.5], [10.0, 10.0, -2.0]),
            ([3.0, 17.0, -2.0], [9.0, 12.0, 0.3]),
        ];
        for shape in shapes {
            for (from, to) in moves {
                let mut m = map();
                sweep(&mut m, from, to, shape);
                let g = m.grid();
                for row in (0..g.rows()).step_by(3) {
                    for col in (0..g.cols()).step_by(3) {
                        let want = exact(shape, from, to, g.centre(col, row));
                        let got = m.at(col, row).get();
                        // 0.01 mm, the brute force's own step aside (its 0.0006 mm per step).
                        assert!(
                            (got - want).abs() <= 0.002,
                            "{shape:?} {from:?}->{to:?} at {col},{row}: {got} vs {want}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_move_above_the_material_visits_nothing() {
        let mut m = map();
        let stamp = sweep(
            &mut m,
            [0.0, 0.0, 5.0],
            [20.0, 20.0, 5.0],
            ToolShape::Flat { r: 3.0 },
        );
        assert_eq!(stamp, Stamp::default());
        assert_eq!(m.removed().mm3(), 0.0);
    }
}
