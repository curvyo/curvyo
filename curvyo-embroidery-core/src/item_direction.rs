//! Where and which way a line item is sewn (`specs/0160-embroidery` criteria 106, 107, 109,
//! `adrs.md` EM28, EM30): each outline turned to its set start point and direction, or for an
//! Automatic one under Right to left or Left to right to its rightmost or leftmost point, before
//! its kind sews it. Automatic under the other orders leaves the outline as it is.

use curvyo_document_core::own_entries::{Direction, Entry};
use curvyo_document_core::own_tabs::PathFraction;
use curvyo_document_core::{Point, Vec2};

use crate::item_runs::polyline;
use crate::plan::ItemOutline;

/// The side an Automatic item starts on (criterion 109).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AutoSide {
    /// Where it is drawn (Nearest, Drawing order).
    #[default]
    AsDrawn,
    /// Its rightmost point (Right to left).
    Right,
    /// Its leftmost point (Left to right).
    Left,
}

/// A polyline as an outline of corners.
pub(crate) fn corners(points: &[kurbo::Point], closed: bool) -> ItemOutline {
    ItemOutline {
        anchors: points
            .iter()
            .map(|p| (Point::new(p.x, p.y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed,
    }
}

/// The closed `ring` (ending on its start) starting at arc length `arc` from its start.
pub(crate) fn rotated(ring: &[kurbo::Point], arc: f64) -> Vec<kurbo::Point> {
    let mut walked = 0.0;
    for (k, pair) in ring.windows(2).enumerate() {
        let length = pair[0].distance(pair[1]);
        if walked + length >= arc && length > 0.0 {
            let at = pair[0].lerp(pair[1], (arc - walked) / length);
            let mut out = vec![at];
            out.extend_from_slice(&ring[k + 1..]);
            out.extend_from_slice(&ring[1..=k]);
            if out.last() != Some(&at) {
                out.push(at);
            }
            out.dedup();
            return out;
        }
        walked += length;
    }
    ring.to_vec()
}

/// The arc length of `ring`'s vertex furthest to `side`.
fn side_arc(ring: &[kurbo::Point], side: AutoSide) -> f64 {
    let key = |p: &kurbo::Point| match side {
        AutoSide::Left => -p.x,
        _ => p.x,
    };
    let (mut best, mut best_arc, mut walked) = (f64::NEG_INFINITY, 0.0, 0.0);
    for (k, p) in ring.iter().enumerate() {
        if k > 0 {
            walked += ring[k - 1].distance(*p);
        }
        // Ties: the topmost (smaller Y on the page).
        if key(p) > best + 1e-9 {
            (best, best_arc) = (key(p), walked);
        }
    }
    best_arc
}

/// Where a closed line outline is entered (criterion 107, `ux-notes.md` 23.3): the ring it runs
/// along (page mm, ending on its first point), the arc length along it where the needle enters
/// and whether it runs against the ring.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosedStart {
    /// The flattened outline, as the stitches follow it.
    pub ring: Vec<Point>,
    /// The entry's arc length from the ring's first point in mm.
    pub arc: f64,
    /// Whether it is sewn against the ring's order.
    pub reversed: bool,
}

/// The entry of the closed `outline` under `entry`, or under `side` when it is Automatic, the
/// same point the sewn outline starts at; `None` for an open or empty outline.
#[must_use]
pub fn closed_start(
    outline: &ItemOutline,
    entry: Option<Entry>,
    side: AutoSide,
) -> Option<ClosedStart> {
    if !outline.closed {
        return None;
    }
    let ring = polyline(outline);
    if ring.len() < 2 {
        return None;
    }
    let total: f64 = ring.windows(2).map(|p| p[0].distance(p[1])).sum();
    let arc = match (entry.and_then(|e| e.start), entry) {
        (Some(at), _) => total * f64::from(at.ppb()) / f64::from(PathFraction::WHOLE),
        (None, None) if side != AutoSide::AsDrawn => side_arc(&ring, side),
        (None, _) => 0.0,
    };
    Some(ClosedStart {
        ring: ring.iter().map(|p| Point::new(p.x, p.y)).collect(),
        arc,
        reversed: entry.and_then(|e| e.direction) == Some(Direction::Reversed),
    })
}

/// The flattened points of `outline` in page mm as the stitches follow it, a closed one ending
/// on its first point.
#[must_use]
pub fn outline_points(outline: &ItemOutline) -> Vec<Point> {
    polyline(outline)
        .iter()
        .map(|p| Point::new(p.x, p.y))
        .collect()
}

/// `outline` turned as `entry` says, or under `side` when it is Automatic; `None` when it stays
/// as drawn.
#[must_use]
pub fn directed(
    outline: &ItemOutline,
    entry: Option<Entry>,
    side: AutoSide,
) -> Option<ItemOutline> {
    if entry.is_none() && side == AutoSide::AsDrawn {
        return None;
    }
    let mut points = polyline(outline);
    if points.len() < 2 {
        return None;
    }
    let start = entry.and_then(|e| e.start);
    let direction = entry.and_then(|e| e.direction);
    if outline.closed {
        let total: f64 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
        let arc = match (start, entry) {
            (Some(at), _) => total * f64::from(at.ppb()) / f64::from(PathFraction::WHOLE),
            (None, None) => side_arc(&points, side),
            (None, Some(_)) => 0.0,
        };
        points = rotated(&points, arc);
        if direction == Some(Direction::Reversed) {
            points.reverse();
        }
        return Some(corners(&points, true));
    }
    let reverse = if let Some(d) = direction {
        d == Direction::Reversed
    } else {
        let (first, last) = (points[0], points[points.len() - 1]);
        match side {
            AutoSide::Right => last.x > first.x + 1e-9,
            AutoSide::Left => last.x < first.x - 1e-9,
            AutoSide::AsDrawn => false,
        }
    };
    if !reverse && direction.is_none() && side != AutoSide::AsDrawn {
        return None;
    }
    if reverse {
        points.reverse();
    }
    Some(corners(&points, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[(f64, f64)], closed: bool) -> ItemOutline {
        let p: Vec<kurbo::Point> = points
            .iter()
            .map(|&(x, y)| kurbo::Point::new(x, y))
            .collect();
        corners(&p, closed)
    }

    fn first(o: &ItemOutline) -> (f64, f64) {
        (o.anchors[0].0.x, o.anchors[0].0.y)
    }

    #[test]
    fn reversed_starts_an_open_line_at_its_last_node() {
        let o = line(&[(0.0, 0.0), (100.0, 0.0)], false);
        let entry = Entry::new(None, Some(Direction::Reversed));
        assert_eq!(
            first(&directed(&o, entry, AutoSide::AsDrawn).unwrap()),
            (100.0, 0.0)
        );
        let as_drawn = Entry::new(None, Some(Direction::AsDrawn));
        assert_eq!(
            first(&directed(&o, as_drawn, AutoSide::AsDrawn).unwrap()),
            (0.0, 0.0)
        );
        assert!(directed(&o, None, AutoSide::AsDrawn).is_none(), "Automatic");
        assert_eq!(
            first(&directed(&o, None, AutoSide::Right).unwrap()),
            (100.0, 0.0)
        );
        assert!(
            directed(&o, None, AutoSide::Left).is_none(),
            "already from the left"
        );
    }

    #[test]
    fn a_closed_line_starts_at_its_start_point_and_reverses_round_it() {
        let o = line(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], true);
        // A quarter of 40 mm: the second corner; 3/8: the middle of the second side.
        let entry = Entry::new(PathFraction::new(375_000_000), None);
        let d = directed(&o, entry, AutoSide::AsDrawn).unwrap();
        assert_eq!(first(&d), (10.0, 5.0));
        let ring = polyline(&d);
        assert_eq!(
            ring.last().map(|p| (p.x, p.y)),
            Some((10.0, 5.0)),
            "runs round back"
        );
        let both = Entry::new(PathFraction::new(375_000_000), Some(Direction::Reversed));
        let r = polyline(&directed(&o, both, AutoSide::AsDrawn).unwrap());
        assert_eq!((r[0].x, r[0].y), (10.0, 5.0));
        assert_eq!((r[1].x, r[1].y), (10.0, 0.0), "the other way round");
        let left = directed(&o, None, AutoSide::Left).unwrap();
        assert_eq!(first(&left), (0.0, 0.0), "leftmost, topmost");
    }

    #[test]
    fn a_closed_start_sits_where_directed_begins() {
        let o = line(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], true);
        let entry = Entry::new(PathFraction::new(375_000_000), Some(Direction::Reversed));
        let at = closed_start(&o, entry, AutoSide::AsDrawn).unwrap();
        assert!((at.arc - 15.0).abs() < 1e-9, "{}", at.arc);
        assert!(at.reversed);
        assert_eq!(at.ring.len(), 5, "ends on its first point");
        let right = closed_start(&o, None, AutoSide::Right).unwrap();
        assert!((right.arc - 10.0).abs() < 1e-9 && !right.reversed);
        assert_eq!(closed_start(&o, None, AutoSide::AsDrawn).unwrap().arc, 0.0);
        let open = line(&[(0.0, 0.0), (10.0, 0.0)], false);
        assert!(closed_start(&open, None, AutoSide::AsDrawn).is_none());
    }
}
