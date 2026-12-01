//! The E-stitch (`specs/0160-embroidery` criterion 47, `adrs.md` EM13): a running stitch along one
//! line with an arm out to one side and back at each of its equal intervals, new code on one line
//! (Ink/Stitch's own E-stitch is a satin method between two rails).

use curvyo_inkstitch_core::Mm;
use kurbo::Point;

use crate::operation_settings::StitchSide;
use crate::stations::Measured;

/// The E-stitch of the polyline `line` (page mm): base points at n = max(1, round(L / Spacing))
/// equal intervals, at each the needle out `width` to `side` along the normal (the bisector at a
/// node) and back into the base point, then on to the next. A closed line has n base points, the
/// seam's once, and ends back on its first without a second arm (Proposal). A line with no length
/// gives its points as they are.
#[must_use]
pub(crate) fn e_stitch(line: &[Point], spacing: Mm, width: Mm, side: StitchSide) -> Vec<Point> {
    let line = Measured::new(line);
    if line.points().len() < 2 {
        return line.points().to_vec();
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // invariant: a finite, positive count of intervals far below usize::MAX
    let steps = ((line.length() / spacing.get()).round() as usize).max(1);
    let toward = match side {
        StitchSide::Inside => line.inside(),
        StitchSide::Outside => -line.inside(),
    };
    let arm = width.get() * toward;
    let stations = line.stations(steps);
    let bases = if line.closed() { steps } else { steps + 1 };
    let mut out = Vec::with_capacity(3 * bases + 1);
    for &(at, normal) in &stations[..bases] {
        out.extend([at, at + normal * arm, at]);
    }
    if line.closed() {
        out.push(stations[0].0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mm(v: f64) -> Mm {
        Mm::new(v).unwrap()
    }

    #[test]
    fn a_40_mm_line_gives_17_base_points_with_arms_2_mm_to_the_left() {
        let line = [Point::new(0.0, 0.0), Point::new(40.0, 0.0)];
        let points = e_stitch(&line, mm(2.5), mm(2.0), StitchSide::Inside);
        assert_eq!(points.len(), 51, "criterion 47");
        for k in 0..17 {
            #[allow(clippy::cast_precision_loss)]
            let x = 2.5 * k as f64;
            let (base, arm, back) = (points[3 * k], points[3 * k + 1], points[3 * k + 2]);
            assert!(base.distance(Point::new(x, 0.0)) < 0.1, "base {k}");
            assert!(
                arm.distance(Point::new(x, -2.0)) < 0.1,
                "arm {k} up the page, left"
            );
            assert_eq!(back, base);
        }
        let outside = e_stitch(&line, mm(2.5), mm(2.0), StitchSide::Outside);
        assert!((outside[1].y - 2.0).abs() < 0.1, "right of the line");
    }

    #[test]
    fn inside_points_into_a_closed_line_drawn_either_way() {
        let square = [
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
            Point::new(0.0, 0.0),
        ];
        let reversed: Vec<Point> = square.iter().rev().copied().collect();
        let centre = Point::new(5.0, 5.0);
        for line in [square.to_vec(), reversed] {
            let points = e_stitch(&line, mm(2.5), mm(1.0), StitchSide::Inside);
            assert_eq!(points.len(), 3 * 16 + 1, "16 base points, the seam's once");
            assert_eq!(points[points.len() - 1], points[0], "back on the first");
            for k in 0..16 {
                let (base, arm) = (points[3 * k], points[3 * k + 1]);
                assert!(
                    arm.distance(centre) < base.distance(centre),
                    "arm {k} inward"
                );
            }
        }
    }
}
