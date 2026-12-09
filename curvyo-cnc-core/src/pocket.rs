//! The rings of a Pocket on one item (`specs/0161-cnc-output` criteria 36 and 39, `adrs.md` CN15):
//! the item's area offset inward by the tool radius, then by a further step-over each, per
//! piece from the outside in, a last ring at the radius where a step-over leaves nothing, and
//! which links between rings stay at depth.

use curvyo_document_core::{Length, Point, Tolerance, Vec2};
use curvyo_geometry_core::{
    OffsetError, OffsetJoin, Outline, OutlineTriple, offset, signed_area_mm2,
};

use crate::profile_toolpath::{
    BAND_TOLERANCE_MM, FLATTEN_TOLERANCE_MM, ItemLoops, ItemOutline, OFFSET_TOLERANCE_MM, ToolLoop,
    oriented, polyline, triples,
};

/// A Pocket's rings on one item.
#[derive(Debug, Clone, PartialEq)]
pub struct PocketRings {
    /// The rings in run order, outside in, each closed, starting at its entry node and not
    /// repeating it; ring k + 1 starts at its node nearest ring k's start (Proposal).
    pub rings: Vec<ToolLoop>,
    /// For each ring after the first, whether the link from the ring before stays at depth (a
    /// cutting move inside `clear`); else it is a retract and a rapid.
    pub links: Vec<bool>,
    /// The first rings: the boundary of the region the tool centre may reach without gouging.
    pub clear: Vec<Vec<Point>>,
}

/// One piece of an offset: its outer ring and its holes, as indices into the level's rings.
struct Piece {
    outer: usize,
    holes: Vec<usize>,
}

/// One offset level: its rings flattened (with their triples) and its pieces.
struct Level {
    rings: Vec<(Vec<Point>, Vec<OutlineTriple>)>,
    pieces: Vec<Piece>,
}

/// Whether `p` lies inside the closed polyline `ring` (even-odd).
pub(crate) fn inside_ring(ring: &[Point], at: Point) -> bool {
    let mut inside = false;
    let count = ring.len();
    for i in 0..count {
        let (from, to) = (ring[i], ring[(i + 1) % count]);
        if (from.y > at.y) != (to.y > at.y) {
            let cross = from.x + (at.y - from.y) / (to.y - from.y) * (to.x - from.x);
            if at.x < cross {
                inside = !inside;
            }
        }
    }
    inside
}

/// The level of `operand` offset by `-distance`, `None` when nothing is left.
fn level(operand: &[Outline<'_>], distance: f64) -> Option<Level> {
    let result = match offset(
        operand,
        Length::from_mm(-distance),
        OffsetJoin::Round,
        Tolerance::from_mm(OFFSET_TOLERANCE_MM),
    ) {
        Ok(result) => result,
        Err(OffsetError::Empty | _) => return None,
    };
    let rings: Vec<(Vec<Point>, Vec<OutlineTriple>)> = result
        .outlines()
        .iter()
        .map(|o| {
            let t = triples(o);
            (polyline(&t, true, FLATTEN_TOLERANCE_MM), t)
        })
        .filter(|(p, _)| p.len() > 2)
        .collect();
    let area: Vec<f64> = rings.iter().map(|(p, _)| signed_area_mm2(p)).collect();
    let mut pieces: Vec<Piece> = (0..rings.len())
        .filter(|&i| area[i] > 0.0)
        .map(|outer| Piece {
            outer,
            holes: Vec::new(),
        })
        .collect();
    for hole in (0..rings.len()).filter(|&i| area[i] <= 0.0) {
        let at = rings[hole].0[0];
        let owner = pieces
            .iter_mut()
            .filter(|piece| inside_ring(&rings[piece.outer].0, at))
            .min_by(|a, b| area[a.outer].total_cmp(&area[b.outer]));
        if let Some(piece) = owner {
            piece.holes.push(hole);
        }
    }
    (!pieces.is_empty()).then_some(Level { rings, pieces })
}

/// Whether `p` lies in the region of `piece` of `level`.
fn in_piece(level: &Level, piece: &Piece, p: Point) -> bool {
    inside_ring(&level.rings[piece.outer].0, p)
        && !piece
            .holes
            .iter()
            .any(|&h| inside_ring(&level.rings[h].0, p))
}

/// `ring` rotated to start at its node nearest `near` (the first node when `None`).
fn started(ring: &[Point], near: Option<Point>) -> Vec<Point> {
    let Some(near) = near else {
        return ring.to_vec();
    };
    let start = (0..ring.len())
        .min_by(|&a, &b| {
            let d = |i: usize| ring[i].vector_to(near).length();
            d(a).total_cmp(&d(b))
        })
        .unwrap_or(0);
    ring[start..]
        .iter()
        .chain(&ring[..start])
        .copied()
        .collect()
}

/// Whether the segments `a`-`b` and `c`-`d` cross away from their ends.
fn crosses((a, b): (Point, Point), (c, d): (Point, Point)) -> bool {
    let first = a.vector_to(b);
    let second = c.vector_to(d);
    let denom = first.x * second.y - first.y * second.x;
    if denom.abs() < 1e-12 {
        return false;
    }
    let gap = a.vector_to(c);
    let along_first = (gap.x * second.y - gap.y * second.x) / denom;
    let along_second = (gap.x * first.y - gap.y * first.x) / denom;
    let open = 1e-9..1.0 - 1e-9;
    open.contains(&along_first) && open.contains(&along_second)
}

/// Whether the straight link `a`-`b` lies inside the region bounded by `clear` (even-odd).
pub(crate) fn link_inside(clear: &[Vec<Point>], a: Point, b: Point) -> bool {
    let mid = Point::new(f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y));
    let inside = clear.iter().filter(|r| inside_ring(r, mid)).count() % 2 == 1;
    inside
        && !clear.iter().any(|ring| {
            let n = ring.len();
            (0..n).any(|i| crosses((a, b), (ring[i], ring[(i + 1) % n])))
        })
}

/// The rings and links of a Pocket on `outlines` with a tool of radius `radius_mm` and a
/// step-over of `step_mm` (criterion 36, CN15): Open path for an open outline, Too narrow when
/// the first offset leaves nothing. Ring k lies at `radius + k x step` inside the area (erosions
/// compose, so each level is one offset of the item's own outlines); a piece whose next level is
/// empty gets one last ring at a further radius when the step-over is larger than the radius.
#[must_use]
pub fn pocket_rings(outlines: &[ItemOutline], radius_mm: f64, step_mm: f64) -> ItemLoops {
    if outlines.iter().any(|o| !o.closed) {
        return ItemLoops::OpenPath;
    }
    let anchors = oriented(outlines);
    let operand: Vec<Outline<'_>> = anchors.iter().map(|a| Outline::new(a, true)).collect();
    let mut levels = Vec::new();
    let mut distance = radius_mm;
    while let Some(next) = level(&operand, distance) {
        levels.push(next);
        distance += step_mm;
        if levels.len() > 100_000 {
            break;
        }
    }
    let Some(first) = levels.first() else {
        return ItemLoops::TooNarrow;
    };
    let clear: Vec<Vec<Point>> = first.rings.iter().map(|(p, _)| p.clone()).collect();
    let mut out = Vec::new();
    let roots: Vec<usize> = (0..first.pieces.len()).collect();
    visit(&levels, 0, roots, radius_mm, step_mm, &mut out);
    let links = out
        .windows(2)
        .map(|pair| link_inside(&clear, pair[0].points[0], pair[1].points[0]))
        .collect();
    ItemLoops::Rings(PocketRings {
        rings: out,
        links,
        clear,
    })
}

/// Appends the rings of `pieces` of level `k` and everything inside them, depth first, each next
/// piece the one nearest the last ring's start.
fn visit(
    levels: &[Level],
    k: usize,
    mut pieces: Vec<usize>,
    radius_mm: f64,
    step_mm: f64,
    out: &mut Vec<ToolLoop>,
) {
    let here = &levels[k];
    while !pieces.is_empty() {
        let near = out.last().map(|l: &ToolLoop| l.points[0]);
        let pick = near.map_or(0, |near| {
            (0..pieces.len())
                .min_by(|&a, &b| {
                    let d = |i: usize| {
                        let ring = &here.rings[here.pieces[pieces[i]].outer].0;
                        ring.iter()
                            .map(|p| p.vector_to(near).length())
                            .fold(f64::INFINITY, f64::min)
                    };
                    d(a).total_cmp(&d(b))
                })
                .unwrap_or(0)
        });
        let piece = &here.pieces[pieces.swap_remove(pick)];
        for (index, outer) in
            std::iter::once((piece.outer, true)).chain(piece.holes.iter().map(|&h| (h, false)))
        {
            let near = out.last().map(|l| l.points[0]);
            out.push(ToolLoop {
                points: started(&here.rings[index].0, near),
                outer,
                closed: true,
                lifts: Vec::new(),
            });
        }
        let children: Vec<usize> = levels.get(k + 1).map_or_else(Vec::new, |next| {
            (0..next.pieces.len())
                .filter(|&c| {
                    let at = next.rings[next.pieces[c].outer].0[0];
                    in_piece(here, piece, at)
                })
                .collect()
        });
        if children.is_empty() {
            if step_mm > radius_mm {
                last_ring(here, piece, radius_mm, out);
            }
        } else {
            visit(levels, k + 1, children, radius_mm, step_mm, out);
        }
    }
}

/// The last ring of a piece whose next step-over offset is empty: the piece offset by the
/// radius once more, when anything is left (CN15 "Last step").
fn last_ring(level: &Level, piece: &Piece, radius_mm: f64, out: &mut Vec<ToolLoop>) {
    let own: Vec<&Vec<OutlineTriple>> = std::iter::once(piece.outer)
        .chain(piece.holes.iter().copied())
        .map(|i| &level.rings[i].1)
        .collect();
    let operand: Vec<Outline<'_>> = own.iter().map(|t| Outline::new(t, true)).collect();
    if let Some(last) = self::level(&operand, radius_mm) {
        for p in &last.pieces {
            for (index, outer) in
                std::iter::once((p.outer, true)).chain(p.holes.iter().map(|&h| (h, false)))
            {
                let near = out.last().map(|l| l.points[0]);
                out.push(ToolLoop {
                    points: started(&last.rings[index].0, near),
                    outer,
                    closed: true,
                    lifts: Vec::new(),
                });
            }
        }
    }
}

/// The rings of the area a Pocket's rings clear (`adrs.md` CN20): its first rings grown back by
/// the tool radius, so islands stay out; filled by the even-odd rule.
#[must_use]
pub fn pocket_band(pocket: &PocketRings, radius_mm: f64) -> Vec<Vec<Point>> {
    clear_band(&pocket.clear, radius_mm)
}

/// The rings of the area a tool of radius `radius_mm` sweeps when its centre covers the region
/// bounded by `clear` (even-odd).
#[must_use]
pub fn clear_band(clear: &[Vec<Point>], radius_mm: f64) -> Vec<Vec<Point>> {
    let anchors: Vec<Vec<OutlineTriple>> = clear
        .iter()
        .map(|ring| ring.iter().map(|&p| (p, Vec2::ZERO, Vec2::ZERO)).collect())
        .collect();
    let operand: Vec<Outline<'_>> = anchors.iter().map(|a| Outline::new(a, true)).collect();
    offset(
        &operand,
        Length::from_mm(radius_mm),
        OffsetJoin::Round,
        Tolerance::from_mm(BAND_TOLERANCE_MM / 2.0),
    )
    .map(|result| {
        result
            .outlines()
            .iter()
            .map(|o| polyline(&triples(o), true, BAND_TOLERANCE_MM / 2.0))
            .collect()
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, w: f64) -> ItemOutline {
        let p = [(x, y), (x + w, y), (x + w, y + w), (x, y + w)];
        ItemOutline {
            anchors: p
                .iter()
                .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
                .collect(),
            closed: true,
        }
    }

    fn rings(item: &[ItemOutline], r: f64, s: f64) -> PocketRings {
        match pocket_rings(item, r, s) {
            ItemLoops::Rings(rings) => rings,
            other => panic!("{other:?}"),
        }
    }

    fn width(ring: &ToolLoop) -> f64 {
        let xs = ring.points.iter().map(|p| p.x);
        xs.clone().fold(f64::NEG_INFINITY, f64::max) - xs.fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn c36_the_rings_of_a_20_mm_square_run_outside_in_1_27_mm_apart() {
        let p = rings(&[square(0.0, 0.0, 20.0)], 3.175 / 2.0, 1.27);
        let widths: Vec<f64> = p.rings.iter().map(width).collect();
        assert!((widths[0] - 16.825).abs() < 0.01, "{widths:?}");
        for pair in widths.windows(2) {
            assert!((pair[0] - pair[1] - 2.54).abs() < 0.01, "{widths:?}");
        }
        assert_eq!(p.rings.len(), 7);
        assert!(p.links.iter().all(|&cut| cut), "links stay at depth inside");
    }

    #[test]
    fn c36_a_step_over_above_the_radius_ends_on_a_last_ring() {
        // A 7 mm square, r = 1.5, step 2.7 (90 % of 3 mm): ring 0 is 4 mm wide, the next step
        // leaves nothing, the last ring 1.5 mm further in is 1 mm wide.
        let p = rings(&[square(0.0, 0.0, 7.0)], 1.5, 2.7);
        let widths: Vec<f64> = p.rings.iter().map(width).collect();
        assert_eq!(widths.len(), 2, "{widths:?}");
        assert!((widths[1] - 1.0).abs() < 0.01, "{widths:?}");
    }

    #[test]
    fn c42_the_cleared_area_is_the_square_less_its_unreachable_corners() {
        let p = rings(&[square(0.0, 0.0, 20.0)], 1.5, 1.2);
        let band = pocket_band(&p, 1.5);
        assert_eq!(band.len(), 1);
        let xs = band[0].iter().map(|p| p.x);
        let (lo, hi) = (
            xs.clone().fold(f64::INFINITY, f64::min),
            xs.fold(f64::NEG_INFINITY, f64::max),
        );
        assert!(lo.abs() < 0.01 && (hi - 20.0).abs() < 0.01, "{lo} {hi}");
    }

    #[test]
    fn c36_too_narrow_and_open_paths() {
        assert_eq!(
            pocket_rings(&[square(0.0, 0.0, 2.0)], 1.5875, 1.27),
            ItemLoops::TooNarrow
        );
        let mut open = square(0.0, 0.0, 20.0);
        open.closed = false;
        assert_eq!(pocket_rings(&[open], 1.5, 1.0), ItemLoops::OpenPath);
    }
}
