//! One ring's refit: the runs between its corners, each fitted at its own accuracy or kept as its
//! points where a fit would cross.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Length, Point as DocPoint, Vec2 as DocVec};
use kurbo::{Point, Vec2};

use crate::OutlineTriple;
use crate::cubic_fit::{anchors_of, fit_piece_between, strays};
use crate::offset::OffsetAnchor;

/// A turn sharper than this (degrees) over [`CORNER_REACH`] is a corner the fit keeps sharp:
/// nib ends, cusps and the corners of merged shapes.
const CORNER_DEGREES: f64 = 60.0;

/// How far along the ring on each side a corner's turn is measured: the 0.001 mm grid makes the
/// direction of a single short step noise.
const CORNER_REACH: Length = Length::from_mm(0.05);

/// Points of a ring closer than this are one point.
const COINCIDENT: Length = Length::from_mm(1e-6);

/// How often a run whose fit crosses a ring is fitted again at half the accuracy before it keeps
/// its points.
const HALVINGS: u32 = 3;

/// A run of at least this many steps whose fit crosses a ring is cut in two instead.
const SPLIT_POINTS: usize = 8;

/// The handles of a smooth node are opposite within this (radians, 0.1 degree).
const SMOOTH_RADIANS: f64 = 0.1 * std::f64::consts::PI / 180.0;

/// A ring cut at its corners into runs, each fitted on its own.
pub(super) struct RingFit {
    points: Vec<Point>,
    cornered: bool,
    accuracy: f64,
    runs: Vec<Run>,
}

/// The points `from..=end` of the ring (indices taken modulo its length) and their fit.
struct Run {
    from: usize,
    end: usize,
    /// How often the accuracy was halved; above [`HALVINGS`] the run keeps its points.
    halvings: u32,
    /// The run's nodes from its first point to its last, both included.
    anchors: Vec<OutlineTriple>,
}

impl RingFit {
    /// The ring through `source` fitted within `accuracy`, `None` for fewer than three distinct
    /// points.
    pub(super) fn new(source: &[DocPoint], accuracy: f64) -> Option<Self> {
        let points = distinct(source);
        let n = points.len();
        if n < 3 {
            return None;
        }
        let corners = corners(&points);
        let spans: Vec<(usize, usize)> = if corners.is_empty() {
            vec![(0, n)]
        } else {
            let m = corners.len();
            (0..m)
                .map(|k| {
                    let (from, to) = (corners[k], corners[(k + 1) % m]);
                    (from, if to > from { to } else { to + n })
                })
                .collect()
        };
        let mut fit = Self {
            points,
            cornered: !corners.is_empty(),
            accuracy,
            runs: Vec::with_capacity(spans.len()),
        };
        for (from, end) in spans {
            let anchors = fit.fitted(from, end, 0);
            fit.runs.push(Run {
                from,
                end,
                halvings: 0,
                anchors,
            });
        }
        Some(fit)
    }

    /// The run `from..=end` fitted at the accuracy halved `halvings` times, or its points above
    /// [`HALVINGS`].
    fn fitted(&self, from: usize, end: usize, halvings: u32) -> Vec<OutlineTriple> {
        let n = self.points.len();
        let piece: Vec<Point> = (from..=end).map(|i| self.points[i % n]).collect();
        if halvings > HALVINGS {
            return piece
                .iter()
                .map(|p| (DocPoint::new(p.x, p.y), DocVec::ZERO, DocVec::ZERO))
                .collect();
        }
        let accuracy = self.accuracy / f64::from(1_u32 << halvings);
        let seam = (!self.cornered).then(|| self.points[1] - self.points[n - 1]);
        within(&piece, accuracy, (seam, seam))
    }

    /// Makes run `run` follow its points more closely: a long run is cut in two at its middle
    /// point, a short one fitted again at half the accuracy or, after [`HALVINGS`], kept as its
    /// points; false when it already keeps them. Later runs move up by one after a cut.
    pub(super) fn loosen(&mut self, run: usize) -> bool {
        let Run {
            from,
            end,
            halvings,
            ..
        } = self.runs[run];
        if halvings > HALVINGS {
            return false;
        }
        if end - from >= SPLIT_POINTS {
            let mid = from + (end - from) / 2;
            self.cornered = true;
            let (first, second) = (
                self.fitted(from, mid, halvings),
                self.fitted(mid, end, halvings),
            );
            self.runs[run] = Run {
                from,
                end: mid,
                halvings,
                anchors: first,
            };
            self.runs.insert(
                run + 1,
                Run {
                    from: mid,
                    end,
                    halvings,
                    anchors: second,
                },
            );
            return true;
        }
        self.runs[run].anchors = self.fitted(from, end, halvings + 1);
        self.runs[run].halvings = halvings + 1;
        true
    }

    /// The closed ring's nodes and the run each one starts.
    pub(super) fn anchors(&self) -> (Vec<OffsetAnchor>, Vec<usize>) {
        let mut nodes: Vec<(OutlineTriple, bool)> = Vec::new();
        let mut owners = Vec::new();
        let mut pending_in = DocVec::ZERO;
        for (index, run) in self.runs.iter().enumerate() {
            let Some((last, body)) = run.anchors.split_last() else {
                continue;
            };
            for (j, &anchor) in body.iter().enumerate() {
                let mut anchor = anchor;
                if j == 0 {
                    anchor.1 = pending_in;
                }
                nodes.push((anchor, j == 0 && self.cornered));
                owners.push(index);
            }
            pending_in = last.1;
        }
        if let Some(first) = nodes.first_mut() {
            first.0.1 = pending_in;
        }
        let anchors = nodes
            .into_iter()
            .map(|((point, handle_in, handle_out), kink)| OffsetAnchor {
                point,
                handle_in,
                handle_out,
                smooth: !kink && is_smooth(handle_in, handle_out),
            })
            .collect();
        (anchors, owners)
    }
}

/// The nodes of `piece` fitted within `accuracy` of its polyline, its ends leaving along `ends`
/// where given; a fit that strays farther is cut at the middle point, and a piece too short to
/// cut keeps its points.
fn within(
    piece: &[Point],
    accuracy: f64,
    ends: (Option<Vec2>, Option<Vec2>),
) -> Vec<OutlineTriple> {
    let path = fit_piece_between(piece, accuracy, ends.0, ends.1);
    if !strays(&path, piece, accuracy) {
        return anchors_of(&path, false);
    }
    if piece.len() <= SPLIT_POINTS {
        return piece
            .iter()
            .map(|p| (DocPoint::new(p.x, p.y), DocVec::ZERO, DocVec::ZERO))
            .collect();
    }
    let mid = piece.len() / 2;
    let mut nodes = within(&piece[..=mid], accuracy, (ends.0, None));
    let second = within(&piece[mid..], accuracy, (None, ends.1));
    if let (Some(joint), Some(first)) = (nodes.pop(), second.first()) {
        nodes.push((joint.0, joint.1, first.2));
    }
    nodes.extend_from_slice(&second[1..]);
    nodes
}

/// The points as kurbo points, consecutive coincident ones (the closing one included) merged.
fn distinct(source: &[DocPoint]) -> Vec<Point> {
    let mut points: Vec<Point> = Vec::with_capacity(source.len());
    for p in source {
        let p = Point::new(p.x, p.y);
        if points
            .last()
            .is_none_or(|&q| (p - q).hypot() >= COINCIDENT.as_mm())
        {
            points.push(p);
        }
    }
    while points.len() > 1 && (points[0] - points[points.len() - 1]).hypot() < COINCIDENT.as_mm() {
        points.pop();
    }
    points
}

/// The indices of the ring's corners in order: the points whose turn over [`CORNER_REACH`]
/// exceeds [`CORNER_DEGREES`] and is the largest within that reach.
fn corners(points: &[Point]) -> Vec<usize> {
    let n = points.len();
    let reach = CORNER_REACH.as_mm();
    let limit = CORNER_DEGREES * (core::f64::consts::PI / 180.0);
    // The first point at least `reach` away from `i` walking by `step` (1 or n - 1).
    let away = |i: usize, step: usize| {
        let mut j = (i + step) % n;
        for _ in 0..n - 2 {
            if (points[j] - points[i]).hypot() >= reach {
                break;
            }
            j = (j + step) % n;
        }
        j
    };
    let turns: Vec<f64> = (0..n)
        .map(|i| {
            let back = points[i] - points[away(i, n - 1)];
            let ahead = points[away(i, 1)] - points[i];
            libm::atan2(back.cross(ahead), back.dot(ahead)).abs()
        })
        .collect();
    (0..n)
        .filter(|&i| turns[i] > limit && largest_within_reach(points, &turns, i, reach))
        .collect()
}

/// Whether the turn at `i` is the largest of the points within `reach` of it on both sides; a
/// tie goes to the earlier point.
fn largest_within_reach(points: &[Point], turns: &[f64], i: usize, reach: f64) -> bool {
    let n = points.len();
    for (step, ties_lose) in [(n - 1, true), (1, false)] {
        let mut j = (i + step) % n;
        while j != i && (points[j] - points[i]).hypot() < reach {
            let beaten = if ties_lose {
                turns[j] >= turns[i]
            } else {
                turns[j] > turns[i]
            };
            if beaten {
                return false;
            }
            j = (j + step) % n;
        }
    }
    true
}

/// Whether the two handles point in opposite directions within [`SMOOTH_RADIANS`].
fn is_smooth(handle_in: DocVec, handle_out: DocVec) -> bool {
    let (a, b) = (
        kurbo::Vec2::new(handle_in.x, handle_in.y),
        kurbo::Vec2::new(handle_out.x, handle_out.y),
    );
    if a.hypot() == 0.0 || b.hypot() == 0.0 {
        return false;
    }
    libm::atan2(a.cross(b), -a.dot(b)).abs() <= SMOOTH_RADIANS
}
