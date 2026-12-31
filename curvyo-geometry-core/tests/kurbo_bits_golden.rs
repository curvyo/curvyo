//! The bits of every kurbo entry point whose result Curvyo stores or exports
//! (`specs/s3ax-same-bytes-everywhere` criteria 4, 8 and 9, ADR vtqk decision 4 and amendment 3).
//!
//! kurbo comes from the `curvyo/kurbo` fork, which computes on `libm` on every target. For each
//! entry point a seeded corpus of 1,200 cases (page-sized numbers, tiny and huge ones, zero-length,
//! straight, cusped and looped curves) is run, and the SHA-256 of the `to_bits()` of every output
//! number, in order, is compared with `tests/fixtures/kurbo_bits/hashes.txt`. The generator uses
//! exact operations only, so the corpus is the same on every system. The list is embedded, so the
//! same comparison runs natively on the three nightly legs and in Node on `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-geometry-core --test kurbo_bits_golden
//! ```
//!
//! A bump of the fork's tag reruns this test. `CURVYO_UPDATE_GOLDEN=1` rewrites the list natively;
//! the diff is then read line by line, and a change that is not a deliberate kurbo change is a bug.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    clippy::many_single_char_names,
    missing_docs
)]

use std::fmt::Write as _;
use std::ops::Range;

use kurbo::common::{solve_cubic, solve_quartic};
use kurbo::offset::offset_cubic;
use kurbo::simplify::{SimplifyOptions, simplify_bezpath};
use kurbo::{
    Affine, Arc, BezPath, Cap, Circle, CubicBez, Dashes, Ellipse, Join, Line, ParamCurve,
    ParamCurveArclen, ParamCurveDeriv, ParamCurveNearest, PathEl, PathSeg, Point, QuadBez,
    RoundedRect, Shape, Stroke, StrokeOpts, SvgArc, Vec2, fit_to_bezpath, flatten, stroke,
};
use kurbo::{CurveFitSample, ParamCurveFit};
use sha2::{Digest, Sha256};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const GOLDEN: &str = include_str!("fixtures/kurbo_bits/hashes.txt");

/// Cases per entry point.
const CASES: u64 = 1_200;

/// `SplitMix64`: integers and exact float operations only.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// In `[0, 1)`; a multiple of 2^-53, so exact.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 * (1.0 / 9_007_199_254_740_992.0)
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn flag(&mut self) -> bool {
        self.next() & 1 == 1
    }

    /// A finite number: mostly page-sized, sometimes tiny, round or one of a few special values.
    fn coord(&mut self, big: f64) -> f64 {
        const SPECIAL: [f64; 10] = [0.0, -0.0, 1.0, -1.0, 0.5, 1e-12, 1e-9, 3.0, 1e-5, 2.5e-7];
        match self.below(10) {
            0 => SPECIAL[self.below(SPECIAL.len() as u64) as usize],
            1 => self.range(-1e-3, 1e-3),
            2 => self.range(-big, big),
            3 => self.range(-1e3, 1e3).round(),
            _ => self.range(-100.0, 100.0),
        }
    }

    fn point(&mut self, big: f64) -> Point {
        Point::new(self.coord(big), self.coord(big))
    }

    fn angle(&mut self) -> f64 {
        const SPECIAL: [f64; 8] = [
            0.0,
            -0.0,
            std::f64::consts::PI,
            -std::f64::consts::PI,
            std::f64::consts::FRAC_PI_2,
            std::f64::consts::TAU,
            1e-10,
            0.5,
        ];
        match self.below(6) {
            0 => SPECIAL[self.below(SPECIAL.len() as u64) as usize],
            1 => self.range(-1e3, 1e3),
            _ => self.range(-7.0, 7.0),
        }
    }

    /// A tolerance or accuracy.
    fn tolerance(&mut self, i: u64) -> f64 {
        match i % 6 {
            0 => 1e-3,
            1 => 0.1,
            2 => 1e-4,
            3 => 0.01,
            _ => self.range(1e-3, 0.5),
        }
    }

    /// A cubic of every awkward kind in turn: general, collapsed, straight, cusped, tiny, looped.
    fn cubic(&mut self, i: u64, big: f64) -> CubicBez {
        let p0 = self.point(big);
        match i % 11 {
            0 => CubicBez::new(p0, p0, p0, p0),
            1 => {
                let d = self.point(big).to_vec2();
                CubicBez::new(p0, p0 + d * self.unit(), p0 + d * self.unit(), p0 + d)
            }
            2 => {
                let e = self.point(big);
                CubicBez::new(p0, e, p0, e)
            }
            3 => CubicBez::new(
                p0,
                p0 + Vec2::new(1e-9, 0.0),
                p0 + Vec2::new(0.0, 1e-9),
                p0 + Vec2::new(1e-9, 1e-9),
            ),
            4 => {
                // a loop: the control points cross over
                let e = self.point(big);
                let mid = p0.midpoint(e);
                let off = Vec2::new(self.range(10.0, 80.0), self.range(10.0, 80.0));
                CubicBez::new(p0, mid + off, mid - off, e)
            }
            _ => CubicBez::new(p0, self.point(big), self.point(big), self.point(big)),
        }
    }

    fn quad(&mut self, i: u64, big: f64) -> QuadBez {
        let p0 = self.point(big);
        match i % 7 {
            0 => QuadBez::new(p0, p0, p0),
            1 => {
                let e = self.point(big);
                QuadBez::new(p0, p0.midpoint(e), e)
            }
            2 => QuadBez::new(p0, self.point(big), p0),
            _ => QuadBez::new(p0, self.point(big), self.point(big)),
        }
    }

    /// A path of a few segments of every kind, open and closed.
    fn path(&mut self, big: f64) -> Vec<PathEl> {
        let mut last = self.point(big);
        let mut path = vec![PathEl::MoveTo(last)];
        for _ in 0..=self.below(5) {
            let el = match self.below(8) {
                0 => PathEl::LineTo(self.point(big)),
                1 => PathEl::ClosePath,
                2 => PathEl::MoveTo(self.point(big)),
                3 => PathEl::QuadTo(self.point(big), self.point(big)),
                4 => {
                    let e = self.point(big);
                    PathEl::CurveTo(last.lerp(e, 0.3), last.lerp(e, 0.7), e)
                }
                5 => {
                    let e = self.point(big);
                    PathEl::CurveTo(e, last, e)
                }
                _ => PathEl::CurveTo(self.point(big), self.point(big), self.point(big)),
            };
            if let PathEl::LineTo(p)
            | PathEl::MoveTo(p)
            | PathEl::QuadTo(_, p)
            | PathEl::CurveTo(_, _, p) = el
            {
                last = p;
            }
            // A subpath that follows a close starts with a move.
            if path.last() == Some(&PathEl::ClosePath) && !matches!(el, PathEl::MoveTo(_)) {
                path.push(PathEl::MoveTo(last));
            }
            path.push(el);
        }
        path
    }
}

/// The SHA-256 of every number given to it, as `to_bits()` in little-endian order.
struct Bits(Sha256);

impl Bits {
    fn new() -> Self {
        Self(Sha256::new())
    }

    fn f64(&mut self, v: f64) {
        // A NaN carries a sign and a payload that no standard fixes.
        let bits = if v.is_nan() {
            0x7ff8_0000_0000_0000
        } else {
            v.to_bits()
        };
        self.0.update(bits.to_le_bytes());
    }

    fn count(&mut self, n: usize) {
        self.0.update((n as u64).to_le_bytes());
    }

    fn point(&mut self, p: Point) {
        self.f64(p.x);
        self.f64(p.y);
    }

    fn els(&mut self, els: &[PathEl]) {
        self.count(els.len());
        for el in els {
            match *el {
                PathEl::MoveTo(p) => {
                    self.0.update([0]);
                    self.point(p);
                }
                PathEl::LineTo(p) => {
                    self.0.update([1]);
                    self.point(p);
                }
                PathEl::QuadTo(a, b) => {
                    self.0.update([2]);
                    self.point(a);
                    self.point(b);
                }
                PathEl::CurveTo(a, b, c) => {
                    self.0.update([3]);
                    self.point(a);
                    self.point(b);
                    self.point(c);
                }
                PathEl::ClosePath => self.0.update([4]),
            }
        }
    }

    fn finish(self) -> String {
        let mut hex = String::new();
        for b in self.0.finalize() {
            write!(hex, "{b:02x}").unwrap();
        }
        hex
    }
}

/// A curve the fitter measures: the cubic itself.
struct CubicSource(CubicBez);

impl ParamCurveFit for CubicSource {
    fn sample_pt_tangent(&self, t: f64, _sign: f64) -> CurveFitSample {
        let p = self.0.eval(t);
        let mut tangent = self.0.deriv().eval(t).to_vec2();
        if tangent.hypot2() < 1e-18 {
            tangent = Vec2::new(1.0, 0.0);
        }
        CurveFitSample { p, tangent }
    }

    fn sample_pt_deriv(&self, t: f64) -> (Point, Vec2) {
        (self.0.eval(t), self.0.deriv().eval(t).to_vec2())
    }

    fn break_cusp(&self, _range: Range<f64>) -> Option<f64> {
        None
    }
}

/// A curve that is not a polynomial: a spiral arm, from `libm` sine and cosine.
struct SpiralSource {
    centre: Point,
    radius: f64,
    growth: f64,
    turns: f64,
}

impl SpiralSource {
    fn at(&self, t: f64) -> (Point, Vec2) {
        let a = self.turns * t;
        let (s, c) = libm::sincos(a);
        let r = self.radius * (1.0 + self.growth * t);
        let p = Point::new(self.centre.x + r * c, self.centre.y + r * s);
        let d = Vec2::new(
            self.radius * self.growth * c - r * s * self.turns,
            self.radius * self.growth * s + r * c * self.turns,
        );
        (p, d)
    }
}

impl ParamCurveFit for SpiralSource {
    fn sample_pt_tangent(&self, t: f64, _sign: f64) -> CurveFitSample {
        let (p, tangent) = self.at(t);
        CurveFitSample { p, tangent }
    }

    fn sample_pt_deriv(&self, t: f64) -> (Point, Vec2) {
        self.at(t)
    }

    fn break_cusp(&self, _range: Range<f64>) -> Option<f64> {
        None
    }
}

/// Every entry point with its hash.
fn corpus() -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let big_of = |i: u64| if i.is_multiple_of(10) { 1e6 } else { 1e3 };

    // arclen of a cubic, a quad and a segment.
    let mut rng = Rng(0x6B75_7262_0001);
    let mut h = Bits::new();
    for i in 0..CASES {
        let c = rng.cubic(i, big_of(i));
        let acc = [1e-9, 1e-3, 1e-6][(i % 3) as usize];
        h.f64(c.arclen(acc));
        let q = rng.quad(i, big_of(i));
        h.f64(q.arclen(acc));
        let l = Line::new(rng.point(1e3), rng.point(1e3));
        h.f64(PathSeg::Line(l).arclen(acc));
        h.f64(PathSeg::Quad(q).arclen(acc));
        h.f64(PathSeg::Cubic(c).arclen(acc));
    }
    out.push(("arclen", h.finish()));

    // inv_arclen.
    let mut rng = Rng(0x6B75_7262_0002);
    let mut h = Bits::new();
    for i in 0..CASES {
        let c = rng.cubic(i, 1e3);
        let acc = [1e-6, 1e-3, 1e-9][(i % 3) as usize];
        let total = c.arclen(acc);
        let wanted = total * rng.range(-0.1, 1.1);
        h.f64(c.inv_arclen(wanted, acc));
        let q = rng.quad(i, 1e3);
        let total = q.arclen(acc);
        h.f64(q.inv_arclen(total * rng.unit(), acc));
    }
    out.push(("inv_arclen", h.finish()));

    // nearest.
    let mut rng = Rng(0x6B75_7262_0003);
    let mut h = Bits::new();
    for i in 0..CASES {
        let p = rng.point(1e3);
        let c = rng.cubic(i, 1e3);
        let acc = [1e-6, 1e-3, 1e-9][(i % 3) as usize];
        let n = c.nearest(p, acc);
        h.f64(n.distance_sq);
        h.f64(n.t);
        let q = rng.quad(i, 1e3);
        let n = q.nearest(p, acc);
        h.f64(n.distance_sq);
        h.f64(n.t);
        let l = Line::new(rng.point(1e3), rng.point(1e3));
        let n = l.nearest(p, acc);
        h.f64(n.distance_sq);
        h.f64(n.t);
    }
    out.push(("nearest", h.finish()));

    // flatten.
    let mut rng = Rng(0x6B75_7262_0004);
    let mut h = Bits::new();
    for i in 0..CASES {
        let path = rng.path(if i % 10 == 0 { 1e4 } else { 300.0 });
        let tol = rng.tolerance(i);
        let mut els = Vec::new();
        flatten(path.iter().copied(), tol, |e| els.push(e));
        h.els(&els);
    }
    out.push(("flatten", h.finish()));

    // stroke, with and without dashes.
    let mut rng = Rng(0x6B75_7262_0005);
    let mut h = Bits::new();
    for i in 0..CASES {
        let path = rng.path(300.0);
        let join = [Join::Bevel, Join::Miter, Join::Round][(i % 3) as usize];
        let cap = [Cap::Butt, Cap::Square, Cap::Round][((i / 3) % 3) as usize];
        let mut style = Stroke::new(rng.range(0.05, 20.0))
            .with_join(join)
            .with_caps(cap)
            .with_miter_limit(rng.range(1.0, 10.0));
        if i % 4 == 0 {
            let dashes: Dashes = [rng.range(0.5, 20.0), rng.range(0.5, 20.0)]
                .into_iter()
                .collect();
            style = style.with_dashes(rng.range(0.0, 10.0), dashes);
        }
        let tol = [1e-3, 0.01, 1e-4][(i % 3) as usize];
        let outline: BezPath = stroke(path.iter().copied(), &style, &StrokeOpts::default(), tol);
        h.els(outline.elements());
    }
    out.push(("stroke", h.finish()));

    // fit_to_bezpath, from a cubic and from a spiral arm.
    let mut rng = Rng(0x6B75_7262_0006);
    let mut h = Bits::new();
    for i in 0..CASES {
        let acc = [1e-3, 1e-2, 0.1, 1e-4][(i % 4) as usize];
        let c = rng.cubic(i + 5, 300.0);
        let fitted = fit_to_bezpath(&CubicSource(c), acc);
        h.els(fitted.elements());
        let s = SpiralSource {
            centre: rng.point(100.0),
            radius: rng.range(1.0, 100.0),
            growth: rng.range(-0.5, 2.0),
            turns: rng.range(0.1, 12.0),
        };
        let fitted = fit_to_bezpath(&s, acc);
        h.els(fitted.elements());
    }
    out.push(("fit_to_bezpath", h.finish()));

    // simplify_bezpath.
    let mut rng = Rng(0x6B75_7262_0007);
    let mut h = Bits::new();
    for i in 0..CASES {
        // The simplifier panics on a close that has no segment before it: one subpath, drawn
        // with at least one real segment.
        let mut path = vec![PathEl::MoveTo(rng.point(300.0))];
        for _ in 0..=rng.below(5) {
            path.push(match rng.below(3) {
                0 => PathEl::LineTo(rng.point(300.0)),
                1 => PathEl::QuadTo(rng.point(300.0), rng.point(300.0)),
                _ => PathEl::CurveTo(rng.point(300.0), rng.point(300.0), rng.point(300.0)),
            });
        }
        if rng.below(3) == 0 {
            path.push(PathEl::ClosePath);
        }
        let acc = [1e-3, 1e-2, 0.1, 1e-4][(i % 4) as usize];
        let simplified = simplify_bezpath(path.iter().copied(), acc, &SimplifyOptions::default());
        h.els(simplified.elements());
    }
    out.push(("simplify_bezpath", h.finish()));

    // offset_cubic.
    let mut rng = Rng(0x6B75_7262_0008);
    let mut h = Bits::new();
    for i in 0..CASES {
        let c = rng.cubic(i, 300.0);
        let d = rng.range(-30.0, 30.0);
        let tol = [1e-3, 1e-2, 1e-4][(i % 3) as usize];
        let mut result = BezPath::new();
        result.move_to(c.p0);
        offset_cubic(c, d, tol, &mut result);
        h.els(result.elements());
    }
    out.push(("offset_cubic", h.finish()));

    // solve_cubic and solve_quartic.
    let mut rng = Rng(0x6B75_7262_0009);
    let (mut hc, mut hq) = (Bits::new(), Bits::new());
    for i in 0..CASES {
        let mut c = [
            rng.coord(50.0),
            rng.coord(50.0),
            rng.coord(50.0),
            rng.coord(50.0),
            rng.coord(50.0),
        ];
        match i % 9 {
            0 => c[3] = 0.0,
            1 => c = [-5.0, 0.0, 0.0, 1.0, 0.0],
            2 => c = [0.0, 0.0, 0.0, 1.0, 0.0],
            3 => c[3] = 1e-300,
            4 => c = [-6.0, 11.0, -6.0, 1.0, 0.0],
            5 => c = [24.0, -50.0, 35.0, -10.0, 1.0],
            6 => c[4] = 0.0,
            _ => {}
        }
        let roots = solve_cubic(c[0], c[1], c[2], c[3]);
        hc.count(roots.len());
        for r in roots {
            hc.f64(r);
        }
        let roots = solve_quartic(c[0], c[1], c[2], c[3], c[4]);
        hq.count(roots.len());
        for r in roots {
            hq.f64(r);
        }
    }
    out.push(("solve_cubic", hc.finish()));
    out.push(("solve_quartic", hq.finish()));

    // SvgArc to Arc and its cubics.
    let mut rng = Rng(0x6B75_7262_000A);
    let mut h = Bits::new();
    for i in 0..CASES {
        let from = rng.point(1e3);
        let to = if i % 13 == 0 { from } else { rng.point(1e3) };
        let radii = match i % 9 {
            0 => Vec2::new(0.0, rng.range(1.0, 50.0)),
            1 => Vec2::new(1e-7, 1e-7),
            2 => Vec2::new(rng.range(1e3, 1e5), rng.range(1e3, 1e5)),
            3 => Vec2::new(rng.range(0.1, 5.0), rng.range(0.1, 5.0)),
            _ => Vec2::new(rng.range(1.0, 150.0), rng.range(1.0, 150.0)),
        };
        let svg = SvgArc {
            from,
            to,
            radii,
            x_rotation: rng.angle(),
            large_arc: rng.flag(),
            sweep: rng.flag(),
        };
        match Arc::from_svg_arc(&svg) {
            None => h.count(0),
            Some(a) => {
                h.count(1);
                h.point(a.center);
                h.f64(a.radii.x);
                h.f64(a.radii.y);
                h.f64(a.start_angle);
                h.f64(a.sweep_angle);
                h.f64(a.x_rotation);
                let els: Vec<PathEl> = a.path_elements(rng.tolerance(i)).collect();
                h.els(&els);
            }
        }
    }
    out.push(("arc_from_svg_arc", h.finish()));

    // Arc, Ellipse, Circle and RoundedRect outlines.
    let mut rng = Rng(0x6B75_7262_000B);
    let (mut ha, mut he, mut hc, mut hr) = (Bits::new(), Bits::new(), Bits::new(), Bits::new());
    for i in 0..CASES {
        let tol = rng.tolerance(i);
        let centre = rng.point(1e3);
        let (rx, ry) = (rng.coord(200.0), rng.coord(200.0));
        let rot = rng.angle();
        let arc = Arc::new(
            centre,
            Vec2::new(rx, ry),
            rng.angle(),
            rng.range(-7.0, 7.0),
            rot,
        );
        let els: Vec<PathEl> = arc.append_iter(tol).collect();
        ha.els(&els);
        let els = Ellipse::new(centre, (rx, ry), rot).to_path(tol);
        he.els(els.elements());
        let els = Circle::new(centre, rng.coord(300.0)).to_path(tol);
        hc.els(els.elements());
        let rect = RoundedRect::new(
            0.0,
            0.0,
            rng.range(1.0, 200.0),
            rng.range(1.0, 200.0),
            rng.range(0.0, 60.0),
        );
        hr.els(rect.to_path(tol).elements());
    }
    out.push(("arc_path_elements", ha.finish()));
    out.push(("ellipse_path", he.finish()));
    out.push(("circle_path", hc.finish()));
    out.push(("rounded_rect_path", hr.finish()));

    // Affine::rotate, rotate_about, Vec2::angle, atan2 and from_angle.
    let mut rng = Rng(0x6B75_7262_000C);
    let mut h = Bits::new();
    for _ in 0..CASES {
        let th = rng.angle();
        for v in Affine::rotate(th).as_coeffs() {
            h.f64(v);
        }
        for v in Affine::rotate_about(th, rng.point(1e4)).as_coeffs() {
            h.f64(v);
        }
        let v = Vec2::new(rng.coord(1e3), rng.coord(1e3));
        h.f64(v.atan2());
        h.f64(v.angle());
        let u = Vec2::from_angle(th);
        h.f64(u.x);
        h.f64(u.y);
    }
    out.push(("rotation_and_angle", h.finish()));

    out
}

/// `name cases sha256` per line.
fn listing() -> String {
    let mut text = String::new();
    for (name, hash) in corpus() {
        writeln!(text, "{name} {CASES} {hash}").unwrap();
    }
    text
}

#[test]
fn kurbo_results_are_the_committed_bits() {
    let now = listing();
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/kurbo_bits/hashes.txt"
        );
        std::fs::write(path, &now).unwrap();
        return;
    }
    let mut wrong = Vec::new();
    for (have, want) in now.lines().zip(GOLDEN.lines()) {
        if have != want {
            wrong.push(format!("have {have}\nwant {want}"));
        }
    }
    assert_eq!(
        now.lines().count(),
        GOLDEN.lines().count(),
        "the number of entry points changed"
    );
    assert!(
        wrong.is_empty(),
        "kurbo entry points whose bits moved:\n{}",
        wrong.join("\n")
    );
}

/// `flatten_path` keeps `kurbo::flatten`'s bits on every finite positive tolerance; it differs only
/// by its guards (a non-positive or non-finite tolerance, a cap per curve).
#[test]
fn flatten_path_has_the_bits_of_kurbo_flatten() {
    let mut rng = Rng(0x6B75_7262_00F1);
    for i in 0..CASES * 4 {
        let path = rng.path(if i.is_multiple_of(10) { 1e4 } else { 300.0 });
        let tol = rng.tolerance(i);
        let (mut ours, mut theirs) = (Vec::new(), Vec::new());
        curvyo_geometry_core::flatten_path(path.iter().copied(), tol, |e| ours.push(e));
        flatten(path.iter().copied(), tol, |e| theirs.push(e));
        let (mut a, mut b) = (Bits::new(), Bits::new());
        a.els(&ours);
        b.els(&theirs);
        assert_eq!(a.finish(), b.finish(), "case {i}: {path:?} tol {tol:e}");
    }
}
