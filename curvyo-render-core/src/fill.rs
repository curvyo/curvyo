//! Tessellating a closed outline's interior with the non-zero rule
//! (acceptance criterion 14), via `lyon`.
//!
//! `lyon` sweeps a line across the path and keeps every edge that line crosses in a list it walks
//! at each event, so a sweep across the short side of a long path costs about the square of its
//! length: a fill sweeps along the path's longer side (`docs/guides/editor-performance.md`,
//! "Text input", "Typing into a filled text").

use curvyo_document_core::Point;
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, FillVertexConstructor,
    Orientation, VertexBuffers,
};

use crate::color::RgbaColor;
use crate::glyphs::{DrawList, Vertex};
use crate::stroke::triangles_of;

struct WithColor(RgbaColor);

impl FillVertexConstructor<Vertex> for WithColor {
    fn new_vertex(&mut self, vertex: FillVertex) -> Vertex {
        let p = vertex.position();
        Vertex {
            position: Point::new(f64::from(p.x), f64::from(p.y)),
            color: self.0,
        }
    }
}

/// Tessellates `path`'s interior by the non-zero fill rule. Degrades to
/// "nothing drawn" on a malformed path, like the stroke does.
pub(crate) fn fill(path: &Path, color: RgbaColor, tolerance_mm: f64) -> DrawList {
    fill_swept(path, color, tolerance_mm, sweep_for(path))
}

/// The sweep that crosses the fewest edges at once: across a wide path (a line of text) from
/// left to right, else from top to bottom. Both fill the same points; only the triangles differ.
fn sweep_for(path: &Path) -> Orientation {
    let mut points = path.iter().flat_map(|event| [event.from(), event.to()]);
    let Some(first) = points.next() else {
        return Orientation::Vertical;
    };
    let (min, max) = points.fold((first, first), |(min, max), p| (min.min(p), max.max(p)));
    let size = max - min;
    if size.x > size.y {
        Orientation::Horizontal
    } else {
        Orientation::Vertical
    }
}

/// [`fill`] with the sweep given.
fn fill_swept(path: &Path, color: RgbaColor, tolerance_mm: f64, sweep: Orientation) -> DrawList {
    let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
    let mut tessellator = FillTessellator::new();
    #[allow(clippy::cast_possible_truncation)]
    let options = FillOptions::default()
        .with_fill_rule(FillRule::NonZero)
        .with_sweep_orientation(sweep)
        .with_tolerance(tolerance_mm as f32);
    let mut output = BuffersBuilder::new(&mut buffers, WithColor(color));
    if tessellator
        .tessellate_path(path, &options, &mut output)
        .is_err()
    {
        return DrawList::default();
    }
    triangles_of(&buffers)
}

/// Fills closed polygon rings in document space by the even-odd rule: the region between two
/// nested rings is painted once, in one even colour with its real alpha (`specs/0161`
/// `adrs.md` CN12, the tool band between two offsets of an item).
#[must_use]
pub fn fill_rings(rings: &[Vec<Point>], color: RgbaColor) -> DrawList {
    let mut builder = Path::builder();
    for ring in rings.iter().filter(|r| r.len() >= 3) {
        #[allow(clippy::cast_possible_truncation)]
        // invariant: page coordinates are far inside the f32 range
        let at = |p: Point| lyon::math::point(p.x as f32, p.y as f32);
        builder.begin(at(ring[0]));
        for &p in &ring[1..] {
            builder.line_to(at(p));
        }
        builder.end(true);
    }
    let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
    let options = FillOptions::default().with_fill_rule(FillRule::EvenOdd);
    let mut output = BuffersBuilder::new(&mut buffers, WithColor(color));
    if FillTessellator::new()
        .tessellate_path(&builder.build(), &options, &mut output)
        .is_err()
    {
        return DrawList::default();
    }
    triangles_of(&buffers)
}

#[cfg(test)]
mod ring_tests {
    use super::*;

    fn area(list: &DrawList) -> f64 {
        list.triangles
            .chunks(3)
            .map(|t| {
                let (a, b, c) = (t[0].position, t[1].position, t[2].position);
                ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs() / 2.0
            })
            .sum()
    }

    #[test]
    fn two_nested_rings_fill_only_between_them_whatever_their_direction() {
        let square = |s: f64| {
            vec![
                Point::new(-s, -s),
                Point::new(s, -s),
                Point::new(s, s),
                Point::new(-s, s),
            ]
        };
        let color = RgbaColor::opaque(0xC8, 0x10, 0x2E).with_alpha(51);
        let list = fill_rings(&[square(10.0), square(5.0)], color);
        assert!((area(&list) - 300.0).abs() < 1e-3, "{}", area(&list));
        assert!(list.triangles.iter().all(|v| v.color == color));
    }
}

#[cfg(test)]
#[path = "fill_sweep_tests.rs"]
mod sweep_tests;
