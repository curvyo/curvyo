//! The last check of a rebuilt sweep (criterion 7): a mapped ring that crosses itself or another
//! ring is written as the overlay's polyline it was mapped from, which never crosses; the rings are
//! sampled as `outline_refit::crossings` samples them.

use curvyo_document_core::{Point as DocPoint, Vec2 as DocVec};
use kurbo::PathSeg;

use crate::OutlineTriple;
use crate::offset::OffsetAnchor;
use crate::offset_finish::lines_of_mm;
use crate::offset_rebuild::{Rebuilt, fallback_polyline};
use crate::outline_refit::crossings::crossing_nodes;

/// `rebuilt` with every mapped ring that properly crosses a ring replaced by its polyline (counted
/// in its fallback).
pub(super) fn without_crossings(mut rebuilt: Rebuilt) -> Rebuilt {
    loop {
        let rings: Vec<Vec<OffsetAnchor>> = rebuilt.outlines.iter().map(|p| anchors(p)).collect();
        let bad: Vec<usize> = crossing_nodes(&rings, &vec![true; rings.len()])
            .into_iter()
            .map(|(ring, _)| ring)
            .filter(|&ring| rebuilt.mapped[ring])
            .collect();
        if bad.is_empty() {
            return rebuilt;
        }
        let mut bad = bad;
        bad.dedup();
        // Replaced from the back, so the indices before stay valid.
        for &ring in bad.iter().rev() {
            let polyline = fallback_polyline(rebuilt.rings[ring].clone());
            let outlines: Vec<Vec<PathSeg>> =
                polyline.iter().map(|path| lines_of_mm(path)).collect();
            let count = outlines.len();
            rebuilt.outlines.splice(ring..=ring, outlines);
            rebuilt.rings.splice(ring..=ring, polyline);
            rebuilt
                .mapped
                .splice(ring..=ring, std::iter::repeat_n(false, count));
            rebuilt.fallback += count;
        }
    }
}

/// The closed ring of `pieces` as nodes.
fn anchors(pieces: &[PathSeg]) -> Vec<OffsetAnchor> {
    let doc = |p: kurbo::Point| DocPoint::new(p.x, p.y);
    let vec = |v: kurbo::Vec2| DocVec::new(v.x, v.y);
    let mut triples: Vec<OutlineTriple> = Vec::with_capacity(pieces.len());
    for piece in pieces {
        let (start, out, into, end) = match *piece {
            PathSeg::Line(line) => (line.p0, kurbo::Vec2::ZERO, kurbo::Vec2::ZERO, line.p1),
            PathSeg::Quad(q) => {
                let c = q.raise();
                (c.p0, c.p1 - c.p0, c.p2 - c.p3, c.p3)
            }
            PathSeg::Cubic(c) => (c.p0, c.p1 - c.p0, c.p2 - c.p3, c.p3),
        };
        match triples.last_mut() {
            Some(last) => last.2 = vec(out),
            None => triples.push((doc(start), DocVec::ZERO, vec(out))),
        }
        triples.push((doc(end), vec(into), DocVec::ZERO));
    }
    // The ring ends on its start: the last node's handle in moves to the first.
    if triples.len() > 2
        && let Some(end) = triples.pop()
    {
        triples[0].1 = end.1;
    }
    triples
        .into_iter()
        .map(|(point, handle_in, handle_out)| OffsetAnchor {
            point,
            handle_in,
            handle_out,
            smooth: false,
        })
        .collect()
}
