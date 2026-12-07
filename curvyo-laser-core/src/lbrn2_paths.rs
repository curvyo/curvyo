//! The outline of a `Path` shape or a text's backup outline (criterion 4, `plan.md` R8): the
//! vertices of `VertList` joined by the lines and cubics of `PrimList` into contours.

use curvyo_document_core::Point;
use roxmltree::Node;

use super::shapes::{LbrnContour, LbrnSegment};
use super::xml::{child, number};

/// One vertex with its optional handles (absolute points).
#[derive(Debug, Clone, Copy)]
struct Vertex {
    at: Point,
    /// The handle leaving the vertex (`c0`).
    out: Option<Point>,
    /// The handle entering the vertex (`c1`).
    into: Option<Point>,
}

/// One primitive between two vertex indices.
#[derive(Debug, Clone, Copy)]
struct Prim {
    cubic: bool,
    from: usize,
    to: usize,
}

/// The contours of the `VertList` and `PrimList` children of `node`; `None` when the vertices
/// are missing or unreadable or a primitive names a vertex that does not exist.
pub(super) fn read_contours(node: Node<'_, '_>) -> Option<Vec<LbrnContour>> {
    let vertices = vertices(child(node, "VertList")?.text()?)?;
    if vertices.is_empty() {
        return None;
    }
    let prims = match child(node, "PrimList")
        .and_then(|p| p.text())
        .map(str::trim)
    {
        Some("LineClosed") => (0..vertices.len())
            .map(|i| Prim {
                cubic: false,
                from: i,
                to: (i + 1) % vertices.len(),
            })
            .collect(),
        Some(text) => prims(text, vertices.len())?,
        // Without a list the vertices are one open polyline (Proposal).
        None => (1..vertices.len())
            .map(|i| Prim {
                cubic: false,
                from: i - 1,
                to: i,
            })
            .collect(),
    };
    Some(contours(&vertices, &prims))
}

/// Joins `prims` into contours: a primitive that does not start where the last ended starts a
/// new one; a contour that ends on its first vertex is closed.
fn contours(vertices: &[Vertex], prims: &[Prim]) -> Vec<LbrnContour> {
    let mut out: Vec<LbrnContour> = Vec::new();
    let mut open: Option<(usize, usize)> = None; // (first vertex, last vertex)
    for prim in prims {
        if open.is_none_or(|(_, last)| last != prim.from) {
            close(&mut out, open);
            out.push(LbrnContour {
                start: vertices[prim.from].at,
                segments: Vec::new(),
                closed: false,
            });
            open = Some((prim.from, prim.from));
        }
        let (a, b) = (vertices[prim.from], vertices[prim.to]);
        let segment = if prim.cubic {
            LbrnSegment::Cubic(a.out.unwrap_or(a.at), b.into.unwrap_or(b.at), b.at)
        } else {
            LbrnSegment::Line(b.at)
        };
        if let Some(contour) = out.last_mut() {
            contour.segments.push(segment);
        }
        open = open.map(|(first, _)| (first, prim.to));
    }
    close(&mut out, open);
    out
}

/// Marks the last contour closed when it ended on its first vertex.
fn close(out: &mut [LbrnContour], open: Option<(usize, usize)>) {
    if let (Some(contour), Some((first, last))) = (out.last_mut(), open) {
        contour.closed = first == last && !contour.segments.is_empty();
    }
}

/// The vertices of a `VertList`: `V<x> <y>` and optional `c0x`, `c0y`, `c1x`, `c1y` numbers.
fn vertices(text: &str) -> Option<Vec<Vertex>> {
    let mut out = Vec::new();
    let mut scan = Scan { rest: text.trim() };
    while !scan.rest.is_empty() {
        scan.token("V")?;
        let at = Point::new(scan.number()?, scan.number()?);
        let mut vertex = Vertex {
            at,
            out: None,
            into: None,
        };
        let (mut c0, mut c1) = ([None, None], [None, None]);
        loop {
            let slot = if scan.token("c0x").is_some() {
                &mut c0[0]
            } else if scan.token("c0y").is_some() {
                &mut c0[1]
            } else if scan.token("c1x").is_some() {
                &mut c1[0]
            } else if scan.token("c1y").is_some() {
                &mut c1[1]
            } else {
                break;
            };
            *slot = Some(scan.number()?);
        }
        vertex.out = handle(c0, at);
        vertex.into = handle(c1, at);
        out.push(vertex);
    }
    Some(out)
}

/// A handle from its two optional coordinates; a missing one takes the vertex's.
fn handle([x, y]: [Option<f64>; 2], at: Point) -> Option<Point> {
    (x.is_some() || y.is_some()).then(|| Point::new(x.unwrap_or(at.x), y.unwrap_or(at.y)))
}

/// The primitives of a `PrimList`: `L<i> <j>` and `B<i> <j>`, each index below `count`.
fn prims(text: &str, count: usize) -> Option<Vec<Prim>> {
    let mut out = Vec::new();
    let mut scan = Scan { rest: text };
    while !scan.rest.trim_start().is_empty() {
        scan.rest = scan.rest.trim_start();
        let cubic = if scan.token("B").is_some() {
            true
        } else {
            scan.token("L")?;
            false
        };
        let index = |scan: &mut Scan<'_>| {
            scan.integer()
                .and_then(|i| usize::try_from(i).ok())
                .filter(|i| *i < count)
        };
        let (from, to) = (index(&mut scan)?, index(&mut scan)?);
        out.push(Prim { cubic, from, to });
    }
    Some(out)
}

/// A cursor over list text.
struct Scan<'a> {
    rest: &'a str,
}

impl Scan<'_> {
    /// Takes `word` when the rest starts with it.
    fn token(&mut self, word: &str) -> Option<()> {
        self.rest = self.rest.trim_start().strip_prefix(word)?;
        Some(())
    }

    /// The text of the next number: sign, digits, point and exponent.
    fn take_number(&mut self) -> &str {
        let text = self.rest.trim_start();
        let end = text
            .char_indices()
            .find(|&(i, c)| {
                !(c.is_ascii_digit()
                    || c == '.'
                    || c == 'e'
                    || c == 'E'
                    || ((c == '-' || c == '+')
                        && (i == 0 || matches!(text.as_bytes()[i - 1], b'e' | b'E'))))
            })
            .map_or(text.len(), |(i, _)| i);
        let (number, rest) = text.split_at(end);
        self.rest = rest;
        number
    }

    fn number(&mut self) -> Option<f64> {
        number(self.take_number())
    }

    fn integer(&mut self) -> Option<u64> {
        self.take_number().parse().ok()
    }
}
