//! A uniform grid of the polylines of the current spans of one path, to count the crossings a new
//! span would make (ADR 0110 decision 4).

use kurbo::Point;

/// The most cells per side.
const MAX_SIDE: usize = 1024;

struct Span {
    poly: Vec<Point>,
    bounds: [f64; 4],
    alive: bool,
}

/// The spans of one path in a grid; ids are handed out in order and never reused.
pub(super) struct SpanGrid {
    origin: Point,
    cell: f64,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
    spans: Vec<Span>,
    seen: Vec<u32>,
    tick: u32,
}

fn bounds_of(poly: &[Point]) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in poly {
        b[0] = b[0].min(p.x);
        b[1] = b[1].min(p.y);
        b[2] = b[2].max(p.x);
        b[3] = b[3].max(p.y);
    }
    b
}

fn side(a: Point, b: Point, c: Point) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// Whether the open segments properly cross (touching at an end is no crossing).
fn crosses(a: Point, b: Point, c: Point, d: Point) -> bool {
    let (s1, s2) = (side(a, b, c), side(a, b, d));
    let (s3, s4) = (side(c, d, a), side(c, d, b));
    ((s1 > 0.0 && s2 < 0.0) || (s1 < 0.0 && s2 > 0.0))
        && ((s3 > 0.0 && s4 < 0.0) || (s3 < 0.0 && s4 > 0.0))
}

impl SpanGrid {
    /// A grid over `bounds` (`[min x, min y, max x, max y]`) sized for about `count` spans.
    pub(super) fn new(bounds: [f64; 4], count: usize) -> Self {
        let width = (bounds[2] - bounds[0]).max(0.0);
        let height = (bounds[3] - bounds[1]).max(0.0);
        let extent = width.max(height);
        #[allow(clippy::cast_precision_loss)]
        let wanted = extent / (count.max(1) as f64).sqrt().max(1.0);
        let cell = wanted.max(extent / MAX_SIDE as f64).max(1e-9);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (cols, rows) = ((width / cell) as usize + 1, (height / cell) as usize + 1);
        Self {
            origin: Point::new(bounds[0], bounds[1]),
            cell,
            cols,
            rows,
            cells: vec![Vec::new(); cols * rows],
            spans: Vec::new(),
            seen: Vec::new(),
            tick: 0,
        }
    }

    fn range(&self, b: [f64; 4]) -> (usize, usize, usize, usize) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let clamp = |v: f64, size: usize| -> usize {
            let c = (v / self.cell).floor();
            if c <= 0.0 {
                0
            } else {
                (c as usize).min(size - 1)
            }
        };
        (
            clamp(b[0] - self.origin.x, self.cols),
            clamp(b[1] - self.origin.y, self.rows),
            clamp(b[2] - self.origin.x, self.cols),
            clamp(b[3] - self.origin.y, self.rows),
        )
    }

    /// Adds a span and returns its id.
    pub(super) fn add(&mut self, poly: Vec<Point>) -> u32 {
        let bounds = bounds_of(&poly);
        let id = u32::try_from(self.spans.len()).unwrap_or(u32::MAX);
        let (x0, y0, x1, y1) = self.range(bounds);
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.cells[y * self.cols + x].push(id);
            }
        }
        self.spans.push(Span {
            poly,
            bounds,
            alive: true,
        });
        self.seen.push(0);
        id
    }

    /// Takes a span out; its cells forget it lazily.
    pub(super) fn remove(&mut self, id: u32) {
        if let Some(span) = self.spans.get_mut(id as usize) {
            span.alive = false;
            span.poly = Vec::new();
        }
    }

    /// The polyline of a span.
    pub(super) fn poly(&self, id: u32) -> &[Point] {
        &self.spans[id as usize].poly
    }

    /// How many times `poly` crosses the live spans other than those in `skip`.
    pub(super) fn crossings(&mut self, poly: &[Point], skip: &[u32]) -> usize {
        self.tick = self.tick.wrapping_add(1);
        if self.tick == 0 {
            self.seen.iter_mut().for_each(|s| *s = 0);
            self.tick = 1;
        }
        let bounds = bounds_of(poly);
        let (x0, y0, x1, y1) = self.range(bounds);
        let mut count = 0;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let at = y * self.cols + x;
                let mut k = 0;
                while k < self.cells[at].len() {
                    let id = self.cells[at][k];
                    if !self.spans[id as usize].alive {
                        self.cells[at].swap_remove(k);
                        continue;
                    }
                    k += 1;
                    if self.seen[id as usize] == self.tick || skip.contains(&id) {
                        continue;
                    }
                    self.seen[id as usize] = self.tick;
                    let other = &self.spans[id as usize];
                    if other.bounds[0] > bounds[2]
                        || other.bounds[2] < bounds[0]
                        || other.bounds[1] > bounds[3]
                        || other.bounds[3] < bounds[1]
                    {
                        continue;
                    }
                    for a in poly.windows(2) {
                        for b in other.poly.windows(2) {
                            if crosses(a[0], a[1], b[0], b[1]) {
                                count += 1;
                            }
                        }
                    }
                }
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: (f64, f64), b: (f64, f64)) -> Vec<Point> {
        vec![Point::new(a.0, a.1), Point::new(b.0, b.1)]
    }

    #[test]
    fn counts_proper_crossings_and_forgets_removed_spans() {
        let mut grid = SpanGrid::new([0.0, 0.0, 10.0, 10.0], 4);
        let a = grid.add(line((0.0, 5.0), (10.0, 5.0)));
        let _touching = grid.add(line((5.0, 5.0), (5.0, 10.0)));
        let probe = line((5.0, 0.0), (5.0, 10.0));
        assert_eq!(grid.crossings(&probe, &[]), 1);
        assert_eq!(grid.crossings(&probe, &[a]), 0);
        grid.remove(a);
        assert_eq!(grid.crossings(&probe, &[]), 0);
    }
}
