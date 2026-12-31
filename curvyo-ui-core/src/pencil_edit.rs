//! What a Pencil stroke does to the edit target, the plain path selected on purpose
//! (`specs/0158-pen-display` slice 3 criteria 14 to 21; ADR 0095 amendment S4 to S6): where a
//! stroke starts on it, and the resolved growth or stretch edit its lift writes.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

mod redraw;
mod widths;

use curvyo_document_core::{
    AnchorKind, AnchorSnapshot, Length, NewAnchor, PathEnd, PathGrowth, PathSnapshot, Point, Vec2,
    reversed_anchors,
};
use curvyo_geometry_core::{FittedStroke, OutlineTriple, PathMeasure, Tolerance};

pub use redraw::{RedrawPlan, plan_redraw, replaced_stretch};

use crate::anchor_id_minter::AnchorIdMinter;
use widths::{Part, spliced};

/// Handles whose cross product is within this share of their lengths' product are collinear.
const COLLINEAR_SHARE: f64 = 1e-3;

/// A fitted anchor as a new anchor: Asymmetric where both handles are collinear and opposite, so
/// the Node tool keeps the curve smooth there, else Corner.
#[must_use]
pub fn fitted_anchor(id: curvyo_document_core::AnchorId, triple: &OutlineTriple) -> NewAnchor {
    let (point, handle_in, handle_out) = *triple;
    let (la, lb) = (handle_in.length(), handle_out.length());
    let smooth = la > 0.0
        && lb > 0.0
        && (handle_in.x * handle_out.y - handle_in.y * handle_out.x).abs()
            <= COLLINEAR_SHARE * la * lb
        && handle_in.x * handle_out.x + handle_in.y * handle_out.y < 0.0;
    NewAnchor {
        id,
        point,
        handle_in,
        handle_out,
        kind: if smooth {
            AnchorKind::Asymmetric
        } else {
            AnchorKind::Corner
        },
    }
}

/// A stroke that leaves `E` within this angle of the path's own direction there joins smoothly.
pub const SMOOTH_JOIN_DEGREES: f64 = 60.0;
/// The least run of a continuing stroke from `E` before it may close the path (mm).
pub const CLOSE_RUN_MM: f64 = 5.0;
/// The direction of a stroke is read once the pen is this far from where it started (mm).
pub const DIRECTION_RUN_MM: f64 = 1.0;
/// How exactly a point is projected onto the path.
const NEAREST: Tolerance = Tolerance::from_mm(1e-6);
/// A cut this close to a node is the node (`0036` criterion 4), in millimetres.
const AT_NODE_MM: f64 = 0.001;

/// The hit radii of the edit, in document mm at the window's zoom: 16 px around an end node
/// (`0034`), 8 px around the line (`0014`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditReach {
    /// Around an end node.
    pub end: Length,
    /// Around the line.
    pub line: Length,
}

/// A place on the path: the segment, the parameter on it, the point and its arc length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinePoint {
    /// The segment from node `segment` to the next (wrapping on a closed path).
    pub segment: usize,
    /// The parameter on it, 0 exactly at node `segment`.
    pub t: f64,
    /// The point on the curve.
    pub point: Point,
    /// Its arc length from the first node.
    pub arc: Length,
}

/// Where a stroke starts on the target.
#[derive(Debug, Clone, PartialEq)]
pub enum StrokeStart {
    /// Away from it: a new path.
    New,
    /// On an end node of an open target: the stroke continues it there.
    Continue {
        /// Which end.
        end: PathEnd,
        /// The end node `E`.
        node: AnchorSnapshot,
    },
    /// On its line: a redraw, if it also ends on the line.
    OnLine(LinePoint),
}

/// The edit target's triples and the measure of its line.
fn triples(path: &PathSnapshot) -> Vec<OutlineTriple> {
    path.anchors
        .iter()
        .map(|a| (a.point, a.handle_in, a.handle_out))
        .collect()
}

fn distance(a: Point, b: Point) -> f64 {
    libm::hypot(a.x - b.x, a.y - b.y)
}

/// Where a stroke whose first contact point is `first` starts on `path`: the nearer end node of
/// an open path within the end reach (a tie goes to the last), else the line within the line
/// reach, else nowhere.
#[must_use]
pub fn classify_start(path: &PathSnapshot, first: Point, reach: EditReach) -> StrokeStart {
    let n = path.anchors.len();
    if !path.closed && n >= 2 {
        let (head, tail) = (path.anchors[0], path.anchors[n - 1]);
        let (dh, dt) = (distance(head.point, first), distance(tail.point, first));
        let limit = reach.end.as_mm();
        if dt <= limit && dt <= dh {
            return StrokeStart::Continue {
                end: PathEnd::Last,
                node: tail,
            };
        }
        if dh <= limit {
            return StrokeStart::Continue {
                end: PathEnd::First,
                node: head,
            };
        }
    }
    near_line(path, first, reach.line).map_or(StrokeStart::New, StrokeStart::OnLine)
}

/// The point of `path`'s line nearest to `point`, when it is within `reach`.
#[must_use]
pub fn near_line(path: &PathSnapshot, point: Point, reach: Length) -> Option<LinePoint> {
    let count = path.anchors.len();
    let segments = if path.closed {
        count
    } else {
        count.saturating_sub(1)
    };
    let mut best: Option<(usize, f64, f64, Point)> = None;
    for k in 0..segments {
        let (from, to) = (path.anchors[k], path.anchors[(k + 1) % count]);
        let (t, off, on) = curvyo_geometry_core::nearest_point_on_segment(
            from.point,
            from.handle_out,
            to.handle_in,
            to.point,
            point,
            NEAREST,
        );
        if best.is_none_or(|(_, _, nearest, _)| off.as_mm() < nearest) {
            best = Some((k, t, off.as_mm(), on));
        }
    }
    let (segment, t, off, on) = best?;
    if off > reach.as_mm() {
        return None;
    }
    let measure = PathMeasure::new(&triples(path), path.closed);
    // A cut within 0.001 mm of a node is the node.
    let (segment, t, on) = snapped(path, segment, t, on);
    Some(LinePoint {
        segment,
        t,
        point: on,
        arc: measure.nearest(on),
    })
}

/// `(segment, t, point)` moved onto a node when it lies within [`AT_NODE_MM`] of one.
fn snapped(path: &PathSnapshot, segment: usize, t: f64, on: Point) -> (usize, f64, Point) {
    let n = path.anchors.len();
    let (a, b) = (path.anchors[segment], path.anchors[(segment + 1) % n]);
    if distance(a.point, on) <= AT_NODE_MM {
        (segment, 0.0, a.point)
    } else if distance(b.point, on) <= AT_NODE_MM {
        ((segment + 1) % n, 0.0, b.point)
    } else {
        (segment, t, on)
    }
}

/// The direction the path runs out of its end `end` (away from the path), if it has one.
#[must_use]
pub fn end_direction(path: &PathSnapshot, end: PathEnd) -> Option<Vec2> {
    let n = path.anchors.len();
    if n < 2 {
        return None;
    }
    let (node, handle, neighbour) = match end {
        PathEnd::Last => {
            let (e, p) = (path.anchors[n - 1], path.anchors[n - 2]);
            (e, e.handle_in, p.point.translated(p.handle_out))
        }
        PathEnd::First => {
            let (e, p) = (path.anchors[0], path.anchors[1]);
            (e, e.handle_out, p.point.translated(p.handle_in))
        }
    };
    let away = if handle.length() > 0.0 {
        Vec2::new(-handle.x, -handle.y)
    } else {
        neighbour.vector_to(node.point)
    };
    (away.length() > 0.0).then_some(away)
}

/// Whether a stroke leaving `E` along `direction` joins smoothly: within
/// [`SMOOTH_JOIN_DEGREES`] of the path's own direction out of `E`, which is then returned.
#[must_use]
pub fn smooth_join(path: &PathSnapshot, end: PathEnd, direction: Vec2) -> Option<Vec2> {
    let own = end_direction(path, end)?;
    let (lo, ld) = (own.length(), direction.length());
    if ld <= 0.0 {
        return None;
    }
    let cos = (own.x * direction.x + own.y * direction.y) / (lo * ld);
    (cos > libm::cos(SMOOTH_JOIN_DEGREES * (core::f64::consts::PI / 180.0))).then_some(own)
}

/// Whether a continuing stroke from `end` that ends at `last`, `run` mm long, closes the path
/// (criterion 17): `last` within the end reach of the other end, the run at least
/// [`CLOSE_RUN_MM`], and at least 3 nodes after it.
#[must_use]
pub fn closes(path: &PathSnapshot, end: PathEnd, last: Point, run: f64, reach: EditReach) -> bool {
    let n = path.anchors.len();
    let other = match end {
        PathEnd::Last => path.anchors[0],
        PathEnd::First => path.anchors[n - 1],
    };
    !path.closed
        && n >= 2
        && run >= CLOSE_RUN_MM
        && distance(other.point, last) <= reach.end.as_mm()
}

/// What a continuing stroke writes: the growth (its `profile` resolved) and whether it closes.
#[derive(Debug, Clone, PartialEq)]
pub struct ContinuePlan {
    /// The growth for `extend_path` or `close_paths`.
    pub growth: PathGrowth,
    /// Whether the path closes (`close_paths`).
    pub close: bool,
}

/// The growth of `path` at `end` by the fitted stroke (which starts on `E`); `smooth` makes `E`'s
/// open-side handle the fitted one (`E` Asymmetric); `close` moves the stroke's end onto the
/// other end `F`, which keeps its kind and handles. `profiled` says whether the stroke has
/// widths; `shared` writes no profile. `None` when the result would have too few nodes to close.
#[must_use]
pub fn plan_continue(
    path: &PathSnapshot,
    end: PathEnd,
    fitted: &FittedStroke,
    (smooth, close): (bool, bool),
    (profiled, shared): (bool, bool),
    minter: &mut AnchorIdMinter,
) -> Option<ContinuePlan> {
    let n = path.anchors.len();
    let mut drawn: Vec<NewAnchor> = fitted
        .anchors
        .iter()
        .map(|triple| fitted_anchor(minter.mint(), triple))
        .collect();
    let first = drawn.remove(0);
    if close {
        // The stroke's last node and F become one node: F keeps its kind and handles.
        drawn.pop();
        if n + drawn.len() < 3 {
            return None;
        }
    }
    let (e, at) = match end {
        PathEnd::Last => (path.anchors[n - 1], path.anchors[n - 1].id),
        PathEnd::First => (path.anchors[0], path.anchors[0].id),
    };
    let mut replace = Vec::new();
    // A straight first stretch has no handle to give E: E stays as stored.
    if smooth && first.handle_out.length() > 0.0 {
        let joined = match end {
            PathEnd::Last => NewAnchor {
                handle_out: first.handle_out,
                kind: AnchorKind::Asymmetric,
                ..e
            },
            PathEnd::First => NewAnchor {
                handle_in: first.handle_out,
                kind: AnchorKind::Asymmetric,
                ..e
            },
        };
        replace.push(joined);
    }
    let added = match end {
        PathEnd::Last => drawn,
        PathEnd::First => reversed_anchors(&drawn),
    };
    // The result's anchors in stored order, for its arc length.
    let mut kept: Vec<NewAnchor> = path.anchors.clone();
    for joined in &replace {
        if let Some(slot) = kept.iter_mut().find(|a| a.id == joined.id) {
            *slot = *joined;
        }
    }
    let (result, parts) = match end {
        PathEnd::Last => (
            [kept.as_slice(), added.as_slice()].concat(),
            vec![
                Part::Kept(0.0, length_of(&path.anchors, false)),
                Part::New { reversed: false },
            ],
        ),
        PathEnd::First => (
            [added.as_slice(), kept.as_slice()].concat(),
            vec![
                Part::New { reversed: true },
                Part::Kept(0.0, length_of(&path.anchors, false)),
            ],
        ),
    };
    let profile = spliced(
        path,
        &result,
        close,
        &parts,
        fitted,
        (profiled, shared),
        minter,
    );
    let growth = PathGrowth {
        path: path.id,
        end,
        at,
        added,
        absorb: None,
        replace,
        drop: Vec::new(),
        profile,
    };
    Some(ContinuePlan { growth, close })
}

/// The arc length of the target's line.
#[must_use]
pub fn path_length(path: &PathSnapshot) -> f64 {
    length_of(&path.anchors, path.closed)
}

/// Points along the target from `a` forward to `b` (round the seam of a closed path), every
/// 0.25 mm of arc: the stretch a redraw replaces, for its veil.
#[must_use]
pub fn stretch_points(path: &PathSnapshot, a: LinePoint, b: LinePoint) -> Vec<Point> {
    let measure = PathMeasure::new(&triples(path), path.closed);
    let total = measure.length().as_mm();
    let (from, mut to) = (a.arc.as_mm(), b.arc.as_mm());
    if to < from {
        to += total;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = (((to - from) / 0.25).ceil() as usize).max(1);
    (0..=steps)
        .map(|k| {
            #[allow(clippy::cast_precision_loss)]
            let s = from + (to - from) * k as f64 / steps as f64;
            measure
                .at(Length::from_mm(measure.wrapped(Length::from_mm(s)).as_mm()))
                .point
        })
        .collect()
}

/// The arc length of a path's anchors.
pub(crate) fn length_of(anchors: &[NewAnchor], closed: bool) -> f64 {
    let triples: Vec<OutlineTriple> = anchors
        .iter()
        .map(|a| (a.point, a.handle_in, a.handle_out))
        .collect();
    PathMeasure::new(&triples, closed).length().as_mm()
}

#[cfg(test)]
#[path = "pencil_edit_tests.rs"]
mod tests;
