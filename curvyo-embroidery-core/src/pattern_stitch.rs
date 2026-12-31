//! The Pattern stitch (`specs/0160-embroidery` criteria 147, 148, `adrs.md` EM48): a motif
//! repeated end to end along a line, each copy bent with the line, sewn as running stitch.
//! Curvyo's own code: no Ink/Stitch function does this.

use curvyo_inkstitch_core::{Mm, RUNNING_TOLERANCE, running_stitch};
use kurbo::{Point, Vec2};

use crate::operation_settings::EmbroiderySettings;

/// The shortest motif or line that is bent; anything shorter sews as running stitch.
const MIN_MM: f64 = 1e-6;

/// A polyline with its arc lengths, answering where a distance along it lies and which way its
/// left points there.
struct Arc<'a> {
    points: &'a [Point],
    lengths: Vec<f64>,
}

impl<'a> Arc<'a> {
    fn new(points: &'a [Point]) -> Self {
        let mut lengths = vec![0.0];
        for w in points.windows(2) {
            let last = lengths.last().copied().unwrap_or(0.0);
            lengths.push(last + w[0].distance(w[1]));
        }
        Self { points, lengths }
    }

    fn length(&self) -> f64 {
        self.lengths.last().copied().unwrap_or(0.0)
    }

    #[allow(clippy::many_single_char_names)] // the textbook names of a point along a line
    /// The point at `s` along the line (clamped to its ends) and the unit normal to its left
    /// there (Y down: the left of east is up).
    fn at(&self, s: f64) -> (Point, Vec2) {
        let s = s.clamp(0.0, self.length());
        let i = self
            .lengths
            .partition_point(|&l| l <= s)
            .clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let span = self.lengths[i] - self.lengths[i - 1];
        let t = if span > 0.0 {
            (s - self.lengths[i - 1]) / span
        } else {
            0.0
        };
        let d = (b - a).normalize();
        (a.lerp(b, t), Vec2::new(d.y, -d.x))
    }
}

/// The bent copies of `motif` along `line` (criterion 147): n = max(1, round(L / Repeat length))
/// copies end to end, each stretched to L / n along the line and to Width across it; each motif
/// point goes to the line point at its arc length plus its offset along that point's normal.
/// Consecutive copies meet where the motif's ends lie on its baseline (criterion 148).
#[must_use]
#[allow(clippy::many_single_char_names)] // a point, its offset and the frame's axes
pub fn bent_motif(line: &[Point], motif: &[Point], s: EmbroiderySettings) -> Vec<Point> {
    let (Some(&first), Some(&last)) = (motif.first(), motif.last()) else {
        return line.to_vec();
    };
    let base = last - first;
    let motif_length = base.hypot();
    let arc = Arc::new(line);
    let length = arc.length();
    if motif_length < MIN_MM || length < MIN_MM || line.len() < 2 {
        return line.to_vec();
    }
    let u = base / motif_length;
    let left = Vec2::new(u.y, -u.x);
    let repeat = s
        .repeat_length()
        .map_or(motif_length.clamp(1.0, 50.0), Mm::get);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a line's copies
    let n = ((length / repeat).round() as usize).max(1);
    #[allow(clippy::cast_precision_loss)] // a line's copies
    let copy = length / n as f64;
    let along = copy / motif_length;
    let across = s.width_factor();
    let mut out: Vec<Point> = Vec::with_capacity(n * motif.len());
    for k in 0..n {
        #[allow(clippy::cast_precision_loss)] // a line's copies
        let start = k as f64 * copy;
        for &p in motif {
            let d = p - first;
            let (on, normal) = arc.at(start + d.dot(u) * along);
            let q = on + normal * (d.dot(left) * across);
            if out.last().is_none_or(|l| l.distance(q) > 1e-9) {
                out.push(q);
            }
        }
    }
    out
}

/// A Pattern stitch's run of `line`: the bent motif as running stitch at the Stitch length, or
/// the line itself as running stitch without a motif (criterion 147).
#[must_use]
pub fn pattern_stitch(
    line: &[Point],
    motif: Option<&[Point]>,
    s: EmbroiderySettings,
) -> Vec<Point> {
    let path = motif.map_or_else(|| line.to_vec(), |m| bent_motif(line, m, s));
    running_stitch(&path, s.stitch_length(), RUNNING_TOLERANCE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v_motif() -> Vec<Point> {
        vec![
            Point::new(0.0, 0.0),
            Point::new(2.0, -2.0),
            Point::new(4.0, 0.0),
        ]
    }

    fn near_polyline(p: Point, line: &[Point]) -> f64 {
        line.windows(2)
            .map(|w| {
                let ab = w[1] - w[0];
                let t = ((p - w[0]).dot(ab) / ab.hypot2()).clamp(0.0, 1.0);
                p.distance(w[0] + ab * t)
            })
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_v_motif_on_a_40_mm_line_gives_ten_vs() {
        let line = [Point::new(0.0, 0.0), Point::new(40.0, 0.0)];
        let s = EmbroiderySettings::default();
        let path = bent_motif(&line, &v_motif(), s);
        let tips = path.iter().filter(|p| (p.y + 2.0).abs() < 1e-9).count();
        assert_eq!(tips, 10);
        for p in pattern_stitch(&line, Some(&v_motif()), s) {
            let d = (0..10)
                .map(|k| {
                    let x = f64::from(k) * 4.0;
                    near_polyline(
                        p,
                        &v_motif()
                            .iter()
                            .map(|m| Point::new(m.x + x, m.y))
                            .collect::<Vec<_>>(),
                    )
                })
                .fold(f64::INFINITY, f64::min);
            assert!(d < 0.1, "{p:?} is {d} mm off");
        }
    }

    #[test]
    fn on_an_arc_every_point_lies_on_the_bent_motif() {
        // A 40 mm arc of radius 20 mm, flattened finely.
        let r = 20.0;
        let sweep = 40.0 / r;
        let line: Vec<Point> = (0..=400)
            .map(|k| {
                let a = sweep * f64::from(k) / 400.0;
                Point::new(r * libm::sin(a), r - r * libm::cos(a))
            })
            .collect();
        let s = EmbroiderySettings::default();
        let bent = bent_motif(&line, &v_motif(), s);
        for p in pattern_stitch(&line, Some(&v_motif()), s) {
            assert!(near_polyline(p, &bent) < 0.1);
        }
        // Each tip stands 2 mm off the arc, toward the arc's left.
        let centre = Point::new(0.0, r);
        let far = bent
            .iter()
            .map(|p| (p.distance(centre) - r).abs())
            .fold(0.0, f64::max);
        assert!((far - 2.0).abs() < 0.05, "{far}");
    }

    #[test]
    fn without_a_motif_the_line_runs() {
        let line = [Point::new(0.0, 0.0), Point::new(10.0, 0.0)];
        let run = pattern_stitch(&line, None, EmbroiderySettings::default());
        assert!(run.iter().all(|p| p.y.abs() < 1e-9));
        assert_eq!(run.len(), 5);
    }
}
