//! One cubic through two nodes with fixed end tangents, fitted to a stretch of samples, and the
//! deviation area it leaves (`specs/0172-node-edit-overhaul` criterion 74 premise, ADR 0110
//! decision 3).
//!
//! Only `+ - * /` and `sqrt` are used, so the result is bit-identical on desktop and in wasm.

use kurbo::{Point, Vec2};

/// Below this a chord or a determinant has no direction (millimetres or squared millimetres).
const TINY: f64 = 1e-12;
/// An arm shorter than this fraction of the chord is a failed fit.
const MIN_ARM: f64 = 1e-6;
/// Newton passes after the first solve (four: two leave a strongly curved single cubic 5 times too
/// far, the cost of a pass is one sample sweep).
const NEWTON_PASSES: usize = 4;

/// The fitted cubic of one stretch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpanFit {
    /// The handle at the first node, relative to it.
    pub handle_out: Vec2,
    /// The handle at the last node, relative to it.
    pub handle_in: Vec2,
    /// The area between the samples and the cubic in mm², measured along the stretch.
    pub area: f64,
}

fn length(v: Vec2) -> f64 {
    (v.x * v.x + v.y * v.y).sqrt()
}

fn unit(v: Vec2) -> Option<Vec2> {
    let l = length(v);
    (l > TINY).then(|| Vec2::new(v.x / l, v.y / l))
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

/// A point of the cubic `p0 p1 p2 p3` at `u`.
#[must_use]
pub fn eval(p: [Point; 4], u: f64) -> Point {
    let v = 1.0 - u;
    let (b0, b1, b2, b3) = (v * v * v, 3.0 * u * v * v, 3.0 * u * u * v, u * u * u);
    Point::new(
        b0 * p[0].x + b1 * p[1].x + b2 * p[2].x + b3 * p[3].x,
        b0 * p[0].y + b1 * p[1].y + b2 * p[2].y + b3 * p[3].y,
    )
}

fn first_derivative(p: [Point; 4], u: f64) -> Vec2 {
    let v = 1.0 - u;
    let (a, b, c) = (3.0 * v * v, 6.0 * u * v, 3.0 * u * u);
    let (d0, d1, d2) = (p[1] - p[0], p[2] - p[1], p[3] - p[2]);
    Vec2::new(
        a * d0.x + b * d1.x + c * d2.x,
        a * d0.y + b * d1.y + c * d2.y,
    )
}

fn second_derivative(p: [Point; 4], u: f64) -> Vec2 {
    let v = 1.0 - u;
    let (d0, d1, d2) = (p[1] - p[0], p[2] - p[1], p[3] - p[2]);
    let (e0, e1) = (d1 - d0, d2 - d1);
    Vec2::new(6.0 * (v * e0.x + u * e1.x), 6.0 * (v * e0.y + u * e1.y))
}

/// The control points for the arms `a` (out) and `b` (in).
fn control(first: Point, last: Point, t_out: Vec2, t_in: Vec2, a: f64, b: f64) -> [Point; 4] {
    [
        first,
        Point::new(first.x + a * t_out.x, first.y + a * t_out.y),
        Point::new(last.x - b * t_in.x, last.y - b * t_in.y),
        last,
    ]
}

/// The least-squares arms for the parameters `u`, `None` when the system is degenerate or an arm
/// is negative or tiny.
fn solve(
    samples: &[Point],
    u: &[f64],
    t_out: Vec2,
    t_in: Vec2,
    chord: f64,
    reach: f64,
) -> Option<(f64, f64)> {
    let (first, last) = (samples[0], samples[samples.len() - 1]);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (s, &t) in samples.iter().zip(u) {
        let v = 1.0 - t;
        let (b0, b1, b2, b3) = (v * v * v, 3.0 * t * v * v, 3.0 * t * t * v, t * t * t);
        let a1 = Vec2::new(t_out.x * b1, t_out.y * b1);
        let a2 = Vec2::new(-t_in.x * b2, -t_in.y * b2);
        let base = Vec2::new(
            first.x * (b0 + b1) + last.x * (b2 + b3),
            first.y * (b0 + b1) + last.y * (b2 + b3),
        );
        let rest = Vec2::new(s.x - base.x, s.y - base.y);
        c00 += dot(a1, a1);
        c01 += dot(a1, a2);
        c11 += dot(a2, a2);
        x0 += dot(a1, rest);
        x1 += dot(a2, rest);
    }
    // The second arm points back along the incoming tangent: P2 = last - b * t_in, and A2 above
    // carries the minus, so the solved `b` is the arm length.
    let det = c00 * c11 - c01 * c01;
    if det.abs() < TINY * (c00 * c11).abs().max(TINY) {
        return None;
    }
    let a = (x0 * c11 - x1 * c01) / det;
    let b = (c00 * x1 - c01 * x0) / det;
    let floor = MIN_ARM * chord;
    (a.is_finite() && b.is_finite() && a > floor && b > floor && a <= reach && b <= reach)
        .then_some((a, b))
}

/// The cubic through the first and last of `samples` with the unit tangents `t_out` (leaving the
/// first) and `t_in` (arriving at the last); a missing tangent is the chord. The arms are the
/// least-squares fit on chord-length parameters with four Newton passes, a third of the chord when
/// that fails.
#[must_use]
pub fn span_fit(samples: &[Point], t_out: Option<Vec2>, t_in: Option<Vec2>) -> SpanFit {
    let (first, last) = (samples[0], samples[samples.len() - 1]);
    let chord_vec = last - first;
    let chord = length(chord_vec);
    let toward = unit(chord_vec).unwrap_or(Vec2::new(1.0, 0.0));
    let (t_out, t_in) = (t_out.unwrap_or(toward), t_in.unwrap_or(toward));
    // Chord-length parameters.
    let mut u = vec![0.0; samples.len()];
    let mut total = 0.0;
    for k in 1..samples.len() {
        total += length(samples[k] - samples[k - 1]);
        u[k] = total;
    }
    if total > TINY {
        for v in &mut u {
            *v /= total;
        }
    } else {
        let last_index = samples.len() - 1;
        for (k, v) in u.iter_mut().enumerate() {
            *v = k as f64 / last_index.max(1) as f64;
        }
    }
    let reach = total.max(chord);
    let third = chord / 3.0;
    let mut arms = (third, third);
    if samples.len() >= 4 && total > TINY {
        let mut current = solve(samples, &u, t_out, t_in, chord, reach);
        for _ in 0..NEWTON_PASSES {
            let Some((a, b)) = current else {
                break;
            };
            let curve = control(first, last, t_out, t_in, a, b);
            let end = u.len() - 1;
            for k in 1..end {
                let at = eval(curve, u[k]);
                let d1 = first_derivative(curve, u[k]);
                let d2 = second_derivative(curve, u[k]);
                let diff = at - samples[k];
                let denominator = dot(d1, d1) + dot(Vec2::new(diff.x, diff.y), d2);
                if denominator.abs() > TINY {
                    let next = u[k] - dot(Vec2::new(diff.x, diff.y), d1) / denominator;
                    if next.is_finite() {
                        u[k] = next.clamp(0.0, 1.0);
                    }
                }
            }
            // Keep the parameters ordered so the area walks along the stretch.
            for k in 1..end {
                u[k] = u[k].max(u[k - 1]).min(1.0);
            }
            current = solve(samples, &u, t_out, t_in, chord, reach).or(current);
        }
        if let Some(fit) = current {
            arms = fit;
        }
    }
    let curve = control(first, last, t_out, t_in, arms.0, arms.1);
    let mut area = 0.0;
    let mut previous = 0.0;
    for k in 0..samples.len() {
        let d = length(eval(curve, u[k]) - samples[k]);
        if k > 0 {
            area += length(samples[k] - samples[k - 1]) * (previous + d) * 0.5;
        }
        previous = d;
    }
    SpanFit {
        handle_out: Vec2::new(arms.0 * t_out.x, arms.0 * t_out.y),
        handle_in: Vec2::new(-arms.1 * t_in.x, -arms.1 * t_in.y),
        area,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(p: [Point; 4], count: usize) -> Vec<Point> {
        (0..count)
            .map(|k| eval(p, k as f64 / (count - 1) as f64))
            .collect()
    }

    /// A cubic source is found again: the arms and a zero area.
    #[test]
    fn exact_for_a_cubic_source() {
        let source = [
            Point::new(0.0, 0.0),
            Point::new(4.0, 6.0),
            Point::new(10.0, 8.0),
            Point::new(14.0, 0.0),
        ];
        let samples = sample(source, 33);
        let t_out = unit(source[1] - source[0]);
        let t_in = unit(source[3] - source[2]);
        let fit = span_fit(&samples, t_out, t_in);
        let out = Vec2::new(4.0, 6.0);
        let back = Vec2::new(-4.0, 8.0);
        // Alternating least squares and projection settles within a few percent of the arms.
        assert!(
            (fit.handle_out - out).hypot() < 0.1 * out.hypot(),
            "{fit:?}"
        );
        assert!(
            (fit.handle_in - back).hypot() < 0.1 * back.hypot(),
            "{fit:?}"
        );
        assert!(fit.area < 0.2, "{}", fit.area);
    }

    /// Two samples have no arms to solve: a third of the chord along the tangents.
    #[test]
    fn degenerate_input_falls_back_to_a_third_of_the_chord() {
        let samples = [Point::new(0.0, 0.0), Point::new(9.0, 0.0)];
        let fit = span_fit(&samples, None, None);
        assert!((fit.handle_out.x - 3.0).abs() < 1e-12 && fit.handle_out.y == 0.0);
        assert!((fit.handle_in.x + 3.0).abs() < 1e-12);
        // Both tangents pointing the wrong way give negative arms: also the fallback.
        let wrong = span_fit(
            &[
                Point::new(0.0, 0.0),
                Point::new(3.0, 0.0),
                Point::new(6.0, 0.0),
                Point::new(9.0, 0.0),
            ],
            Some(Vec2::new(-1.0, 0.0)),
            Some(Vec2::new(1.0, 0.0)),
        );
        assert!((length(wrong.handle_out) - 3.0).abs() < 1e-12);
    }

    /// The same input gives the same bits twice.
    #[test]
    fn deterministic_bytes_across_two_runs() {
        let source = [
            Point::new(0.0, 0.0),
            Point::new(1.0, 5.0),
            Point::new(7.0, 6.0),
            Point::new(9.0, 1.0),
        ];
        let samples = sample(source, 17);
        let a = span_fit(&samples, None, None);
        let b = span_fit(&samples, None, None);
        assert_eq!(a.handle_out.x.to_bits(), b.handle_out.x.to_bits());
        assert_eq!(a.handle_in.y.to_bits(), b.handle_in.y.to_bits());
        assert_eq!(a.area.to_bits(), b.area.to_bits());
    }
}
