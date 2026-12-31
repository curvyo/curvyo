//! The region of a CNC page's stock in work mm (`specs/5mrn-cnc-stock-on-canvas` criteria 4 and
//! 7, `adrs.md` ST6): the object's outline flattened to rings, tested against a tool disc.

use curvyo_document_core::{Point, Tolerance};
use curvyo_geometry_core::flatten_outline;

use crate::checks::EDGE_TOLERANCE_MM;
use crate::profile_toolpath::ItemOutline;

/// The flattening of the stock's outline, in mm (ST6).
const STOCK_FLATTEN_MM: f64 = 0.01;
/// At most this many grid cells along a side of the edge grid.
const MAX_GRID_SIDE: usize = 64;
/// The smallest grid cell, in mm.
const MIN_CELL_MM: f64 = 0.5;

/// One edge of a ring, in work mm.
type Edge = (Point, Point);

/// The stock's outline as closed rings in work mm (X right, Y up from work zero), with its edges
/// in a uniform grid so a move tests only the edges near it.
#[derive(Debug, Clone, PartialEq)]
pub struct StockRegion {
    rings: Vec<Vec<Point>>,
    edges: Vec<Edge>,
    min: Point,
    max: Point,
    cell: f64,
    cols: usize,
    rows: usize,
    /// The edge indexes per cell, row-major.
    cells: Vec<Vec<u32>>,
}

/// The distance from `p` to the segment `a`-`b`.
fn point_segment(p: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    libm::hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy))
}

/// The sign of the turn `a`, `b`, `c`.
fn orient(a: Point, b: Point, c: Point) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// Whether the segments `a`-`b` and `c`-`d` cross or touch.
fn crosses(a: Point, b: Point, c: Point, d: Point) -> bool {
    let (d1, d2) = (orient(c, d, a), orient(c, d, b));
    let (d3, d4) = (orient(a, b, c), orient(a, b, d));
    ((d1 > 0.0) != (d2 > 0.0) || d1 == 0.0 || d2 == 0.0)
        && ((d3 > 0.0) != (d4 > 0.0) || d3 == 0.0 || d4 == 0.0)
        && segment_box_overlap(a, b, c, d)
}

fn segment_box_overlap(a: Point, b: Point, c: Point, d: Point) -> bool {
    a.x.min(b.x) <= c.x.max(d.x)
        && c.x.min(d.x) <= a.x.max(b.x)
        && a.y.min(b.y) <= c.y.max(d.y)
        && c.y.min(d.y) <= a.y.max(b.y)
}

/// The distance between the segments `a`-`b` and `c`-`d` (zero when they cross).
fn segment_segment(a: Point, b: Point, c: Point, d: Point) -> f64 {
    if crosses(a, b, c, d) {
        return 0.0;
    }
    point_segment(a, c, d)
        .min(point_segment(b, c, d))
        .min(point_segment(c, a, b))
        .min(point_segment(d, a, b))
}

impl StockRegion {
    /// The region of `outlines` (page mm, Y down) on a page `page_height_mm` high: each closed
    /// outline flattened at 0.01 mm; `None` when no ring of at least three points remains or an
    /// outline is open.
    #[must_use]
    pub fn from_outlines(outlines: &[ItemOutline], page_height_mm: f64) -> Option<Self> {
        if outlines.iter().any(|o| !o.closed) {
            return None;
        }
        let rings = outlines
            .iter()
            .map(|o| {
                flatten_outline(&o.anchors, true, Tolerance::from_mm(STOCK_FLATTEN_MM))
                    .into_iter()
                    .map(|p| Point::new(p.x, page_height_mm - p.y))
                    .collect()
            })
            .collect();
        Self::from_rings(rings)
    }

    /// The region of `rings` in work mm; `None` when no ring of at least three finite points
    /// remains.
    #[must_use]
    pub fn from_rings(rings: Vec<Vec<Point>>) -> Option<Self> {
        let rings: Vec<Vec<Point>> = rings
            .into_iter()
            .filter(|r| r.len() >= 3 && r.iter().all(|p| p.x.is_finite() && p.y.is_finite()))
            .collect();
        let first = *rings.first()?.first()?;
        let (mut min, mut max) = (first, first);
        let mut edges = Vec::new();
        for ring in &rings {
            for (i, &p) in ring.iter().enumerate() {
                min = Point::new(min.x.min(p.x), min.y.min(p.y));
                max = Point::new(max.x.max(p.x), max.y.max(p.y));
                edges.push((p, ring[(i + 1) % ring.len()]));
            }
        }
        let side = (max.x - min.x).max(max.y - min.y);
        #[allow(clippy::cast_precision_loss)] // a small constant
        let cell = (side / MAX_GRID_SIDE as f64).max(MIN_CELL_MM);
        let (cols, rows) = (
            Self::count(max.x - min.x, cell),
            Self::count(max.y - min.y, cell),
        );
        let mut region = Self {
            rings,
            edges: Vec::new(),
            min,
            max,
            cell,
            cols,
            rows,
            cells: vec![Vec::new(); cols * rows],
        };
        for (index, &(a, b)) in edges.iter().enumerate() {
            let (c0, c1) = region.col_span(a.x.min(b.x), a.x.max(b.x));
            let (r0, r1) = region.row_span(a.y.min(b.y), a.y.max(b.y));
            for row in r0..=r1 {
                for col in c0..=c1 {
                    region.cells[row * cols + col].push(u32::try_from(index).unwrap_or(u32::MAX));
                }
            }
        }
        region.edges = edges;
        Some(region)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // invariant: finite, >= 0
    fn count(mm: f64, cell: f64) -> usize {
        ((mm / cell).floor() as usize + 1).min(MAX_GRID_SIDE + 1)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped to the grid
    fn index(&self, v: f64, lo: f64, n: usize) -> usize {
        (((v - lo) / self.cell).floor().max(0.0) as usize).min(n - 1)
    }

    fn col_span(&self, lo: f64, hi: f64) -> (usize, usize) {
        (
            self.index(lo, self.min.x, self.cols),
            self.index(hi, self.min.x, self.cols),
        )
    }

    fn row_span(&self, lo: f64, hi: f64) -> (usize, usize) {
        (
            self.index(lo, self.min.y, self.rows),
            self.index(hi, self.min.y, self.rows),
        )
    }

    /// The rings in work mm.
    #[must_use]
    pub fn rings(&self) -> &[Vec<Point>] {
        &self.rings
    }

    /// The bounding box in work mm: its front-left and back-right corners.
    #[must_use]
    pub const fn bounds(&self) -> (Point, Point) {
        (self.min, self.max)
    }

    /// Whether `p` lies inside the outline by non-zero winding; one closed outline reads the same
    /// under either fill rule (`specs/5mrn-cnc-stock-on-canvas` criterion 1).
    #[must_use]
    pub fn contains(&self, p: Point) -> bool {
        if p.x < self.min.x || p.x > self.max.x || p.y < self.min.y || p.y > self.max.y {
            return false;
        }
        let mut winding = 0_i32;
        for &(a, b) in &self.edges {
            if a.y <= p.y {
                if b.y > p.y && orient(a, b, p) > 0.0 {
                    winding += 1;
                }
            } else if b.y <= p.y && orient(a, b, p) < 0.0 {
                winding -= 1;
            }
        }
        winding != 0
    }

    /// The edges in the cells a box from `lo` to `hi` touches, each at most once per cell.
    fn edges_near(&self, lo: Point, hi: Point, mut visit: impl FnMut(Edge) -> bool) -> bool {
        if hi.x < self.min.x || lo.x > self.max.x || hi.y < self.min.y || lo.y > self.max.y {
            return false;
        }
        let (c0, c1) = self.col_span(lo.x, hi.x);
        let (r0, r1) = self.row_span(lo.y, hi.y);
        for row in r0..=r1 {
            for col in c0..=c1 {
                for &e in &self.cells[row * self.cols + col] {
                    if visit(self.edges[e as usize]) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Whether the segment `a`-`b` comes closer to the outline than `reach` mm, or crosses it.
    fn near_edge(&self, a: Point, b: Point, reach: f64) -> bool {
        let pad = reach.max(0.0);
        let lo = Point::new(a.x.min(b.x) - pad, a.y.min(b.y) - pad);
        let hi = Point::new(a.x.max(b.x) + pad, a.y.max(b.y) + pad);
        self.edges_near(lo, hi, |(c, d)| {
            let distance = segment_segment(a, b, c, d);
            distance == 0.0 || distance < reach
        })
    }

    /// Whether a tool of radius `r` at work point `p` lies inside the region, within
    /// [`EDGE_TOLERANCE_MM`] (`0161` criterion 127).
    #[must_use]
    pub fn holds_disc(&self, p: Point, r: f64) -> bool {
        self.contains(p) && !self.near_edge(p, p, r - EDGE_TOLERANCE_MM)
    }

    /// Whether a tool of radius `r` swept from `a` to `b` stays inside the region (ST6): `inside_a`
    /// is whether `a` lies inside, as the caller last found it. The move leaves the region when it
    /// starts outside, crosses the outline or comes closer to it than `r` less the tolerance.
    #[must_use]
    pub fn holds_sweep(&self, a: Point, b: Point, r: f64, inside_a: bool) -> bool {
        inside_a && !self.near_edge(a, b, r - EDGE_TOLERANCE_MM)
    }

    /// The label's anchor (criterion 7): the outline vertex nearest the front-left corner of the
    /// bounding box (front = the bed's front, the smallest Y).
    #[must_use]
    pub fn label_anchor(&self) -> Point {
        let corner = self.min;
        self.rings
            .iter()
            .flatten()
            .copied()
            .min_by(|p, q| {
                let d = |v: &Point| libm::hypot(v.x - corner.x, v.y - corner.y);
                d(p).total_cmp(&d(q))
            })
            .unwrap_or(corner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `w` by `h` rectangle from `(x, y)`, turned `degrees` about its front-left corner.
    pub(crate) fn turned_rect(
        x: f64,
        y: f64,
        width: f64,
        length: f64,
        degrees: f64,
    ) -> StockRegion {
        let (sin, cos) = libm::sincos(degrees * (core::f64::consts::PI / 180.0));
        let at = |u: f64, v: f64| Point::new(x + u * cos - v * sin, y + u * sin + v * cos);
        let (w, h) = (width, length);
        StockRegion::from_rings(vec![vec![at(0.0, 0.0), at(w, 0.0), at(w, h), at(0.0, h)]]).unwrap()
    }

    #[test]
    fn c4_a_disc_and_a_sweep_against_a_rotated_outline() {
        let region = turned_rect(100.0, 20.0, 200.0, 100.0, 30.0);
        // The centre of the turned board holds a 3 mm tool.
        let centre = Point::new(
            100.0 + 100.0 * 0.866 - 50.0 * 0.5,
            20.0 + 100.0 * 0.5 + 50.0 * 0.866,
        );
        assert!(region.holds_disc(centre, 1.5));
        // The unturned rectangle's front edge lies outside the turned one.
        assert!(!region.contains(Point::new(110.0, 21.0)));
        // A sweep from the centre past the outline leaves it; a short one does not.
        let far = Point::new(centre.x + 150.0, centre.y);
        assert!(!region.holds_sweep(centre, far, 1.5, true));
        let near = Point::new(centre.x + 5.0, centre.y);
        assert!(region.holds_sweep(centre, near, 1.5, true));
        // A tool running along the outline at its radius stays inside; closer does not.
        let edge_mid = Point::new(100.0 + 100.0 * 0.866, 20.0 + 100.0 * 0.5);
        let inward = Point::new(-0.5, 0.866);
        let at = |d: f64| Point::new(edge_mid.x + inward.x * d, edge_mid.y + inward.y * d);
        assert!(region.holds_disc(at(1.5), 1.5));
        assert!(!region.holds_disc(at(1.0), 1.5));
    }

    #[test]
    fn c7_the_label_anchor_is_the_vertex_nearest_the_boxs_front_left_corner() {
        let square = turned_rect(10.0, 10.0, 50.0, 30.0, 0.0);
        assert_eq!(square.label_anchor(), Point::new(10.0, 10.0));
        // Turned 30 degrees about its front-left corner, that corner is the lowest point but not
        // the leftmost: the box's front-left corner lies left of it, and the nearest vertex to
        // that corner is still the turned front-left corner.
        let turned = turned_rect(100.0, 20.0, 200.0, 100.0, 30.0);
        assert_eq!(turned.label_anchor(), Point::new(100.0, 20.0));
        let (lo, _) = turned.bounds();
        assert!(lo.x < 100.0 && (lo.y - 20.0).abs() < 1e-9);
    }

    #[test]
    fn an_open_outline_or_a_degenerate_ring_is_no_region() {
        let line = ItemOutline {
            anchors: vec![
                (
                    Point::new(0.0, 0.0),
                    curvyo_document_core::Vec2::ZERO,
                    curvyo_document_core::Vec2::ZERO,
                ),
                (
                    Point::new(10.0, 0.0),
                    curvyo_document_core::Vec2::ZERO,
                    curvyo_document_core::Vec2::ZERO,
                ),
            ],
            closed: false,
        };
        assert_eq!(StockRegion::from_outlines(&[line], 100.0), None);
        assert_eq!(
            StockRegion::from_rings(vec![vec![Point::new(0.0, 0.0); 2]]),
            None
        );
    }
}
