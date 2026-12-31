//! The pulled-string tip of one Pencil stroke (`specs/0158-pen-display` slice 3 criteria 2 to 5,
//! ADR 0095 amendment S1).
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use curvyo_document_core::{Length, Point};

/// The tip on a rope of a fixed length: it moves only when the pen pulls the rope taut, along the
/// straight line toward the pen until it is the rope's length from it. Length 0 is no rope: every
/// pen point is a tip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rope {
    length_mm: f64,
    tip: Option<Point>,
}

impl Rope {
    /// A rope of `length` with no tip yet.
    #[must_use]
    pub fn new(length: Length) -> Self {
        Self {
            length_mm: length.as_mm().max(0.0),
            tip: None,
        }
    }

    /// The pen at `pen`: the new tip when it moved (always the first point, and every point of a
    /// rope of length 0), `None` while the rope is slack.
    pub fn pull(&mut self, pen: Point) -> Option<Point> {
        let Some(tip) = self.tip else {
            self.tip = Some(pen);
            return Some(pen);
        };
        if self.length_mm <= 0.0 {
            self.tip = Some(pen);
            return Some(pen);
        }
        let (dx, dy) = (tip.x - pen.x, tip.y - pen.y);
        let distance = libm::hypot(dx, dy);
        if distance <= self.length_mm {
            return None;
        }
        let share = self.length_mm / distance;
        let moved = Point::new(pen.x + dx * share, pen.y + dy * share);
        self.tip = Some(moved);
        Some(moved)
    }

    /// The straight stretch from the tip to the pen's last position at the lift: `Some(pen)` when
    /// the rope is longer than 0 and the two differ.
    #[must_use]
    pub fn catch_up(&self, pen: Point) -> Option<Point> {
        let tip = self.tip?;
        (self.length_mm > 0.0 && libm::hypot(tip.x - pen.x, tip.y - pen.y) > 0.0).then_some(pen)
    }

    /// Puts the tip on `point` (a continued stroke starts on the end node, criterion 15).
    pub fn pin(&mut self, point: Point) {
        self.tip = Some(point);
    }

    /// The tip, once the first point arrived.
    #[must_use]
    pub const fn tip(&self) -> Option<Point> {
        self.tip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tips(rope: &mut Rope, pens: &[Point]) -> Vec<Point> {
        pens.iter().filter_map(|&p| rope.pull(p)).collect()
    }

    #[test]
    fn criterion_2_a_straight_pull_trails_by_the_rope_on_the_line() {
        let mut rope = Rope::new(Length::from_mm(10.0));
        let pens: Vec<Point> = (0..=1000)
            .map(|i| Point::new(f64::from(i) * 0.1, 5.0))
            .collect();
        let moved = tips(&mut rope, &pens);
        assert!(moved.iter().all(|p| (p.y - 5.0).abs() < 1e-12));
        let last = moved[moved.len() - 1];
        assert!((last.x - 90.0).abs() <= 0.01, "{last:?}");
        assert_eq!(
            rope.catch_up(Point::new(100.0, 5.0)),
            Some(Point::new(100.0, 5.0))
        );
    }

    #[test]
    fn criterion_2_a_pen_within_the_rope_never_moves_the_tip() {
        let mut rope = Rope::new(Length::from_mm(8.0));
        let pens: Vec<Point> = (0..200)
            .map(|i| {
                let a = f64::from(i) * 0.3;
                Point::new(3.0 * libm::cos(a), 3.0 * libm::sin(a))
            })
            .collect();
        assert_eq!(tips(&mut rope, &pens).len(), 1, "only the first point");
    }

    #[test]
    fn criterion_1_length_zero_is_every_point() {
        let mut rope = Rope::new(Length::from_mm(0.0));
        let pens = [
            Point::new(0.0, 0.0),
            Point::new(0.0, 0.0),
            Point::new(1.0, 2.0),
        ];
        assert_eq!(tips(&mut rope, &pens), pens);
        assert_eq!(rope.catch_up(Point::new(5.0, 5.0)), None);
    }

    #[test]
    fn criterion_4_jitter_and_a_corner() {
        let mut rope = Rope::new(Length::from_mm(8.0));
        let pens: Vec<Point> = (0..=100)
            .map(|i| Point::new(f64::from(i), if i % 2 == 0 { 1.0 } else { -1.0 }))
            .collect();
        let moved = tips(&mut rope, &pens);
        // The first tip is the first sample, 1 mm off the line by the noise itself; once the
        // pen has run two rope lengths the tips settle (criterion 4 measured from there).
        assert!(
            moved
                .iter()
                .filter(|p| p.x >= 16.0)
                .all(|p| p.y.abs() <= 0.25),
            "{moved:?}"
        );
        assert!(
            moved
                .iter()
                .filter(|p| p.x >= 20.0)
                .all(|p| p.y.abs() <= 0.11)
        );
        // A right angle: the rope rounds it and never lies farther than L from the pen's path.
        let mut rope = Rope::new(Length::from_mm(10.0));
        let mut pens: Vec<Point> = (0..=500)
            .map(|i| Point::new(f64::from(i) * 0.1, 0.0))
            .collect();
        pens.extend((1..=500).map(|i| Point::new(50.0, f64::from(i) * 0.1)));
        let to_path = |p: Point| {
            let a = libm::hypot(p.x - p.x.clamp(0.0, 50.0), p.y);
            let b = libm::hypot(p.x - 50.0, p.y - p.y.clamp(0.0, 50.0));
            a.min(b)
        };
        let moved = tips(&mut rope, &pens);
        assert!(moved.iter().all(|&p| to_path(p) <= 10.0 + 1e-9));
        assert!(
            moved.iter().any(|&p| to_path(p) > 1.0),
            "the corner is rounded"
        );
    }
}
