//! The area a job's tool sweeps, on a fine bit raster of the test's own (`specs/0161-cnc-output`
//! criteria 137, 139 and 147, finding 4): independent of the builder's material model.

#![allow(
    dead_code,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::many_single_char_names,
    clippy::type_complexity
)]

use curvyo_cnc_core::{CncJob, MoveKind};

/// A bit raster over `[x0, x0 + w] x [y0, y0 + h]` in work mm.
pub struct Fine {
    x0: f64,
    y0: f64,
    pub cell: f64,
    cols: usize,
    rows: usize,
    bits: Vec<bool>,
}

impl Fine {
    /// An empty raster.
    pub fn new(x0: f64, y0: f64, w: f64, h: f64, cell: f64) -> Self {
        let cols = (w / cell).ceil() as usize;
        let rows = (h / cell).ceil() as usize;
        Self {
            x0,
            y0,
            cell,
            cols,
            rows,
            bits: vec![false; cols * rows],
        }
    }

    fn centre(&self, col: usize, row: usize) -> (f64, f64) {
        (
            self.x0 + (col as f64 + 0.5) * self.cell,
            self.y0 + (row as f64 + 0.5) * self.cell,
        )
    }

    /// Sets (`on`) or clears every cell whose centre `inside` holds for, within the box of
    /// `(lo, hi)`.
    fn paint(
        &mut self,
        lo: (f64, f64),
        hi: (f64, f64),
        on: bool,
        inside: impl Fn(f64, f64) -> bool,
    ) {
        let c0 = ((lo.0 - self.x0) / self.cell).floor().max(0.0) as usize;
        let r0 = ((lo.1 - self.y0) / self.cell).floor().max(0.0) as usize;
        let c1 = (((hi.0 - self.x0) / self.cell).ceil() as usize).min(self.cols);
        let r1 = (((hi.1 - self.y0) / self.cell).ceil() as usize).min(self.rows);
        for row in r0..r1 {
            for col in c0..c1 {
                let (x, y) = self.centre(col, row);
                if inside(x, y) {
                    self.bits[row * self.cols + col] = on;
                }
            }
        }
    }

    /// The columns whose centres lie in `[lo, hi]`, clipped; empty as `(1, 0)`.
    fn columns(&self, lo: f64, hi: f64) -> (usize, usize) {
        let first = ((lo - self.x0) / self.cell - 0.5).ceil().max(0.0);
        let last = ((hi - self.x0) / self.cell - 0.5)
            .floor()
            .min(self.cols as f64 - 1.0);
        if first > last {
            (1, 0)
        } else {
            (first as usize, last as usize)
        }
    }

    /// The rows whose centres lie within `[lo, hi]`.
    fn rows_in(&self, lo: f64, hi: f64) -> std::ops::Range<usize> {
        let first = ((lo - self.y0) / self.cell - 0.5).ceil().max(0.0) as usize;
        let last = (((hi - self.y0) / self.cell - 0.5).floor() + 1.0).clamp(0.0, self.rows as f64)
            as usize;
        first..last.max(first)
    }

    /// Sets the cells within `r` of the segment `a`-`b`; `on` false clears them.
    pub fn capsule(&mut self, a: (f64, f64), b: (f64, f64), r: f64, on: bool) {
        for row in self.rows_in(a.1.min(b.1) - r, a.1.max(b.1) + r) {
            let y = self.y0 + (row as f64 + 0.5) * self.cell;
            if let Some((lo, hi)) = capsule_span(a, b, r, y) {
                let (c0, c1) = self.columns(lo, hi);
                for col in c0..=c1.min(self.cols.saturating_sub(1)) {
                    if c0 <= c1 {
                        self.bits[row * self.cols + col] = on;
                    }
                }
            }
        }
    }

    /// How many set cells lie within `r` of `to` but not of `from`, and clears every cell within
    /// `r` of the segment between them: the material a tool step from `from` to `to` removes.
    pub fn take_step(&mut self, from: (f64, f64), to: (f64, f64), r: f64) -> usize {
        let mut n = 0;
        for row in self.rows_in(to.1 - r, to.1 + r) {
            let y = self.y0 + (row as f64 + 0.5) * self.cell;
            let Some((lo, hi)) = capsule_span(to, to, r, y) else {
                continue;
            };
            let (c0, c1) = self.columns(lo, hi);
            let old = capsule_span(from, from, r, y);
            for col in c0..=c1 {
                if c0 > c1 {
                    break;
                }
                let x = self.x0 + (col as f64 + 0.5) * self.cell;
                if old.is_some_and(|(a, b)| a <= x && x <= b) {
                    continue;
                }
                n += usize::from(self.bits[row * self.cols + col]);
            }
        }
        self.capsule(from, to, r, false);
        n
    }

    /// Sets the cells inside the polygon `ring` (even-odd with what is set: toggles).
    pub fn polygon(&mut self, ring: &[(f64, f64)], on: bool) {
        let xs = ring.iter().map(|p| p.0);
        let ys = ring.iter().map(|p| p.1);
        let lo = (
            xs.clone().fold(f64::INFINITY, f64::min),
            ys.clone().fold(f64::INFINITY, f64::min),
        );
        let hi = (
            xs.fold(f64::NEG_INFINITY, f64::max),
            ys.fold(f64::NEG_INFINITY, f64::max),
        );
        self.paint(lo, hi, on, |x, y| inside(ring, (x, y)));
    }

    /// Whether the cell holding (`x`, `y`) is set.
    pub fn at(&self, x: f64, y: f64) -> bool {
        let (c, r) = (
            ((x - self.x0) / self.cell).floor(),
            ((y - self.y0) / self.cell).floor(),
        );
        c >= 0.0
            && r >= 0.0
            && (c as usize) < self.cols
            && (r as usize) < self.rows
            && self.bits[r as usize * self.cols + c as usize]
    }

    /// The box of the set cells: `(min x, min y, max x, max y)` of their edges.
    pub fn extent(&self) -> (f64, f64, f64, f64) {
        let mut out = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for row in 0..self.rows {
            for col in 0..self.cols {
                if self.bits[row * self.cols + col] {
                    let (x, y) = self.centre(col, row);
                    let h = self.cell / 2.0;
                    out = (
                        out.0.min(x - h),
                        out.1.min(y - h),
                        out.2.max(x + h),
                        out.3.max(y + h),
                    );
                }
            }
        }
        out
    }

    /// The farthest a set cell of either raster lies from a set cell of the other, in mm, up to
    /// `reach` (beyond it: `reach` plus a cell).
    pub fn farthest_from(&self, other: &Self, reach: f64) -> f64 {
        let k = (reach / self.cell).ceil() as isize + 1;
        let mut worst: f64 = 0.0;
        for (a, b) in [(self, other), (other, self)] {
            for row in 0..a.rows {
                for col in 0..a.cols {
                    if !a.bits[row * a.cols + col] || b.bits[row * b.cols + col] {
                        continue;
                    }
                    let mut best = f64::INFINITY;
                    for dr in -k..=k {
                        for dc in -k..=k {
                            let (r2, c2) = (row as isize + dr, col as isize + dc);
                            if r2 < 0 || c2 < 0 || r2 as usize >= b.rows || c2 as usize >= b.cols {
                                continue;
                            }
                            if b.bits[r2 as usize * b.cols + c2 as usize] {
                                best = best.min(libm::hypot(dr as f64, dc as f64) * a.cell);
                            }
                        }
                    }
                    worst = worst.max(best.min(reach + a.cell));
                }
            }
        }
        worst
    }
}

/// The x interval of the capsule of radius `r` about `a`-`b` on the line `y` (convex: the hull
/// of its end discs' spans and its band's).
pub fn capsule_span(a: (f64, f64), b: (f64, f64), r: f64, y: f64) -> Option<(f64, f64)> {
    let disc = |c: (f64, f64)| {
        let h = r * r - (y - c.1) * (y - c.1);
        (h >= 0.0).then(|| (c.0 - h.sqrt(), c.0 + h.sqrt()))
    };
    let mut span: Option<(f64, f64)> = None;
    let mut join = |s: Option<(f64, f64)>| {
        if let Some((lo, hi)) = s {
            span = Some(span.map_or((lo, hi), |(l, h)| (l.min(lo), h.max(hi))));
        }
    };
    join(disc(a));
    join(disc(b));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = libm::hypot(dx, dy);
    if len > 0.0 && dy.abs() > 1e-12 {
        let (ux, uy) = (dx / len, dy / len);
        // Along: ux (x - ax) + uy (y - ay) in [0, len]; across: -uy (x - ax) + ux (y - ay) in
        // [-r, r]; both linear in x.
        let mut lo = f64::NEG_INFINITY;
        let mut hi = f64::INFINITY;
        for (coef, base, min, max) in [
            (ux, uy * (y - a.1) - ux * a.0, 0.0, len),
            (-uy, ux * (y - a.1) + uy * a.0, -r, r),
        ] {
            if coef.abs() < 1e-15 {
                if base < min || base > max {
                    lo = f64::INFINITY;
                }
                continue;
            }
            let (p, q) = ((min - base) / coef, (max - base) / coef);
            lo = lo.max(p.min(q));
            hi = hi.min(p.max(q));
        }
        if lo <= hi {
            join(Some((lo, hi)));
        }
    } else if len > 0.0 && (y - a.1).abs() <= r {
        join(Some((a.0.min(b.0), a.0.max(b.0))));
    }
    span
}

/// The distance from `p` to the segment `a`-`b`.
pub fn segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    libm::hypot(p.0 - a.0 - t * dx, p.1 - a.1 - t * dy)
}

/// Whether `p` lies inside `ring` (even-odd).
pub fn inside(ring: &[(f64, f64)], p: (f64, f64)) -> bool {
    let mut odd = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            odd = !odd;
        }
    }
    odd
}

/// The feed segments of `job` (its arcs already cut into chords) at depth `z` within 0.001 mm:
/// cuts and plunges whose both ends lie at `z`.
pub fn level_cuts(job: &CncJob, z: f64) -> Vec<((f64, f64), (f64, f64))> {
    let mut out = Vec::new();
    let mut from = (0.0, 0.0, 0.0);
    for m in &job.moves {
        let to = (m.to.x(), m.to.y(), m.to.z());
        if m.kind != MoveKind::Rapid && (from.2 - z).abs() < 1e-3 && (to.2 - z).abs() < 1e-3 {
            out.push(((from.0, from.1), (to.0, to.1)));
        }
        from = to;
    }
    out
}

/// The cells the tool of radius `r` sweeps along `cuts` and at the XY of every plunge of `job`
/// to `z` or below.
pub fn sweep(fine: &mut Fine, job: &CncJob, cuts: &[((f64, f64), (f64, f64))], r: f64, z: f64) {
    for &(a, b) in cuts {
        fine.capsule(a, b, r, true);
    }
    for m in &job.moves {
        if m.kind == MoveKind::Plunge && m.to.z() <= z + 1e-3 {
            let p = (m.to.x(), m.to.y());
            fine.capsule(p, p, r, true);
        }
    }
}
