//! The Zigzag stitch (`specs/0160-embroidery` criterion 37, `adrs.md` EM13): the needle alternates
//! Width / 2 left and right of a line along its normal, at stations of equal arc length.

use curvyo_inkstitch_core::Mm;
use kurbo::Point;

use crate::stations::Measured;

/// The zigzag of the polyline `line` (page mm): n = max(1, round(L / (Spacing / 2))) steps of L / n
/// along it, the needle at each station Width / 2 to the left (first) and right in turn, along the
/// segment's normal or the bisector at a node; the last station at the line's end. A line with no
/// length gives its points as they are.
#[must_use]
pub(crate) fn zigzag_stitch(line: &[Point], width: Mm, spacing: Mm) -> Vec<Point> {
    let line = Measured::new(line);
    if line.points().len() < 2 {
        return line.points().to_vec();
    }
    let half_step = spacing.get() / 2.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a finite, positive count of steps far below usize::MAX
    let steps = ((line.length() / half_step).round() as usize).max(1);
    let half = width.get() / 2.0;
    line.stations(steps)
        .into_iter()
        .enumerate()
        .map(|(k, (at, normal))| {
            let side = if k % 2 == 0 { half } else { -half };
            at + normal * side
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mm(v: f64) -> Mm {
        Mm::new(v).unwrap()
    }

    #[test]
    fn a_40_mm_line_gives_41_points_alternating_1_mm_left_and_right_1_mm_apart() {
        let line = [Point::new(0.0, 0.0), Point::new(40.0, 0.0)];
        let points = zigzag_stitch(&line, mm(2.0), mm(2.0));
        assert_eq!(points.len(), 41, "criterion 37");
        for (k, p) in points.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let x = k as f64;
            assert!((p.x - x).abs() < 0.1, "1 mm apart along the line");
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            assert!((p.y - side).abs() < 0.1, "1 mm left (up) then right");
        }
    }

    #[test]
    fn on_a_curve_every_point_lies_half_the_width_from_the_line() {
        let arc: Vec<Point> = (0..=90)
            .map(|i| {
                let a = f64::from(i) * (std::f64::consts::PI / 180.0);
                Point::new(30.0 * libm::cos(a), 30.0 * libm::sin(a))
            })
            .collect();
        let points = zigzag_stitch(&arc, mm(3.0), mm(2.0));
        assert!(points.len() > 40);
        for p in &points {
            let r = p.to_vec2().hypot();
            assert!(((r - 30.0).abs() - 1.5).abs() < 0.1, "criterion 37: {r}");
        }
    }

    #[test]
    fn a_line_of_no_length_is_its_point() {
        let dot = [Point::new(1.0, 1.0), Point::new(1.0, 1.0)];
        assert_eq!(
            zigzag_stitch(&dot, mm(2.0), mm(2.0)),
            [Point::new(1.0, 1.0)]
        );
    }
}
