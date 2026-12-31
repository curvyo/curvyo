//! Flattens a kurbo path to lines like `kurbo::flatten`, with `libm` where kurbo calls `powf`.
#![deny(clippy::disallowed_methods, clippy::disallowed_types)]

use kurbo::{CubicBez, ParamCurve, PathEl, Point, QuadBez};

/// The share of the tolerance spent on approximating a cubic by quadratics (kurbo's constant).
const TO_QUAD_TOL: f64 = 0.1;

/// The per-quadratic numbers of the flattening, kurbo's `FlattenParams`.
struct Params {
    a0: f64,
    a2: f64,
    u0: f64,
    uscale: f64,
    /// The number of subdivisions times `2 * sqrt_tol`.
    val: f64,
}

/// An approximation to the integral of `(1 + 4x²)^-0.25`.
fn approx_parabola_integral(x: f64) -> f64 {
    const D: f64 = 0.67;
    // D^4 as `(D * D) * (D * D)`. kurbo writes `D.powi(4)`, which LLVM folds to the correctly
    // rounded value (one unit in the last place less) in an optimised build and computes as this
    // product in an unoptimised one, so kurbo itself differs between builds; this port is the
    // same everywhere, and equals kurbo in the unoptimised builds the committed goldens come from.
    let d2 = D * D;
    x / (1.0 - D + (d2 * d2 + 0.25 * x * x).sqrt().sqrt())
}

/// An approximation to the inverse of [`approx_parabola_integral`].
fn approx_parabola_inv_integral(x: f64) -> f64 {
    const B: f64 = 0.39;
    x * (1.0 - B + (B * B + 0.25 * x * x).sqrt())
}

fn estimate_subdiv(q: &QuadBez, sqrt_tol: f64) -> Params {
    let d01 = q.p1 - q.p0;
    let d12 = q.p2 - q.p1;
    let dd = d01 - d12;
    let cross = (q.p2 - q.p0).cross(dd);
    let x0 = d01.dot(dd) * cross.recip();
    let x2 = d12.dot(dd) * cross.recip();
    let scale = (cross / (dd.hypot() * (x2 - x0))).abs();
    let a0 = approx_parabola_integral(x0);
    let a2 = approx_parabola_integral(x2);
    let val = if scale.is_finite() {
        let da = (a2 - a0).abs();
        let sqrt_scale = scale.sqrt();
        if x0.signum() == x2.signum() {
            da * sqrt_scale
        } else {
            let xmin = sqrt_tol / sqrt_scale;
            sqrt_tol * da / approx_parabola_integral(xmin)
        }
    } else {
        0.0
    };
    let u0 = approx_parabola_inv_integral(a0);
    let u2 = approx_parabola_inv_integral(a2);
    Params {
        a0,
        a2,
        u0,
        uscale: (u2 - u0).recip(),
        val,
    }
}

fn determine_subdiv_t(params: &Params, x: f64) -> f64 {
    let a = params.a0 + (params.a2 - params.a0) * x;
    (approx_parabola_inv_integral(a) - params.u0) * params.uscale
}

/// The quadratics that approximate `c` within `accuracy`, kurbo's `CubicBez::to_quads` with the
/// sixth root from `libm`.
fn to_quads(c: &CubicBez, accuracy: f64) -> Vec<QuadBez> {
    let max_hypot2 = 432.0 * accuracy * accuracy;
    let p1x2 = 3.0 * c.p1.to_vec2() - c.p0.to_vec2();
    let p2x2 = 3.0 * c.p2.to_vec2() - c.p3.to_vec2();
    let err = (p2x2 - p1x2).hypot2();
    // invariant: the saturating float-to-integer cast is kurbo's own, a NaN or huge value gives 0 or usize::MAX
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (libm::ceil(libm::pow(err / max_hypot2, 1. / 6.)) as usize).max(1);
    // Hostile input: keep the allocation bounded.
    let n = n.min(MAX_STEPS);
    (0..n)
        .map(|i| {
            // Exact: `i` and `n` are far below 2^53.
            #[allow(clippy::cast_precision_loss)]
            let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
            let seg = c.subsegment(t0..t1);
            let p1x2 = 3.0 * seg.p1.to_vec2() - seg.p0.to_vec2();
            let p2x2 = 3.0 * seg.p2.to_vec2() - seg.p3.to_vec2();
            QuadBez::new(seg.p0, ((p1x2 + p2x2) / 4.0).to_point(), seg.p3)
        })
        .collect()
}

/// The most pieces a curve is cut into (at most this many points per curve); a finite input at a
/// sensible tolerance never needs more, and a hostile one cannot allocate without bound.
const MAX_STEPS: usize = 1 << 16;

/// The quadratic `p0, p1, p2` as lines within `sqrt_tol²`, the end point included.
// Exact: the counts are far below 2^53 or saturate as in kurbo.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn flatten_quad(q: &QuadBez, sqrt_tol: f64, callback: &mut impl FnMut(PathEl)) {
    let params = estimate_subdiv(q, sqrt_tol);
    let n = ((0.5 * params.val / sqrt_tol).ceil() as usize).clamp(1, MAX_STEPS);
    let step = 1.0 / (n as f64);
    for i in 1..n {
        let t = determine_subdiv_t(&params, (i as f64) * step);
        callback(PathEl::LineTo(q.eval(t)));
    }
    callback(PathEl::LineTo(q.p2));
}

/// The cubic as lines: cut into quadratics, each cut fractionally by the summed estimate, the end
/// point included (kurbo's "clever trick": the quadratics' own end points are not emitted).
// Exact: the counts are far below 2^53 or saturate as in kurbo.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn flatten_cubic(c: &CubicBez, tolerance: f64, sqrt_tol: f64, callback: &mut impl FnMut(PathEl)) {
    let sqrt_remain_tol = sqrt_tol * (1.0 - TO_QUAD_TOL).sqrt();
    let quads: Vec<(QuadBez, Params)> = to_quads(c, tolerance * TO_QUAD_TOL)
        .into_iter()
        .map(|q| {
            let params = estimate_subdiv(&q, sqrt_remain_tol);
            (q, params)
        })
        .collect();
    let sum: f64 = quads.iter().fold(0.0, |s, (_, p)| s + p.val);
    let n = ((0.5 * sum / sqrt_remain_tol).ceil() as usize).clamp(1, MAX_STEPS);
    let step = sum / (n as f64);
    let mut i = 1usize;
    let mut val_sum = 0.0;
    for (q, params) in &quads {
        let mut target = (i as f64) * step;
        let recip_val = params.val.recip();
        while target < val_sum + params.val {
            let u = (target - val_sum) * recip_val;
            callback(PathEl::LineTo(q.eval(determine_subdiv_t(params, u))));
            i += 1;
            if i == n + 1 {
                break;
            }
            target = (i as f64) * step;
        }
        val_sum += params.val;
    }
    callback(PathEl::LineTo(c.p3));
}

/// Calls `callback` with the elements of `path` where every curve is replaced by `LineTo`s that
/// stay within `tolerance` of it; the same algorithm and operation order as `kurbo::flatten`
/// (Raph Levien's "Flattening quadratic Béziers"), so the points equal kurbo's except in the last
/// digit that kurbo's platform `powf` costs. Uses only `+ - * /`, `sqrt` and `libm`.
///
/// `tolerance` is in the path's own unit (millimetres for a page path, em for a glyph in
/// text-core) and must be finite and above zero. A tolerance that is zero, negative, NaN or
/// infinite does not flatten: each curve becomes one `LineTo` to its end point, as
/// `flatten_outline` gives the anchors alone. At most `1 << 16` lines come from one curve.
pub fn flatten_path(
    path: impl IntoIterator<Item = PathEl>,
    tolerance: f64,
    mut callback: impl FnMut(PathEl),
) {
    let flatten = tolerance.is_finite() && tolerance > 0.0;
    let sqrt_tol = tolerance.sqrt();
    let mut last_pt: Option<Point> = None;
    for el in path {
        match el {
            PathEl::MoveTo(p) => {
                last_pt = Some(p);
                callback(PathEl::MoveTo(p));
            }
            PathEl::LineTo(p) => {
                last_pt = Some(p);
                callback(PathEl::LineTo(p));
            }
            PathEl::QuadTo(p1, p2) => {
                match last_pt {
                    Some(p0) if flatten => {
                        flatten_quad(&QuadBez::new(p0, p1, p2), sqrt_tol, &mut callback);
                    }
                    Some(_) => callback(PathEl::LineTo(p2)),
                    None => {}
                }
                last_pt = Some(p2);
            }
            PathEl::CurveTo(p1, p2, p3) => {
                match last_pt {
                    Some(p0) if flatten => {
                        flatten_cubic(
                            &CubicBez::new(p0, p1, p2, p3),
                            tolerance,
                            sqrt_tol,
                            &mut callback,
                        );
                    }
                    Some(_) => callback(PathEl::LineTo(p3)),
                    None => {}
                }
                last_pt = Some(p3);
            }
            PathEl::ClosePath => {
                last_pt = None;
                callback(PathEl::ClosePath);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::BezPath;

    fn kurbo_points(path: &BezPath, tolerance: f64) -> Vec<PathEl> {
        let mut out = Vec::new();
        kurbo::flatten(path.iter(), tolerance, |el| out.push(el));
        out
    }

    fn ours(path: &BezPath, tolerance: f64) -> Vec<PathEl> {
        let mut out = Vec::new();
        flatten_path(path.iter(), tolerance, |el| out.push(el));
        out
    }

    /// `els` without a `LineTo` that repeats the point before it to within `1e-9`. Whether the
    /// last target of a curve lands a hair before its end point or on it is a rounding accident of
    /// the float sums (kurbo's own result flips with its build), not a feature of the flattening.
    fn without_repeats(els: &[PathEl]) -> Vec<PathEl> {
        let mut out: Vec<PathEl> = Vec::new();
        for el in els {
            if let (PathEl::LineTo(p), Some(prev)) = (el, out.last().and_then(PathEl::end_point))
                && (p.x - prev.x).abs() <= 1e-9
                && (p.y - prev.y).abs() <= 1e-9
            {
                continue;
            }
            out.push(*el);
        }
        out
    }

    /// Whether both flattenings have the same elements, points within `within` of each other.
    fn same(a: &[PathEl], b: &[PathEl], within: f64) -> bool {
        a.len() == b.len()
            && a.iter().zip(b).all(|pair| match pair {
                (PathEl::MoveTo(p), PathEl::MoveTo(q)) | (PathEl::LineTo(p), PathEl::LineTo(q)) => {
                    (p.x - q.x).abs() <= within && (p.y - q.y).abs() <= within
                }
                (PathEl::ClosePath, PathEl::ClosePath) => true,
                _ => false,
            })
    }

    #[test]
    fn lines_and_close_pass_through_exactly() {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((10.0, 0.0));
        p.line_to((10.0, 5.0));
        p.close_path();
        assert!(same(&ours(&p, 0.01), p.elements(), 0.0));
    }

    #[test]
    fn curves_equal_kurbo_to_within_1e_9_apart_from_repeats_of_the_end_point() {
        let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            // invariant: the top 53 bits of a u64 fit an f64 exactly.
            #[allow(clippy::cast_precision_loss)]
            let unit = (seed >> 11) as f64 / (1u64 << 53) as f64;
            unit * 100.0 - 50.0
        };
        let mut differing = 0;
        for _ in 0..300 {
            let mut p = BezPath::new();
            p.move_to((next(), next()));
            p.curve_to((next(), next()), (next(), next()), (next(), next()));
            p.quad_to((next(), next()), (next(), next()));
            p.curve_to((next(), next()), (next(), next()), (next(), next()));
            p.close_path();
            for tolerance in [0.001, 0.01, 0.1] {
                let (a, b) = (
                    without_repeats(&ours(&p, tolerance)),
                    without_repeats(&kurbo_points(&p, tolerance)),
                );
                if !same(&a, &b, 1e-9) {
                    differing += 1;
                }
            }
        }
        assert_eq!(differing, 0, "paths that differ from kurbo");
    }

    #[test]
    fn a_circle_stays_within_the_tolerance() {
        let k = 0.552_284_749_830_793_4 * 10.0;
        let mut p = BezPath::new();
        p.move_to((10.0, 0.0));
        p.curve_to((10.0, k), (k, 10.0), (0.0, 10.0));
        let mut worst: f64 = 0.0;
        flatten_path(p.iter(), 0.001, |el| {
            if let PathEl::LineTo(q) = el {
                worst = worst.max((libm::hypot(q.x, q.y) - 10.0).abs());
            }
        });
        // The cubic itself is 2.7e-4 of the radius off the true circle; the flattening adds its tolerance.
        assert!(worst < 0.0035, "{worst}");
    }

    #[test]
    fn a_tolerance_that_is_not_finite_and_positive_gives_one_line_per_curve() {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.curve_to((1.0, 5.0), (4.0, 5.0), (5.0, 0.0));
        p.quad_to((6.0, 3.0), (8.0, 0.0));
        p.close_path();
        let want = [
            PathEl::MoveTo(Point::new(0.0, 0.0)),
            PathEl::LineTo(Point::new(5.0, 0.0)),
            PathEl::LineTo(Point::new(8.0, 0.0)),
            PathEl::ClosePath,
        ];
        for tolerance in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(ours(&p, tolerance), want, "{tolerance}");
        }
    }

    #[test]
    fn a_tiny_tolerance_and_hostile_coordinates_stay_bounded() {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.curve_to((1e6, 5e6), (4e6, 5e6), (5e6, 0.0));
        p.curve_to((f64::INFINITY, 1.0), (f64::NAN, 2.0), (1e300, 3.0));
        let lines = ours(&p, 1e-300).len();
        assert!(lines <= 2 * (1 << 16) + 4, "{lines}");
    }
}
