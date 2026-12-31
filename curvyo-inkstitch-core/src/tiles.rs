// SPDX-License-Identifier: GPL-3.0-or-later
// Ported from Ink/Stitch `lib/tiles.py` (`Tile`, `_load_paths`, `_load_dimensions`,
// `_load_parallelogram`, `_get_center_and_dimensions`, `_translate_tile`, `_scale_and_rotate`,
// `to_graph`, `_generate_graph`, `_remove_dead_ends`) (https://github.com/inkstitch/inkstitch);
// Copyright (c) 2010 Authors (see git history); changed for Curvyo (see `NOTICE.md`). The tiles
// in `tiles/` are upstream's, under the repository's licence (`NOTICE.md`, `adrs.md` EM23).

//! The meander tiles: the ported tiles' SVG and metadata embedded, each read into its lines and
//! its two shifts, and repeated over an area into a graph of the lines that lie inside it.

use kurbo::{Point, Vec2};

use crate::graph::{Graph, Node};
use crate::polygon::ring_contains;
use crate::tile_svg::read_tile_svg;

/// A ported tile: its id, its upstream name and its SVG (`adrs.md` EM23: hexagon and
/// diamond-square only; N3-11a and the N-, P- and NC- tiles wait for their source).
const TILES: [(&str, &str, &str); 2] = [
    (
        "hexagon",
        "hexagonal lattice",
        include_str!("../tiles/hexagon/tile.svg"),
    ),
    (
        "diamond-square",
        "diamonds and squares",
        include_str!("../tiles/diamond-square/tile.svg"),
    ),
];

/// The ported tiles' metadata, read by the tests against `tile.json`.
#[cfg(test)]
const TILE_JSON: [&str; 2] = [
    include_str!("../tiles/hexagon/tile.json"),
    include_str!("../tiles/diamond-square/tile.json"),
];

/// A meander tile read from its SVG (upstream `Tile`), in the SVG's user units (pixels).
#[derive(Debug, Clone)]
pub struct Tile {
    /// The stored id (`hexagon`).
    pub id: &'static str,
    /// Upstream's name (`hexagonal lattice`).
    pub name: &'static str,
    lines: Vec<(Vec2, Vec2)>,
    shift0: Vec2,
    shift1: Vec2,
}

/// The centre and size of the bounds of `points`.
fn centre_and_size(points: impl Iterator<Item = Point>) -> (Point, f64, f64) {
    let (lo, hi) = points.fold(
        (
            Point::new(f64::MAX, f64::MAX),
            Point::new(f64::MIN, f64::MIN),
        ),
        |(lo, hi), p| {
            (
                Point::new(lo.x.min(p.x), lo.y.min(p.y)),
                Point::new(hi.x.max(p.x), hi.y.max(p.y)),
            )
        },
    );
    (lo.midpoint(hi), hi.x - lo.x, hi.y - lo.y)
}

/// `v` turned by `angle` (upstream `Point.rotate`).
fn rotate(v: Vec2, angle: f64) -> Vec2 {
    let (sin, cos) = libm::sincos(angle);
    Vec2::new(v.x * cos - v.y * sin, v.y * cos + v.x * sin)
}

/// The grid point of `p` (upstream `Point.as_int`: Python's `round`, half to even).
#[allow(clippy::cast_possible_truncation)] // tile coordinates in pixels, far inside i64
fn as_int(p: Vec2) -> Node {
    (p.x.round_ties_even() as i64, p.y.round_ties_even() as i64)
}

impl Tile {
    fn read(id: &'static str, name: &'static str, svg: &str) -> Self {
        let svg = read_tile_svg(svg);
        let (centre, _, _) = centre_and_size(svg.lines.iter().flat_map(|&(a, b)| [a, b]));
        let lines = svg
            .lines
            .iter()
            .map(|&(a, b)| (a - centre, b - centre))
            .collect();
        let (shift0, shift1) = match svg.para {
            Some([a, b, c]) => (b - a, c - b),
            None => (
                Vec2::new(svg.viewport.0, 0.0),
                Vec2::new(0.0, svg.viewport.1),
            ),
        };
        Self {
            id,
            name,
            lines,
            shift0,
            shift1,
        }
    }

    /// The size of one tile cell (the parallelogram's longer side) in pixels at `scale`.
    #[must_use]
    pub fn cell_px(&self, scale: f64) -> f64 {
        self.shift0.hypot().max(self.shift1.hypot()) * scale
    }

    /// The tile's lines centred on (0, 0), in pixels (the Pattern pick's preview, `adrs.md` EM21).
    #[must_use]
    pub fn preview_lines(&self) -> Vec<(Point, Point)> {
        self.lines
            .iter()
            .map(|&(a, b)| (a.to_point(), b.to_point()))
            .collect()
    }

    /// The graph of the tile repeated over the area of `rings` (pixels): every tile line that
    /// lies inside the area, its ends on the integer grid, without dead ends (upstream `to_graph`).
    pub(crate) fn to_graph(&self, rings: &[Vec<Point>], scale: f64, angle: f64) -> Graph {
        let turn = |v: Vec2| rotate(v * scale, angle);
        let (shift0, shift1) = (turn(self.shift0), turn(self.shift1));
        let tile: Vec<(Vec2, Vec2)> = self
            .lines
            .iter()
            .map(|&(a, b)| (turn(a), turn(b)))
            .collect();
        let (centre, width, height) = centre_and_size(rings.iter().flatten().copied());
        let diagonal = Vec2::new(width, height).hypot();
        let shortest = shift0.hypot().min(shift1.hypot());
        let mut graph = Graph::default();
        if shortest <= 0.0 {
            return graph;
        }
        #[allow(clippy::cast_possible_truncation)] // bounded by the area over the tile
        let n = (diagonal / shortest).ceil() as i64;
        let tile_diagonal = (shift0 + shift1).hypot();
        let (x_cutoff, y_cutoff) = (width / 2.0 + tile_diagonal, height / 2.0 + tile_diagonal);
        let edges: Vec<(Point, Point)> = rings
            .iter()
            .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
            .collect();
        let inside = |p: Point| rings.iter().filter(|r| ring_contains(r, p)).count() % 2 == 1;
        for r0 in -n..n {
            for r1 in -n..n {
                #[allow(clippy::cast_precision_loss)] // small repeat counts
                let offset = shift0 * r0 as f64 + shift1 * r1 as f64;
                if offset.x.abs() > x_cutoff || offset.y.abs() > y_cutoff {
                    continue;
                }
                for &(a, b) in &tile {
                    let (a, b) = (
                        as_int(a + offset + centre.to_vec2()),
                        as_int(b + offset + centre.to_vec2()),
                    );
                    #[allow(clippy::cast_precision_loss)] // pixel coordinates
                    let (pa, pb) = (
                        Point::new(a.0 as f64, a.1 as f64),
                        Point::new(b.0 as f64, b.1 as f64),
                    );
                    if contains_segment(&edges, &inside, pa, pb) {
                        graph.add_edge(a, b);
                    }
                }
            }
        }
        graph.remove_dead_ends();
        graph
    }
}

/// Whether the segment `a`-`b` lies inside the area (shapely `contains`): its ends and middle
/// inside and no outline edge crossing it.
#[allow(clippy::many_single_char_names)] // the textbook names of the segment intersection
fn contains_segment(
    edges: &[(Point, Point)],
    inside: &dyn Fn(Point) -> bool,
    a: Point,
    b: Point,
) -> bool {
    if a == b || !inside(a) || !inside(b) || !inside(a.midpoint(b)) {
        return false;
    }
    let (lo, hi) = (
        Point::new(a.x.min(b.x), a.y.min(b.y)),
        Point::new(a.x.max(b.x), a.y.max(b.y)),
    );
    !edges.iter().any(|&(c, d)| {
        if c.x.max(d.x) < lo.x || c.x.min(d.x) > hi.x || c.y.max(d.y) < lo.y || c.y.min(d.y) > hi.y
        {
            return false;
        }
        let r = b - a;
        let s = d - c;
        let denom = r.cross(s);
        if denom == 0.0 {
            return false;
        }
        let t = (c - a).cross(s) / denom;
        let u = (c - a).cross(r) / denom;
        (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)
    })
}

/// Every ported tile, the default (hexagon) first.
#[must_use]
pub fn meander_tiles() -> Vec<Tile> {
    TILES
        .iter()
        .map(|&(id, name, svg)| Tile::read(id, name, svg))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_embedded_tile_reads_with_its_lines_shifts_and_metadata() {
        for (tile, json) in meander_tiles().iter().zip(TILE_JSON) {
            assert!(json.contains(&format!("\"id\": \"{}\"", tile.id)), "{json}");
            assert!(
                json.contains(&format!("\"name\": \"{}\"", tile.name)),
                "{json}"
            );
            assert!(tile.lines.len() >= 12, "{}: {}", tile.id, tile.lines.len());
            assert!(tile.cell_px(1.0) > 20.0, "{}", tile.id);
        }
        let tiles = meander_tiles();
        // hexagon's parallelogram is 22.68 x 26.19 px; diamond-square has none: its viewport.
        assert!((tiles[0].shift0.x - 22.677).abs() < 1e-3 && tiles[0].shift0.y.abs() < 1e-9);
        assert!((tiles[0].shift1.y - 26.185).abs() < 1e-3);
        assert!((tiles[1].shift0.x - 22.677).abs() < 1e-3);
        assert!((tiles[1].shift1.y - 22.677).abs() < 1e-3);
    }
}
