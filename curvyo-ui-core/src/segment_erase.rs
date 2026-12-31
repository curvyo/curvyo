//! Which stretches of a touched path one eraser stroke removes in Segment mode
//! (`specs/0158-pen-display` slice 3 criteria 26 to 31; ADR 0095 amendment S8): the path is cut at
//! its crossings with the other visible contours and itself, and every stretch between two cuts
//! that the eraser touched goes.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{NewAnchor, NodeId, ObjectSnapshot, Point};
use curvyo_geometry_core::{CutParameter, Outline, OutlineTriple, cut_parameters_of};

use crate::anchor_id_minter::AnchorIdMinter;
use crate::cut::contour_of;
use crate::cut_pieces::split_contour;

/// The path is flattened at about this step, in millimetres.
const FLATTEN_MM: f64 = 0.05;
/// The most points per segment.
const MAX_POINTS_PER_SEGMENT: usize = 4000;

/// A path Segment mode can cut, flattened, with its cut parameters.
#[derive(Debug, Clone)]
pub struct EraseTarget {
    /// The object.
    pub id: NodeId,
    anchors: Vec<NewAnchor>,
    closed: bool,
    /// `(segment + t, point, arc length)` along the path.
    samples: Vec<(f64, Point, f64)>,
    /// The cuts as `segment + t`, sorted.
    cuts: Vec<f64>,
    raw_cuts: Vec<CutParameter>,
}

/// What an erase does to one target.
#[derive(Debug, Clone, PartialEq)]
pub enum Removal {
    /// Not touched.
    None,
    /// The whole object goes.
    Whole,
    /// The touched stretches go; the rest stays as the pieces.
    Pieces {
        /// Each kept piece as its first and last `segment + t`.
        kept: Vec<(f64, f64)>,
        /// The removed stretches as points, for the hover band.
        removed: Vec<Vec<Point>>,
    },
}

/// A kept piece: its anchors with fresh ids and its arc range on the old path (mm).
#[derive(Debug, Clone, PartialEq)]
pub struct ErasePiece {
    /// The anchors, open.
    pub anchors: Vec<NewAnchor>,
    /// Where it starts and ends on the old path's arc length.
    pub arc: (f64, f64),
}

/// Whether Segment mode cuts `object`: a Bézier path of one outline, or a rectangle, ellipse,
/// polygon or star by its outline (criterion 30).
#[must_use]
pub fn segment_cuttable(object: &ObjectSnapshot) -> bool {
    match object {
        ObjectSnapshot::Path(path) => !path.is_compound() && path.curve_kind.is_bezier(),
        ObjectSnapshot::Primitive(_) => true,
        _ => false,
    }
}

/// The erase target `id` among the visible `objects` (in z-order), cut against every other
/// object `0036` cuts (sorted by id, so order and selection do not matter); `None` when Segment
/// mode cannot cut it.
#[must_use]
pub fn erase_target(objects: &[ObjectSnapshot], id: NodeId) -> Option<EraseTarget> {
    let object = objects.iter().find(|o| o.id() == id)?;
    if !segment_cuttable(object) {
        return None;
    }
    let own = contour_of(object)?;
    let converted = crate::text_convert::texts_as_paths(objects);
    let mut partners: Vec<(NodeId, Vec<OutlineTriple>, bool)> = converted
        .iter()
        .filter(|o| o.id() != id)
        .filter_map(contour_of)
        .map(|c| (c.id, triples(&c.anchors), c.closed))
        .collect();
    // NodeId has no order; its text is stable and unique.
    partners.sort_by_cached_key(|p| format!("{:?}", p.0));
    let target = triples(&own.anchors);
    let outlines: Vec<Outline<'_>> = partners
        .iter()
        .map(|(_, t, closed)| Outline::new(t, *closed))
        .collect();
    let raw_cuts = cut_parameters_of(&Outline::new(&target, own.closed), &outlines);
    #[allow(clippy::cast_precision_loss)]
    let cuts = raw_cuts.iter().map(|c| c.segment as f64 + c.t).collect();
    Some(EraseTarget {
        id,
        samples: flattened(&own.anchors, own.closed),
        anchors: own.anchors,
        closed: own.closed,
        cuts,
        raw_cuts,
    })
}

fn triples(anchors: &[NewAnchor]) -> Vec<OutlineTriple> {
    anchors
        .iter()
        .map(|a| (a.point, a.handle_in, a.handle_out))
        .collect()
}

/// The path's points about every [`FLATTEN_MM`] with their `segment + t` and arc length.
fn flattened(anchors: &[NewAnchor], closed: bool) -> Vec<(f64, Point, f64)> {
    let count = anchors.len();
    let segments = if closed {
        count
    } else {
        count.saturating_sub(1)
    };
    let mut out: Vec<(f64, Point, f64)> = Vec::new();
    let mut arc = 0.0;
    for k in 0..segments {
        let (from, to) = (anchors[k], anchors[(k + 1) % count]);
        let ctrl = [
            from.point,
            from.point.translated(from.handle_out),
            to.point.translated(to.handle_in),
            to.point,
        ];
        let polygon = dist(ctrl[0], ctrl[1]) + dist(ctrl[1], ctrl[2]) + dist(ctrl[2], ctrl[3]);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let steps = ((polygon / FLATTEN_MM).ceil() as usize).clamp(2, MAX_POINTS_PER_SEGMENT);
        for i in usize::from(k > 0)..=steps {
            #[allow(clippy::cast_precision_loss)]
            let t = i as f64 / steps as f64;
            let p = cubic(ctrl, t);
            if let Some(&(_, last, at)) = out.last() {
                arc = at + dist(last, p);
            }
            #[allow(clippy::cast_precision_loss)]
            out.push((k as f64 + t, p, arc));
        }
    }
    out
}

fn dist(a: Point, b: Point) -> f64 {
    libm::hypot(a.x - b.x, a.y - b.y)
}

/// The point at `t` of the segment with control points `c`; a segment with both handles zero is a
/// line with a linear parameter, as the cut kernel and `subdivide_at_parameter` take it.
fn cubic(c: [Point; 4], t: f64) -> Point {
    if c[1] == c[0] && c[2] == c[3] {
        return Point::new(
            c[0].x + (c[3].x - c[0].x) * t,
            c[0].y + (c[3].y - c[0].y) * t,
        );
    }
    let s = 1.0 - t;
    let (w0, w1, w2, w3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
    Point::new(
        w0 * c[0].x + w1 * c[1].x + w2 * c[2].x + w3 * c[3].x,
        w0 * c[0].y + w1 * c[1].y + w2 * c[2].y + w3 * c[3].y,
    )
}

/// The distance from `p` to the polyline `line` (a single point when it has one).
fn to_polyline(line: &[Point], p: Point) -> f64 {
    if line.len() == 1 {
        return dist(line[0], p);
    }
    line.windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 {
                (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            dist(Point::new(a.x + dx * t, a.y + dy * t), p)
        })
        .fold(f64::INFINITY, f64::min)
}

impl EraseTarget {
    /// Marks in `touched` (one flag per point, grown on first use) the points within `reach` mm
    /// of the eraser's `line`.
    pub fn touch(&self, line: &[Point], reach: f64, touched: &mut Vec<bool>) {
        touched.resize(self.samples.len(), false);
        if line.is_empty() {
            return;
        }
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for p in line {
            (x0, x1, y0, y1) = (x0.min(p.x), x1.max(p.x), y0.min(p.y), y1.max(p.y));
        }
        for (flag, &(_, p, _)) in touched.iter_mut().zip(&self.samples) {
            let inside =
                p.x >= x0 - reach && p.x <= x1 + reach && p.y >= y0 - reach && p.y <= y1 + reach;
            if !*flag && inside && to_polyline(line, p) <= reach {
                *flag = true;
            }
        }
    }

    /// How many segments the path has.
    fn segment_count(&self) -> f64 {
        let count = self.anchors.len();
        #[allow(clippy::cast_precision_loss)]
        if self.closed {
            count as f64
        } else {
            (count - 1) as f64
        }
    }

    /// The stretches between cuts as `(from, to)` in `segment + t` (the last of a closed path
    /// running round past the segment count); one whole stretch without cuts (or a closed path
    /// with one).
    fn stretches(&self) -> Vec<(f64, f64)> {
        let n = self.segment_count();
        if self.closed {
            if self.cuts.len() < 2 {
                return vec![(0.0, n)];
            }
            let mut out: Vec<(f64, f64)> = self.cuts.windows(2).map(|w| (w[0], w[1])).collect();
            out.push((self.cuts[self.cuts.len() - 1], self.cuts[0] + n));
            return out;
        }
        let mut bounds = vec![0.0];
        bounds.extend(&self.cuts);
        bounds.push(n);
        bounds.windows(2).map(|w| (w[0], w[1])).collect()
    }

    /// The stretch holding `u`.
    fn stretch_of(stretches: &[(f64, f64)], n: f64, u: f64) -> usize {
        stretches
            .iter()
            .position(|&(a, b)| (u >= a && u < b) || (u + n >= a && u + n < b))
            .unwrap_or(stretches.len() - 1)
    }

    /// What the touched points remove (criteria 26, 27): each stretch between the nearest cuts
    /// that holds a touched point; all of them, or a path without two cuts when closed (or
    /// without one when open), is the whole object.
    #[must_use]
    pub fn removal(&self, touched: &[bool]) -> Removal {
        let stretches = self.stretches();
        let n = self.segment_count();
        let mut gone = vec![false; stretches.len()];
        for (&(u, _, _), &hit) in self.samples.iter().zip(touched) {
            if hit {
                gone[Self::stretch_of(&stretches, n, u)] = true;
            }
        }
        if !gone.contains(&true) {
            return Removal::None;
        }
        if gone.iter().all(|&g| g) {
            return Removal::Whole;
        }
        let mut kept: Vec<(f64, f64)> = Vec::new();
        let mut removed: Vec<Vec<Point>> = Vec::new();
        // Adjoining stretches of one kind are one run; a closed path starts at a kept stretch.
        let len = stretches.len();
        let start = if self.closed {
            (0..len)
                .find(|&i| !gone[i] && gone[(i + len - 1) % len])
                .unwrap_or(0)
        } else {
            0
        };
        let mut k = 0;
        while k < len {
            let i = (start + k) % len;
            let mut j = k;
            while j + 1 < len && gone[(start + j + 1) % len] == gone[i] {
                j += 1;
            }
            let (from, mut to) = (stretches[i].0, stretches[(start + j) % len].1);
            if to < from {
                to += n;
            }
            if gone[i] {
                removed.push(self.points_between(from, to));
            } else {
                kept.push((from, to));
            }
            k = j + 1;
        }
        Removal::Pieces { kept, removed }
    }

    /// The flattened points from `from` to `to` (`segment + t`, round the seam when `to` passes
    /// the segment count).
    fn points_between(&self, from: f64, to: f64) -> Vec<Point> {
        let n = self.segment_count();
        let lap = |u: f64| if u < from { u + n } else { u };
        let mut out: Vec<(f64, Point)> = self
            .samples
            .iter()
            .map(|&(u, p, _)| (lap(u), p))
            .filter(|&(u, _)| u >= from && u <= to)
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.into_iter().map(|(_, p)| p).collect()
    }

    /// The arc length at `u`.
    fn arc_at(&self, u: f64) -> f64 {
        let segments = self.segment_count();
        let total = self.samples.last().map_or(0.0, |s| s.2);
        let (u, extra) = if u > segments {
            (u - segments, total)
        } else {
            (u, 0.0)
        };
        let index = self.samples.partition_point(|s| s.0 < u);
        let arc = match (
            index.checked_sub(1).map(|k| self.samples[k]),
            self.samples.get(index),
        ) {
            (Some(lo), Some(hi)) if hi.0 > lo.0 => {
                lo.2 + (hi.2 - lo.2) * (u - lo.0) / (hi.0 - lo.0)
            }
            (_, Some(hi)) => hi.2,
            (Some(lo), None) => lo.2,
            (None, None) => 0.0,
        };
        arc + extra
    }

    /// The whole line as points, for the band of a whole removal.
    #[must_use]
    pub fn outline_points(&self) -> Vec<Point> {
        self.samples.iter().map(|s| s.1).collect()
    }

    /// The old path's arc length.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.samples.last().map_or(0.0, |s| s.2)
    }

    /// The kept pieces of a [`Removal::Pieces`] with fresh ids, each with its arc range (criterion
    /// 28): cut at the removal boundaries only, so a kept piece is one piece whatever crossings
    /// lie inside it; every end a cut made is a Corner node with a zero handle on its open side.
    #[must_use]
    pub fn pieces(&self, kept: &[(f64, f64)], minter: &mut AnchorIdMinter) -> Vec<ErasePiece> {
        let n = self.segment_count();
        let at = |u: f64| {
            let u = if u >= n { u - n } else { u };
            self.raw_cuts.iter().copied().find(|c| {
                #[allow(clippy::cast_precision_loss)]
                let cu = c.segment as f64 + c.t;
                (cu - u).abs() < 1e-12
            })
        };
        let mut bounds: Vec<CutParameter> = kept
            .iter()
            .flat_map(|&(a, b)| [at(a), at(b)])
            .flatten()
            .collect();
        bounds.sort_by(|a, b| a.segment.cmp(&b.segment).then(a.t.total_cmp(&b.t)));
        bounds.dedup();
        let pieces = split_contour(&self.anchors, self.closed, &bounds, minter);
        pieces
            .into_iter()
            .filter_map(|anchors| {
                let first = anchors.first()?.point;
                let piece = kept.iter().find(|&&(a, _)| {
                    let start = self.point_at(a);
                    dist(start, first) < 1e-6
                })?;
                Some(ErasePiece {
                    anchors,
                    arc: (self.arc_at(piece.0), self.arc_at(piece.1)),
                })
            })
            .collect()
    }

    /// The point at `u` (`segment + t`, past the count round the seam).
    fn point_at(&self, u: f64) -> Point {
        let segments = self.segment_count();
        let u = if u >= segments && self.closed {
            u - segments
        } else {
            u.min(segments)
        };
        let count = self.anchors.len();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let seg = (u.floor() as usize).min(count.saturating_sub(1));
        if !self.closed && seg + 1 >= count {
            return self.anchors[count - 1].point;
        }
        let (from, to) = (self.anchors[seg], self.anchors[(seg + 1) % count]);
        #[allow(clippy::cast_precision_loss)]
        let t = u - seg as f64;
        cubic(
            [
                from.point,
                from.point.translated(from.handle_out),
                to.point.translated(to.handle_in),
                to.point,
            ],
            t,
        )
    }
}

#[cfg(test)]
#[path = "segment_erase_tests.rs"]
mod tests;
