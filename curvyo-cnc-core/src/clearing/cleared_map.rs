//! The material a Pocket's clearing has still to remove (`specs/0161-cnc-output` criteria 137,
//! 139 and 140, `adrs.md` CN52): one bit per cell over the item, set while the cell is uncut.

use curvyo_document_core::Point;

/// The finest cell in mm: a hundredth of the tool's diameter, no finer than this.
const MIN_CELL_MM: f64 = 0.001;
/// The most cells a map holds (2 MiB of bits); a larger item gets larger cells.
const MAX_CELLS: f64 = 16_777_216.0;

/// A bit raster of uncut material over a rectangle.
#[derive(Debug, Clone)]
pub(crate) struct ClearedMap {
    /// The corner of cell (0, 0) in page mm.
    x0: f64,
    y0: f64,
    /// The cell's side in mm, a whole number of micrometres.
    cell: f64,
    /// Columns and rows.
    cols: usize,
    rows: usize,
    /// 64-bit words per row.
    stride: usize,
    /// The bits, row after row; a set bit is uncut material.
    bits: Vec<u64>,
}

/// The cell side for a tool of `diameter` over `width` x `height` mm: `diameter` / 100 rounded
/// to whole micrometres, grown until the map holds at most 2^24 cells.
pub(crate) fn cell_for(diameter: f64, width: f64, height: f64) -> f64 {
    let mut cell = ((diameter / 100.0) * 1_000.0).round().max(1.0) / 1_000.0;
    while (width / cell).ceil() * (height / cell).ceil() > MAX_CELLS {
        cell += MIN_CELL_MM.max(cell * 0.1);
        cell = (cell * 1_000.0).round() / 1_000.0;
    }
    cell
}

/// The x span of a disc of radius `r` about `c` on the line `y`, if it meets it.
fn disc_span(c: Point, r: f64, y: f64) -> Option<(f64, f64)> {
    let dy = y - c.y;
    let h = r * r - dy * dy;
    (h >= 0.0).then(|| {
        let half = h.sqrt();
        (c.x - half, c.x + half)
    })
}

/// A tool of radius `r` moved along the segment `a`-`b`, with the numbers its row spans share.
struct Capsule {
    a: Point,
    b: Point,
    r: f64,
    /// The segment's length.
    len: f64,
    /// Its unit direction (0 when it has no length).
    ux: f64,
    uy: f64,
}

impl Capsule {
    fn new(a: Point, b: Point, r: f64) -> Self {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = libm::hypot(dx, dy);
        let (ux, uy) = if len > 0.0 {
            (dx / len, dy / len)
        } else {
            (0.0, 0.0)
        };
        Self {
            a,
            b,
            r,
            len,
            ux,
            uy,
        }
    }

    /// Its x span on the line `y`.
    fn span(&self, y: f64) -> Option<(f64, f64)> {
        let Self {
            a,
            b,
            r,
            len,
            ux,
            uy,
        } = *self;
        let mut span: Option<(f64, f64)> = None;
        let mut join = |part: Option<(f64, f64)>| {
            if let Some((lo, hi)) = part {
                span = Some(span.map_or((lo, hi), |(was_lo, was_hi)| {
                    (was_lo.min(lo), was_hi.max(hi))
                }));
            }
        };
        join(disc_span(a, r, y));
        join(disc_span(b, r, y));
        if len > 0.0 && (b.y - a.y).abs() > 1e-12 {
            // The band |n . (p - a)| <= r and 0 <= d . (p - a) <= len on the line y, both
            // linear in x.
            let mut lo = f64::NEG_INFINITY;
            let mut hi = f64::INFINITY;
            let mut clip = |coef: f64, base: f64, min: f64, max: f64| {
                // min <= coef * x + base <= max
                if coef.abs() < 1e-15 {
                    if base < min || base > max {
                        lo = f64::INFINITY;
                    }
                    return;
                }
                let (at_min, at_max) = ((min - base) / coef, (max - base) / coef);
                lo = lo.max(at_min.min(at_max));
                hi = hi.min(at_min.max(at_max));
            };
            let ry = y - a.y;
            clip(-uy, ux * ry + uy * a.x, -r, r);
            clip(ux, uy * ry - ux * a.x, 0.0, len);
            if lo <= hi {
                join(Some((lo, hi)));
            }
        } else if len > 0.0 && (y - a.y).abs() <= r {
            join(Some((a.x.min(b.x), a.x.max(b.x))));
        }
        span
    }
}

impl ClearedMap {
    /// An empty map (nothing to cut) covering `min` to `max` with cells of `cell` mm.
    pub(crate) fn new(min: Point, max: Point, cell: f64) -> Self {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: a positive, bounded count of cells (at most 2^24 by `cell_for`)
        let count = |span: f64| ((span / cell).ceil().max(1.0)) as usize;
        let (cols, rows) = (count(max.x - min.x), count(max.y - min.y));
        let stride = cols.div_ceil(64);
        Self {
            x0: min.x,
            y0: min.y,
            cell,
            cols,
            rows,
            stride,
            bits: vec![0; stride * rows],
        }
    }

    /// The cell's side in mm.
    pub(crate) const fn cell(&self) -> f64 {
        self.cell
    }

    /// The centre of row `row`'s cells in mm.
    fn row_y(&self, row: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)] // invariant: at most 2^24 rows
        let r = row as f64;
        self.y0 + (r + 0.5) * self.cell
    }

    /// The columns whose centres lie in `[from, to]` mm, clipped to the map; `None` when none do.
    fn columns(&self, from: f64, to: f64) -> Option<(usize, usize)> {
        let first = ((from - self.x0) / self.cell - 0.5).ceil().max(0.0);
        let last = ((to - self.x0) / self.cell - 0.5).floor();
        #[allow(clippy::cast_precision_loss)] // invariant: at most 2^24 columns
        let last = last.min(self.cols as f64 - 1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: both lie within 0 and the column count
        (first <= last).then_some((first as usize, last as usize))
    }

    /// The rows whose centres lie in `[from, to]` mm, clipped to the map.
    fn row_range(&self, from: f64, to: f64) -> std::ops::Range<usize> {
        let first = ((from - self.y0) / self.cell - 0.5).ceil().max(0.0);
        #[allow(clippy::cast_precision_loss)] // invariant: at most 2^24 rows
        let last = (((to - self.y0) / self.cell - 0.5).floor() + 1.0).min(self.rows as f64);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: both lie within 0 and the row count
        if first < last {
            first as usize..last as usize
        } else {
            0..0
        }
    }

    /// Sets (`on`) or clears the bits of row `row` from column `a` to `b`, both included.
    fn set_span(&mut self, row: usize, (a, b): (usize, usize), on: bool) {
        let base = row * self.stride;
        let (wa, wb) = (a / 64, b / 64);
        for w in wa..=wb {
            let lo = if w == wa { a % 64 } else { 0 };
            let hi = if w == wb { b % 64 } else { 63 };
            let mask = (u64::MAX >> (63 - hi)) & (u64::MAX << lo);
            if on {
                self.bits[base + w] |= mask;
            } else {
                self.bits[base + w] &= !mask;
            }
        }
    }

    /// How many bits of row `row` from column `a` to `b` are set.
    fn count_span(&self, row: usize, (a, b): (usize, usize)) -> u32 {
        let base = row * self.stride;
        let (wa, wb) = (a / 64, b / 64);
        (wa..=wb)
            .map(|w| {
                let lo = if w == wa { a % 64 } else { 0 };
                let hi = if w == wb { b % 64 } else { 63 };
                let mask = (u64::MAX >> (63 - hi)) & (u64::MAX << lo);
                (self.bits[base + w] & mask).count_ones()
            })
            .sum()
    }

    /// Marks the region of `rings` (even-odd) as uncut material.
    pub(crate) fn fill(&mut self, rings: &[Vec<Point>]) {
        for row in 0..self.rows {
            let y = self.row_y(row);
            let mut xs: Vec<f64> = Vec::new();
            for ring in rings {
                let n = ring.len();
                for i in 0..n {
                    let (a, b) = (ring[i], ring[(i + 1) % n]);
                    if (a.y > y) != (b.y > y) {
                        xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                    }
                }
            }
            xs.sort_by(f64::total_cmp);
            for pair in xs.as_chunks::<2>().0 {
                if let Some(span) = self.columns(pair[0], pair[1]) {
                    self.set_span(row, span, true);
                }
            }
        }
    }

    /// Clears the cells within `r` of the segment `a`-`b` (a tool moved along it).
    pub(crate) fn cut_capsule(&mut self, a: Point, b: Point, r: f64) {
        let capsule = Capsule::new(a, b, r);
        for row in self.row_range(a.y.min(b.y) - r, a.y.max(b.y) + r) {
            let y = self.row_y(row);
            if let Some(span) = capsule.span(y).and_then(|(lo, hi)| self.columns(lo, hi)) {
                self.set_span(row, span, false);
            }
        }
    }

    /// Clears the cells within `r` of `c`.
    pub(crate) fn cut_disc(&mut self, c: Point, r: f64) {
        self.cut_capsule(c, c, r);
    }

    /// How many uncut cells lie within `r` of the segment `a`-`b`.
    pub(crate) fn uncut_in_capsule(&self, a: Point, b: Point, r: f64) -> u32 {
        let capsule = Capsule::new(a, b, r);
        self.row_range(a.y.min(b.y) - r, a.y.max(b.y) + r)
            .map(|row| {
                let y = self.row_y(row);
                capsule
                    .span(y)
                    .and_then(|(lo, hi)| self.columns(lo, hi))
                    .map_or(0, |span| self.count_span(row, span))
            })
            .sum()
    }

    /// How many uncut cells lie within `r` of `to` but not of `from`: what a tool moved from
    /// `from` to `to` meets first.
    pub(crate) fn uncut_ahead(&self, from: Point, to: Point, r: f64) -> u32 {
        self.uncut_ahead_padded(from, to, r, 0.0)
    }

    /// [`Self::uncut_ahead`] with the new disc grown and the old one shrunk by `pad`: a count
    /// that never falls short of the area the cells' rounding hides.
    pub(crate) fn uncut_ahead_padded(&self, from: Point, to: Point, r: f64, pad: f64) -> u32 {
        let mut count = 0;
        for row in self.row_range(to.y - r - pad, to.y + r + pad) {
            let y = self.row_y(row);
            let Some((lo, hi)) = disc_span(to, r + pad, y) else {
                continue;
            };
            let Some(span) = self.columns(lo, hi) else {
                continue;
            };
            count += self.count_span(row, span);
            // The cells in both discs: the same closed test, so the difference is exact.
            if let Some((olo, ohi)) = disc_span(from, (r - pad).max(0.0), y)
                && let Some(both) = self.columns(lo.max(olo), hi.min(ohi))
            {
                count -= self.count_span(row, both);
            }
        }
        count
    }

    /// Whether the cell under `p` is uncut; off the map is cut.
    pub(crate) fn uncut_at(&self, p: Point) -> bool {
        let (cx, cy) = ((p.x - self.x0) / self.cell, (p.y - self.y0) / self.cell);
        #[allow(clippy::cast_precision_loss)] // invariant: at most 2^24 cells per side
        if cx < 0.0 || cy < 0.0 || cx >= self.cols as f64 || cy >= self.rows as f64 {
            return false;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // invariant: checked to lie on the map
        let (col, row) = (cx as usize, cy as usize);
        self.bits[row * self.stride + col / 64] >> (col % 64) & 1 == 1
    }

    /// The centre of the uncut cell nearest `p`, `None` when nothing is uncut: rows from `p`'s
    /// outward until a row lies farther than the best found.
    pub(crate) fn nearest_uncut(&self, p: Point) -> Option<Point> {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        // invariant: clamped to the rows of the map
        let home = ((p.y - self.y0) / self.cell)
            .floor()
            .clamp(0.0, self.rows as f64 - 1.0) as usize;
        // The columns whose centres lie at or left of `p`: those below `split`.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        // invariant: clamped to 0 and the column count (at most 2^24)
        let split = ((p.x - self.x0) / self.cell + 0.5)
            .floor()
            .clamp(0.0, self.cols as f64) as usize;
        // The best squared distance and its cell centre.
        let mut best: Option<(f64, Point)> = None;
        for k in 0..self.rows {
            #[allow(clippy::cast_precision_loss)] // invariant: at most 2^24 rows
            let gap = (k as f64 - 1.0) * self.cell;
            if best.is_some_and(|(d2, _)| gap > 0.0 && gap * gap > d2)
                || (k > home && home + k >= self.rows)
            {
                break;
            }
            let rows = [home.checked_sub(k), (k > 0).then_some(home + k)];
            for row in rows.into_iter().flatten().filter(|&r| r < self.rows) {
                let y = self.row_y(row);
                let dy2 = (y - p.y) * (y - p.y);
                // The row's nearest uncut cell is the last one whose centre lies at or left of
                // `p` or the first one right of it; on a tie the left one, as a scan from the
                // left keeps it.
                let (left, right) = self.around(row, split);
                let d2 = |col: usize| {
                    let dx = self.col_x(col) - p.x;
                    dx * dx + dy2
                };
                let nearest = match (left, right) {
                    (Some(l), Some(r)) => Some(if d2(l) <= d2(r) { l } else { r }),
                    (l, r) => l.or(r),
                };
                if let Some(col) = nearest
                    && best.is_none_or(|(b, _)| d2(col) < b)
                {
                    best = Some((d2(col), Point::new(self.col_x(col), y)));
                }
            }
        }
        best.map(|(_, at)| at)
    }

    /// The centre of column `col`'s cells in mm.
    fn col_x(&self, col: usize) -> f64 {
        #[allow(clippy::cast_precision_loss)] // invariant: at most 2^24 columns
        let c = col as f64;
        self.x0 + (c + 0.5) * self.cell
    }

    /// In row `row`, the last uncut column below `split` and the first at or above it.
    fn around(&self, row: usize, split: usize) -> (Option<usize>, Option<usize>) {
        let words = &self.bits[row * self.stride..(row + 1) * self.stride];
        let (sw, below) = (split / 64, (1u64 << (split % 64)) - 1);
        let left = (0..self.stride.min(sw + 1)).rev().find_map(|w| {
            let word = if w == sw { words[w] & below } else { words[w] };
            (word != 0).then(|| w * 64 + 63 - word.leading_zeros() as usize)
        });
        let right = (sw..self.stride).find_map(|w| {
            let word = if w == sw { words[w] & !below } else { words[w] };
            (word != 0).then(|| w * 64 + word.trailing_zeros() as usize)
        });
        (left, right)
    }

    /// How many cells are uncut.
    #[cfg(test)]
    pub(crate) fn uncut(&self) -> u64 {
        self.bits.iter().map(|w| u64::from(w.count_ones())).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square_map(w: f64, cell: f64) -> ClearedMap {
        let mut map = ClearedMap::new(Point::new(0.0, 0.0), Point::new(w, w), cell);
        map.fill(&[vec![
            Point::new(0.0, 0.0),
            Point::new(w, 0.0),
            Point::new(w, w),
            Point::new(0.0, w),
        ]]);
        map
    }

    #[test]
    fn cn52_a_filled_square_and_a_cut_disc_count_their_cells() {
        let mut map = square_map(10.0, 0.05);
        assert_eq!(map.uncut(), 200 * 200);
        map.cut_disc(Point::new(5.0, 5.0), 2.0);
        #[allow(clippy::cast_precision_loss)]
        let removed = (200 * 200 - map.uncut()) as f64 * 0.05 * 0.05;
        assert!(
            (removed - std::f64::consts::PI * 4.0).abs() < 0.05,
            "{removed}"
        );
        assert!(!map.uncut_at(Point::new(5.0, 5.0)) && map.uncut_at(Point::new(1.0, 1.0)));
    }

    #[test]
    fn cn52_a_straight_step_meets_its_engagement_ahead() {
        // A 6 mm tool at the edge of a slot cut 1 mm deep into the material from y = 0.
        let mut map = square_map(20.0, 0.06);
        map.cut_capsule(Point::new(0.0, 0.0), Point::new(20.0, 0.0), 3.0);
        // Moving along x 0.3 mm, 1 mm further in: about 0.3 x 1 mm of material ahead.
        let (from, to) = (Point::new(10.0, 1.0), Point::new(10.3, 1.0));
        #[allow(clippy::cast_precision_loss)]
        let area = f64::from(map.uncut_ahead(from, to, 3.0)) * 0.06 * 0.06;
        assert!((area - 0.3).abs() < 0.05, "{area}");
        assert_eq!(
            map.uncut_in_capsule(Point::new(5.0, 0.0), Point::new(8.0, 0.0), 2.9),
            0
        );
    }

    #[test]
    fn cn52_the_cell_is_a_hundredth_of_the_tool_capped_at_2_pow_24() {
        assert!((cell_for(6.0, 100.0, 100.0) - 0.06).abs() < 1e-12);
        let big = cell_for(6.0, 2_000.0, 2_000.0);
        assert!(
            {
                let v = (2_000.0 / big).ceil();
                v * v
            } <= MAX_CELLS,
            "{big}"
        );
    }
}
