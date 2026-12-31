//! The rounded or chamfered replacement of corner nodes of an outline
//! (`specs/0172-node-edit-overhaul` criteria 90 to 93, ADR notes N16 to N18).
//!
//! Decisions that count, skip or limit use `+ - * /`, `sqrt` and `libm` only, so native and wasm
//! agree (N22).

use curvyo_document_core::{AnchorKind, Point, Vec2};
use kurbo::{CubicBez, ParamCurve, ParamCurveArclen, ParamCurveDeriv, Point as KurboPoint};

/// A corner whose fitting radius (or distance) is below this is skipped (millimetres).
pub const MIN_FIT_MM: f64 = 0.001;
/// A node that turns by less than this is a straight pass, not a corner (degrees).
const STRAIGHT_PASS_DEGREES: f64 = 0.5;
/// A corner sharper than this interior angle is skipped (degrees).
const MIN_INTERIOR_DEGREES: f64 = 30.0;
/// Tolerance of the comparisons of lengths and angles.
const EPSILON: f64 = 1e-9;
/// Arc length accuracy of the trims, millimetres.
const ARCLEN_MM: f64 = 1e-9;
/// Below this length a vector has no direction.
const NO_DIRECTION_MM: f64 = 1e-12;
/// Above this sweep (degrees) an arc between straight neighbours is two cubics.
const ONE_CUBIC_DEGREES: f64 = 90.0;
/// Tangents closer than this (degrees) do not converge: the blend falls back to the chord.
const PARALLEL_DEGREES: f64 = 0.5;

/// Samples per segment of the self-crossing guard.
const GUARD_SAMPLES: usize = 8;
/// Outlines with more sample points than this skip the self-crossing guard.
const GUARD_MAX_POINTS: usize = 4000;
/// Crossings whose cross products are below this are touches, not crossings.
const GUARD_CROSS_EPS: f64 = 1e-7;
/// How often the guard halves the amount before it skips the outline.
const GUARD_HALVINGS: usize = 6;

/// One node of an outline: point, incoming handle, outgoing handle (relative), kind.
pub type RoundAnchor = (Point, Vec2, Vec2, AnchorKind);

/// One node of the result.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundedNode {
    /// The node's position.
    pub point: Point,
    /// The incoming handle, relative to the node.
    pub handle_in: Vec2,
    /// The outgoing handle, relative to the node.
    pub handle_out: Vec2,
    /// The node kind.
    pub kind: AnchorKind,
    /// The node of the old outline this one continues (a rounded corner's index goes to the trim
    /// point on its leaving neighbour), `None` for a new node.
    pub source: Option<usize>,
}

/// What rounding one outline counted.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RoundingStats {
    /// Corners replaced.
    pub rounded: usize,
    /// Of those, corners whose radius (or distance) had to shrink to fit.
    pub limited: usize,
    /// The smallest reduced radius (or distance) in millimetres, 0 when nothing was limited.
    pub smallest_limited_mm: f64,
    /// Selected corners whose fitting radius is below 0.001 mm.
    pub too_short: usize,
    /// Selected nodes that are no corner to round (not kind Corner, an open end, a straight pass,
    /// sharper than 30 degrees).
    pub not_corners: usize,
}

impl RoundingStats {
    /// Adds the counts of another outline.
    pub fn add(&mut self, other: &RoundingStats) {
        self.rounded += other.rounded;
        self.too_short += other.too_short;
        self.not_corners += other.not_corners;
        if other.limited > 0 {
            self.smallest_limited_mm = if self.limited == 0 {
                other.smallest_limited_mm
            } else {
                self.smallest_limited_mm.min(other.smallest_limited_mm)
            };
            self.limited += other.limited;
        }
    }
}

/// One outline after rounding.
#[derive(Debug, Clone, PartialEq)]
pub struct OutlineRounding {
    /// The new outline in stored order; the old nodes that stay come first in their old order (a
    /// closed outline's first node stays first). Equal to the old outline when nothing rounded.
    pub nodes: Vec<RoundedNode>,
    /// The counts.
    pub stats: RoundingStats,
}

/// A unit vector `(x, y)` pair.
type Dir = (f64, f64);

fn unit(x: f64, y: f64) -> Option<Dir> {
    let length = (x * x + y * y).sqrt();
    (length > NO_DIRECTION_MM).then(|| (x / length, y / length))
}

fn cross(a: Dir, b: Dir) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn dot(a: Dir, b: Dir) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

/// The angle between two unit directions, 0 to 180 degrees.
fn angle_degrees(a: Dir, b: Dir) -> f64 {
    libm::atan2(cross(a, b).abs(), dot(a, b)) * (180.0 / core::f64::consts::PI)
}

fn kurbo_point(point: Point) -> KurboPoint {
    KurboPoint::new(point.x, point.y)
}

fn point_of(point: KurboPoint) -> Point {
    Point::new(point.x, point.y)
}

fn distance(a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    (dx * dx + dy * dy).sqrt()
}

/// A segment of the old outline.
struct Segment {
    start: Point,
    out: Vec2,
    into: Vec2,
    end: Point,
    length: f64,
}

impl Segment {
    fn new(from: &RoundAnchor, to: &RoundAnchor) -> Self {
        let mut segment = Self {
            start: from.0,
            out: from.2,
            into: to.1,
            end: to.0,
            length: 0.0,
        };
        segment.length = if segment.is_straight() {
            distance(segment.start, segment.end)
        } else {
            segment.cubic().arclen(ARCLEN_MM)
        };
        segment
    }

    fn is_straight(&self) -> bool {
        self.out == Vec2::ZERO && self.into == Vec2::ZERO
    }

    fn cubic(&self) -> CubicBez {
        CubicBez::new(
            kurbo_point(self.start),
            kurbo_point(self.start.translated(self.out)),
            kurbo_point(self.end.translated(self.into)),
            kurbo_point(self.end),
        )
    }
}

/// A segment after its ends were trimmed.
#[derive(Clone, Copy)]
struct Piece {
    start: Point,
    out: Vec2,
    into: Vec2,
    end: Point,
    straight: bool,
    /// Set when both ends of the segment were trimmed to one point (two corners at exactly half
    /// the segment): the direction of the segment there, since the piece has none of its own.
    through: Option<Dir>,
}

impl Piece {
    /// Whether the piece shrank to a single point.
    fn is_point(&self) -> bool {
        self.through.is_some()
    }

    /// The direction the piece leaves its start.
    fn leaving(&self) -> Option<Dir> {
        if self.through.is_some() {
            return self.through;
        }
        let chord = self.start.vector_to(self.end);
        unit(self.out.x, self.out.y)
            .or_else(|| {
                unit(-self.into.x + chord.x, -self.into.y + chord.y).filter(|_| !self.straight)
            })
            .or_else(|| unit(chord.x, chord.y))
    }

    /// The direction the piece arrives at its end.
    fn arriving(&self) -> Option<Dir> {
        if self.through.is_some() {
            return self.through;
        }
        let chord = self.start.vector_to(self.end);
        unit(-self.into.x, -self.into.y)
            .or_else(|| unit(chord.x - self.out.x, chord.y - self.out.y).filter(|_| !self.straight))
            .or_else(|| unit(chord.x, chord.y))
    }
}

/// The trim of one segment: arc length cut off its start and its end.
#[derive(Clone, Copy, Default)]
struct Trim {
    start: f64,
    end: f64,
}

fn piece_of(segment: &Segment, trim: Trim) -> Piece {
    if trim.start > 0.0 && trim.end > 0.0 && segment.length - trim.start - trim.end <= EPSILON {
        return point_piece(segment, trim.start.min(segment.length));
    }
    if segment.is_straight() {
        let chord = segment.start.vector_to(segment.end);
        let length = segment.length;
        let start = if trim.start > 0.0 && length > 0.0 {
            segment.start.translated(chord.scaled(trim.start / length))
        } else {
            segment.start
        };
        let end = if trim.end > 0.0 && length > 0.0 {
            segment
                .start
                .translated(chord.scaled((length - trim.end) / length))
        } else {
            segment.end
        };
        return Piece {
            start,
            out: Vec2::ZERO,
            into: Vec2::ZERO,
            end,
            straight: true,
            through: None,
        };
    }
    if trim.start <= 0.0 && trim.end <= 0.0 {
        return Piece {
            start: segment.start,
            out: segment.out,
            into: segment.into,
            end: segment.end,
            straight: false,
            through: None,
        };
    }
    let cubic = segment.cubic();
    let from = if trim.start > 0.0 {
        cubic.inv_arclen(trim.start, ARCLEN_MM).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let to = if trim.end > 0.0 {
        cubic
            .inv_arclen((segment.length - trim.end).max(0.0), ARCLEN_MM)
            .clamp(0.0, 1.0)
    } else {
        1.0
    }
    .max(from);
    let sub = cubic.subsegment(from..to);
    let start = if trim.start > 0.0 {
        point_of(sub.p0)
    } else {
        segment.start
    };
    let end = if trim.end > 0.0 {
        point_of(sub.p3)
    } else {
        segment.end
    };
    Piece {
        start,
        out: start.vector_to(point_of(sub.p1)),
        into: end.vector_to(point_of(sub.p2)),
        end,
        straight: false,
        through: None,
    }
}

/// The piece of a segment whose two trims meet: one point `at` mm from its start.
fn point_piece(segment: &Segment, at: f64) -> Piece {
    let chord = segment.start.vector_to(segment.end);
    let (point, through) = if segment.is_straight() {
        let fraction = if segment.length > 0.0 {
            at / segment.length
        } else {
            0.0
        };
        (
            segment.start.translated(chord.scaled(fraction)),
            unit(chord.x, chord.y),
        )
    } else {
        let cubic = segment.cubic();
        let t = cubic.inv_arclen(at, ARCLEN_MM).clamp(0.0, 1.0);
        let slope = cubic.deriv().eval(t);
        (
            point_of(cubic.eval(t)),
            unit(slope.x, slope.y).or_else(|| unit(chord.x, chord.y)),
        )
    };
    Piece {
        start: point,
        out: Vec2::ZERO,
        into: Vec2::ZERO,
        end: point,
        straight: segment.is_straight(),
        through: Some(through.unwrap_or((1.0, 0.0))),
    }
}

/// A corner that gets replaced.
struct Corner {
    index: usize,
    distance: f64,
}

/// The nodes that replace a corner: handles of the first trim point (outgoing), the middle node
/// when the arc is two cubics, and the handle of the second trim point (incoming).
struct Blend {
    first_out: Vec2,
    middle: Option<(Point, Vec2, Vec2)>,
    second_in: Vec2,
}

/// The arc from `p1` (arriving along `u1`) to `p2` (leaving along `u2`). `two_cubics` splits a
/// circular arc at its midpoint (straight neighbours of a sweep above 90 degrees).
fn blend(p1: Point, u1: Dir, p2: Point, u2: Dir, two_cubics: bool) -> Blend {
    let chord = p1.vector_to(p2);
    let chord_length = (chord.x * chord.x + chord.y * chord.y).sqrt();
    let sweep = angle_degrees(u1, u2);
    let turn = cross(u1, u2);
    let chord_dir = unit(chord.x, chord.y);
    let converges = sweep >= PARALLEL_DEGREES
        && chord_dir
            .is_some_and(|c| dot(c, u1) > 0.0 && dot(c, u2) > 0.0 && cross(u1, c) * turn > 0.0);
    if !converges {
        let arm = chord_length / 3.0;
        return Blend {
            first_out: Vec2::new(u1.0 * arm, u1.1 * arm),
            middle: None,
            second_in: Vec2::new(-u2.0 * arm, -u2.1 * arm),
        };
    }
    let radians = sweep * (core::f64::consts::PI / 180.0);
    let radius = chord_length / (2.0 * libm::sin(radians / 2.0));
    if !two_cubics {
        let arm = 4.0 / 3.0 * libm::tan(radians / 4.0) * radius;
        return Blend {
            first_out: Vec2::new(u1.0 * arm, u1.1 * arm),
            middle: None,
            second_in: Vec2::new(-u2.0 * arm, -u2.1 * arm),
        };
    }
    let side = if turn > 0.0 { 1.0 } else { -1.0 };
    let centre = (p1.x - u1.1 * side * radius, p1.y + u1.0 * side * radius);
    let tangent = unit(u1.0 + u2.0, u1.1 + u2.1).unwrap_or(u1);
    let middle = Point::new(
        centre.0 + tangent.1 * side * radius,
        centre.1 - tangent.0 * side * radius,
    );
    let arm = 4.0 / 3.0 * libm::tan(radians / 8.0) * radius;
    Blend {
        first_out: Vec2::new(u1.0 * arm, u1.1 * arm),
        middle: Some((
            middle,
            Vec2::new(-tangent.0 * arm, -tangent.1 * arm),
            Vec2::new(tangent.0 * arm, tangent.1 * arm),
        )),
        second_in: Vec2::new(-u2.0 * arm, -u2.1 * arm),
    }
}

/// Rounds (or chamfers when `chamfer`) the `selected` corner nodes of one outline. `amount_mm` is
/// the radius, or with `chamfer` the setback along each neighbour. A corner is a selected node of
/// kind Corner that is no open end, turns by at least 0.5 degrees and has an interior angle of at
/// least 30 degrees. Its trim points lie at `d = r / tan(a / 2)` from it along each neighbour
/// (arc length on a curve); `d` is limited to half the shorter neighbouring segment, so two
/// neighbouring corners never cross, and a corner whose limited value is under 0.001 mm is
/// skipped. A closed outline needs three nodes.
#[must_use]
pub fn round_outline(
    anchors: &[RoundAnchor],
    closed: bool,
    selected: &[bool],
    amount_mm: f64,
    chamfer: bool,
) -> OutlineRounding {
    let mut result = round_once(anchors, closed, selected, amount_mm, chamfer);
    if result.stats.rounded == 0
        || crosses_itself(&outline_polyline(
            anchors.iter().map(|a| (a.0, a.1, a.2)),
            closed,
        ))
    {
        return result;
    }
    // The outline was simple, so the result must be: shrink the amount, else skip (counted).
    let mut amount = amount_mm;
    for _ in 0..GUARD_HALVINGS {
        let polyline = outline_polyline(
            result
                .nodes
                .iter()
                .map(|n| (n.point, n.handle_in, n.handle_out)),
            closed,
        );
        if !crosses_itself(&polyline) {
            return result;
        }
        amount /= 2.0;
        let stats = result.stats;
        result = round_once(anchors, closed, selected, amount, chamfer);
        if result.stats.rounded > 0 {
            result.stats.limited = result.stats.rounded;
            result.stats.smallest_limited_mm = if stats.limited > 0 {
                amount.min(stats.smallest_limited_mm)
            } else {
                amount
            };
        }
    }
    let rounded = result.stats.rounded;
    let mut skipped = round_once(
        anchors,
        closed,
        &vec![false; anchors.len()],
        amount_mm,
        chamfer,
    );
    skipped.stats.too_short = rounded;
    skipped
}

/// The outline as a polyline, every segment sampled at a fixed number of points.
fn outline_polyline(
    nodes: impl Iterator<Item = (Point, Vec2, Vec2)> + Clone,
    closed: bool,
) -> Vec<Point> {
    let nodes: Vec<(Point, Vec2, Vec2)> = nodes.collect();
    let count = nodes.len();
    let segments = if closed {
        count
    } else {
        count.saturating_sub(1)
    };
    let mut points = Vec::with_capacity(segments * GUARD_SAMPLES + 1);
    for k in 0..segments {
        let (a, b) = (&nodes[k], &nodes[(k + 1) % count]);
        if a.2 == Vec2::ZERO && b.1 == Vec2::ZERO {
            points.push(a.0);
            continue;
        }
        let (p0, p1) = (a.0, a.0.translated(a.2));
        let (p2, p3) = (b.0.translated(b.1), b.0);
        for step in 0..GUARD_SAMPLES {
            #[allow(clippy::cast_precision_loss)]
            let t = step as f64 / GUARD_SAMPLES as f64;
            let u = 1.0 - t;
            let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            points.push(Point::new(
                w0 * p0.x + w1 * p1.x + w2 * p2.x + w3 * p3.x,
                w0 * p0.y + w1 * p1.y + w2 * p2.y + w3 * p3.y,
            ));
        }
    }
    if !closed && let Some(last) = nodes.last() {
        points.push(last.0);
    }
    points
}

/// Whether two polyline segments that do not touch properly cross. Outlines over
/// `GUARD_MAX_POINTS` points are not checked.
#[allow(clippy::many_single_char_names)]
fn crosses_itself(points: &[Point]) -> bool {
    let n = points.len();
    if !(4..=GUARD_MAX_POINTS).contains(&n) {
        return false;
    }
    let side = |a: Point, b: Point, c: Point| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b) = (points[i], points[(i + 1) % n]);
            let (c, d) = (points[j], points[(j + 1) % n]);
            if side(a, b, c) * side(a, b, d) < -GUARD_CROSS_EPS
                && side(c, d, a) * side(c, d, b) < -GUARD_CROSS_EPS
            {
                return true;
            }
        }
    }
    false
}

fn round_once(
    anchors: &[RoundAnchor],
    closed: bool,
    selected: &[bool],
    amount_mm: f64,
    chamfer: bool,
) -> OutlineRounding {
    let count = anchors.len();
    let segment_count = if closed {
        count
    } else {
        count.saturating_sub(1)
    };
    let segments: Vec<Segment> = (0..segment_count)
        .map(|k| Segment::new(&anchors[k], &anchors[(k + 1) % count]))
        .collect();
    let mut stats = RoundingStats::default();
    let mut corners: Vec<Corner> = Vec::new();
    for index in (0..count).filter(|&k| selected.get(k).copied().unwrap_or(false)) {
        let interior_node = if closed {
            count >= 3
        } else {
            index > 0 && index + 1 < count
        };
        let anchor = &anchors[index];
        let (previous, next) = (
            &anchors[(index + count - 1) % count],
            &anchors[(index + 1) % count],
        );
        let arriving = unit(-anchor.1.x, -anchor.1.y)
            .or_else(|| unit(anchor.0.x - previous.0.x, anchor.0.y - previous.0.y));
        let leaving = unit(anchor.2.x, anchor.2.y)
            .or_else(|| unit(next.0.x - anchor.0.x, next.0.y - anchor.0.y));
        let (true, AnchorKind::Corner, Some(arriving), Some(leaving)) =
            (interior_node, anchor.3, arriving, leaving)
        else {
            stats.not_corners += 1;
            continue;
        };
        let turn = angle_degrees(arriving, leaving);
        let interior = 180.0 - turn;
        if turn < STRAIGHT_PASS_DEGREES - EPSILON || interior < MIN_INTERIOR_DEGREES - EPSILON {
            stats.not_corners += 1;
            continue;
        }
        let tangent = libm::tan((interior / 2.0) * (core::f64::consts::PI / 180.0));
        let (incoming, outgoing) = (
            &segments[(index + segment_count - 1) % segment_count],
            &segments[index % segment_count],
        );
        let room = incoming.length.min(outgoing.length) / 2.0;
        let wanted = if chamfer {
            amount_mm
        } else {
            amount_mm / tangent
        };
        let limited = wanted > room + EPSILON;
        let (distance, fitted) = match (limited, chamfer) {
            (false, _) => (wanted, amount_mm),
            (true, true) => (room, room),
            (true, false) => (room, room * tangent),
        };
        if fitted < MIN_FIT_MM - EPSILON {
            stats.too_short += 1;
            continue;
        }
        if limited {
            stats.smallest_limited_mm = if stats.limited == 0 {
                fitted
            } else {
                stats.smallest_limited_mm.min(fitted)
            };
            stats.limited += 1;
        }
        corners.push(Corner { index, distance });
    }
    if corners.is_empty() {
        return OutlineRounding {
            nodes: anchors
                .iter()
                .enumerate()
                .map(|(k, a)| RoundedNode {
                    point: a.0,
                    handle_in: a.1,
                    handle_out: a.2,
                    kind: a.3,
                    source: Some(k),
                })
                .collect(),
            stats,
        };
    }
    stats.rounded = corners.len();
    let mut trims = vec![Trim::default(); segment_count];
    for corner in &corners {
        trims[corner.index % segment_count].start = corner.distance;
        trims[(corner.index + segment_count - 1) % segment_count].end = corner.distance;
    }
    let pieces: Vec<Piece> = segments
        .iter()
        .zip(&trims)
        .map(|(segment, &trim)| piece_of(segment, trim))
        .collect();
    OutlineRounding {
        nodes: emit(anchors, closed, &corners, &pieces, chamfer),
        stats,
    }
}

/// The nodes that replace one corner.
struct Replacement {
    first: RoundedNode,
    middle: Option<RoundedNode>,
    second: RoundedNode,
}

/// The replacement of the corner at `index`, `None` when it has no two neighbours.
fn replacement(
    anchors: &[RoundAnchor],
    closed: bool,
    pieces: &[Piece],
    index: usize,
    chamfer: bool,
) -> Option<Replacement> {
    let count = anchors.len();
    let segment_count = pieces.len();
    let incoming =
        (closed || index > 0).then(|| &pieces[(index + segment_count - 1) % segment_count]);
    let outgoing = (closed || index + 1 < count).then(|| &pieces[index % segment_count]);
    let (incoming, outgoing) = (incoming?, outgoing?);
    let (p1, p2) = (incoming.end, outgoing.start);
    let (u1, u2) = (
        incoming.arriving().unwrap_or((1.0, 0.0)),
        outgoing.leaving().unwrap_or((1.0, 0.0)),
    );
    let straight = incoming.straight && outgoing.straight;
    let corner_kind = if chamfer {
        AnchorKind::Corner
    } else {
        AnchorKind::Asymmetric
    };
    let (first_out, second_in, middle) = if chamfer {
        (Vec2::ZERO, Vec2::ZERO, None)
    } else {
        let sweep = angle_degrees(u1, u2);
        let arc = blend(
            p1,
            u1,
            p2,
            u2,
            straight && sweep > ONE_CUBIC_DEGREES + EPSILON,
        );
        (arc.first_out, arc.second_in, arc.middle)
    };
    Some(Replacement {
        first: RoundedNode {
            point: p1,
            handle_in: incoming.into,
            handle_out: first_out,
            kind: corner_kind,
            source: None,
        },
        middle: middle.map(|(point, handle_in, handle_out)| RoundedNode {
            point,
            handle_in,
            handle_out,
            kind: AnchorKind::Asymmetric,
            source: None,
        }),
        second: RoundedNode {
            point: p2,
            handle_in: second_in,
            handle_out: outgoing.out,
            kind: corner_kind,
            source: Some(index),
        },
    })
}

/// The new outline: untouched nodes with the handles of their trimmed pieces, and each corner
/// replaced by its trim points (the corner's id goes to the second one). Where two corners trim
/// one segment down to a point, their two trim points there are one node.
fn emit(
    anchors: &[RoundAnchor],
    closed: bool,
    corners: &[Corner],
    pieces: &[Piece],
    chamfer: bool,
) -> Vec<RoundedNode> {
    let count = anchors.len();
    let segment_count = pieces.len();
    let mut replacements: Vec<Option<Replacement>> = (0..count)
        .map(|k| {
            corners
                .iter()
                .any(|c| c.index == k)
                .then(|| replacement(anchors, closed, pieces, k, chamfer))
                .flatten()
        })
        .collect();
    // A corner whose leaving piece is a point and whose next node is a replaced corner takes over
    // that corner's first trim point.
    let mut merged = vec![false; count];
    for k in 0..count {
        let next = (k + 1) % count;
        let Some(piece) = (closed || k + 1 < count).then(|| &pieces[k % segment_count]) else {
            continue;
        };
        if !piece.is_point() || k == next {
            continue;
        }
        let Some(handle_out) = replacements[next].as_ref().map(|r| r.first.handle_out) else {
            continue;
        };
        if let Some(this) = replacements[k].as_mut() {
            this.second.handle_out = handle_out;
            merged[next] = true;
        }
    }
    let mut nodes: Vec<RoundedNode> = Vec::with_capacity(count + corners.len() * 2);
    let mut tail: Vec<RoundedNode> = Vec::new();
    for (index, anchor) in anchors.iter().enumerate() {
        if let Some(Replacement {
            first,
            middle,
            second,
        }) = replacements[index].take()
        {
            let first = (!merged[index]).then_some(first);
            if index == 0 {
                // The first node of a closed outline stays first: its trim points go to the end.
                nodes.push(second);
                tail.extend(first);
                tail.extend(middle);
            } else {
                nodes.extend(first);
                nodes.extend(middle);
                nodes.push(second);
            }
            continue;
        }
        if corners.iter().any(|c| c.index == index) {
            continue;
        }
        let incoming =
            (closed || index > 0).then(|| &pieces[(index + segment_count - 1) % segment_count]);
        let outgoing = (closed || index + 1 < count).then(|| &pieces[index % segment_count]);
        let handle_in = incoming.map_or(anchor.1, |p| p.into);
        let handle_out = outgoing.map_or(anchor.2, |p| p.out);
        let changed = handle_in != anchor.1 || handle_out != anchor.2;
        let kind = if changed && anchor.3 == AnchorKind::Symmetric {
            AnchorKind::Asymmetric
        } else {
            anchor.3
        };
        nodes.push(RoundedNode {
            point: anchor.0,
            handle_in,
            handle_out,
            kind,
            source: Some(index),
        });
    }
    nodes.extend(tail);
    nodes
}

#[cfg(test)]
#[path = "corner_round_tests.rs"]
mod tests;
