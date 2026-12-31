//! The G-code of a CNC job's frame (`specs/0161-cnc-output` criterion 98, adrs CN40): the outline
//! of every cutting move's tool-centre path, a rectangle or its convex hull, traced at the safe
//! height with the spindle off. Never a Z below the safe height, never `M3`, `M4` or an `S`.

use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::fmt::Write as _;

use curvyo_document_core::{Length, Point};
use curvyo_geometry_core::convex_hull;

use crate::job_moves::{CncJob, Move, MoveKind};
use crate::units::FeedMmMin;
use crate::work::WorkPoint;
use machine_formats_core::gcode::{CommentStyle, comment, number};

/// The frame feed in mm/min before the machine's X and Y rates cap it (`specs/0118` criterion 25).
pub const FRAME_FEED_MM_MIN: f64 = 3_000.0;

/// The shape a CNC frame traces (`specs/0118` criterion 23).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrameShape {
    /// The bounding box of every cutting move's tool-centre path (the default).
    #[default]
    Rectangle,
    /// Their convex hull.
    RubberBand,
}

/// What the frame's text names and runs at.
#[derive(Debug, Clone, Copy)]
pub struct FrameHeader<'a> {
    /// The page's name.
    pub page: &'a str,
    /// The safe height above the top of the material.
    pub safe: Length,
    /// The machine's maximum rates of X, Y and Z.
    pub max_rate: [FeedMmMin; 3],
}

/// The points of a circle's quarter angles an arc from `from` passes, in work X and Y.
pub(crate) fn arc_extremes(from: WorkPoint, m: &Move, out: &mut Vec<Point>) {
    let Some(arc) = m.arc else {
        return;
    };
    let (cx, cy) = (arc.centre.x(), arc.centre.y());
    let radius = libm::hypot(m.to.x() - cx, m.to.y() - cy);
    let start = libm::atan2(from.y() - cy, from.x() - cx);
    let end = libm::atan2(m.to.y() - cy, m.to.x() - cx);
    // The counter-clockwise sweep from `low` to `low + sweep`; a closed arc sweeps the circle.
    let (low, high) = if arc.clockwise {
        (end, start)
    } else {
        (start, end)
    };
    let mut sweep = (high - low).rem_euclid(TAU);
    if sweep < 1e-12 {
        sweep = TAU;
    }
    for quarter in [0.0, FRAC_PI_2, PI, 3.0 * FRAC_PI_2] {
        if (quarter - low).rem_euclid(TAU) <= sweep {
            let (sin, cos) = libm::sincos(quarter);
            out.push(Point::new(cx + radius * cos, cy + radius * sin));
        }
    }
}

/// Both ends of every cut and the extremes of its arc, and where each plunge goes down (its
/// start is above it).
fn cutting_points(job: &CncJob) -> Vec<Point> {
    let mut points = Vec::new();
    let mut from: Option<WorkPoint> = None;
    for m in &job.moves {
        if matches!(
            m.kind,
            MoveKind::Cut | MoveKind::Ramp | MoveKind::Plunge | MoveKind::Mark
        ) {
            if let Some(start) =
                from.filter(|_| !matches!(m.kind, MoveKind::Plunge | MoveKind::Mark))
            {
                points.push(Point::new(start.x(), start.y()));
                arc_extremes(start, m, &mut points);
            }
            points.push(Point::new(m.to.x(), m.to.y()));
        }
        from = Some(m.to);
    }
    points
}

fn rectangle(points: &[Point]) -> Vec<Point> {
    let (mut lo, mut hi) = (points[0], points[0]);
    for p in points {
        lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    vec![lo, Point::new(hi.x, lo.y), hi, Point::new(lo.x, hi.y)]
}

/// The outline a frame of `job` traces in work millimetres, counter-clockwise from the point
/// nearest the work zero; the caller closes it. `None` when no move cuts.
#[must_use]
pub fn frame_outline(job: &CncJob, shape: FrameShape) -> Option<Vec<Point>> {
    let points = cutting_points(job);
    if points.is_empty() {
        return None;
    }
    let mut ring = match shape {
        FrameShape::Rectangle => rectangle(&points),
        FrameShape::RubberBand => convex_hull(&points),
    };
    let nearest = ring
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| libm::hypot(a.x, a.y).total_cmp(&libm::hypot(b.x, b.y)))
        .map_or(0, |(i, _)| i);
    ring.rotate_left(nearest);
    Some(ring)
}

/// The frame of `job` as G-code, ASCII with LF line ends: millimetres, absolute, `M5`, a rapid
/// to the safe height, then `G1` moves around the outline and back to its first point at the
/// frame feed; `None` when no move cuts (nothing to frame).
#[must_use]
pub fn write_frame(job: &CncJob, shape: FrameShape, header: &FrameHeader) -> Option<String> {
    let ring = frame_outline(job, shape)?;
    let rate = header.max_rate[0].get().min(header.max_rate[1].get());
    let feed = number(FRAME_FEED_MM_MIN.min(rate).max(1.0).round());
    let mut text = String::with_capacity(32 * ring.len() + 128);
    let shape_name = match shape {
        FrameShape::Rectangle => "Rectangle",
        FrameShape::RubberBand => "Rubber band",
    };
    let _ = writeln!(
        text,
        "{}",
        comment(
            CommentStyle::Parens,
            &format!("Curvyo CNC frame: {}", header.page)
        )
    );
    let _ = writeln!(
        text,
        "{}",
        comment(CommentStyle::Parens, &format!("Shape: {shape_name}"))
    );
    text.push_str("G21 G90 G17\nM5\n");
    let _ = writeln!(text, "G0 Z{}", number(header.safe.as_mm()));
    for p in ring.iter().chain(ring.first()) {
        let _ = writeln!(text, "G1 X{} Y{} F{feed}", number(p.x), number(p.y));
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job_moves::ArcTo;

    fn mv(kind: MoveKind, x: f64, y: f64, z: f64) -> Move {
        Move {
            kind,
            to: WorkPoint::mm(x, y, z),
            feed: None,
            operation: 0,
            pass: 1,
            arc: None,
        }
    }

    #[test]
    fn c98_a_full_circle_arc_reaches_its_four_quarter_points() {
        let from = WorkPoint::mm(10.0, 0.0, -1.0);
        let mut m = mv(MoveKind::Cut, 10.0, 0.0, -1.0);
        m.arc = Some(ArcTo {
            centre: WorkPoint::mm(0.0, 0.0, -1.0),
            clockwise: false,
        });
        let mut out = Vec::new();
        arc_extremes(from, &m, &mut out);
        assert_eq!(out.len(), 4);
        // A quarter from (10, 0) counter-clockwise to (0, 10) passes 0 and 90 degrees only.
        let mut quarter = mv(MoveKind::Cut, 0.0, 10.0, -1.0);
        quarter.arc = m.arc;
        out.clear();
        arc_extremes(from, &quarter, &mut out);
        assert_eq!(out.len(), 2);
        // The same ends clockwise go the long way round: three quarters.
        quarter.arc = Some(ArcTo {
            clockwise: true,
            ..m.arc.unwrap()
        });
        out.clear();
        arc_extremes(from, &quarter, &mut out);
        assert_eq!(out.len(), 4, "0, 90 (its end), 180 and 270 degrees");
    }

    #[test]
    fn c98_rapids_do_not_count_and_nothing_cuts_frames_nothing() {
        let job = CncJob {
            moves: vec![
                mv(MoveKind::Rapid, 50.0, 50.0, 5.0),
                mv(MoveKind::Plunge, 10.0, 20.0, -1.0),
                mv(MoveKind::Cut, 30.0, 20.0, -1.0),
                mv(MoveKind::Rapid, 90.0, 90.0, 5.0),
            ],
            ..CncJob::default()
        };
        let ring = frame_outline(&job, FrameShape::Rectangle).unwrap();
        let corners: Vec<(f64, f64)> = ring.iter().map(|p| (p.x, p.y)).collect();
        assert_eq!(corners[0], (10.0, 20.0), "starts nearest the work zero");
        assert!(
            corners.iter().all(|&(x, y)| x <= 50.0 && y <= 50.0),
            "{corners:?}"
        );
        let rapids = CncJob {
            moves: vec![mv(MoveKind::Rapid, 1.0, 1.0, 5.0)],
            ..CncJob::default()
        };
        assert_eq!(frame_outline(&rapids, FrameShape::RubberBand), None);
    }
}
