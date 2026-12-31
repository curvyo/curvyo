#![allow(
    clippy::assert_is_empty,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    clippy::float_cmp,
    clippy::similar_names,
    clippy::many_single_char_names,
    clippy::needless_range_loop,
    clippy::manual_assert,
    clippy::items_after_statements,
    clippy::type_complexity,
    clippy::suboptimal_flops,
    clippy::unreadable_literal,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 15 (workholding in the route and the toolpath, ADR
//! eaet): the pure check `crossings` against an independent brute-force sampler over seeded
//! random layouts (a missed crossing is a crash into a clamp), and "Raise over fixtures" replayed
//! on the written G-code of every dialect. Written from the specification and the ADR before the
//! implementation's tests were read (playbook: tester).

#[path = "support/gcode_read.rs"]
mod gcode_read;

use curvyo_cnc_core::{
    Clearance, CncJob, CrossKind, FeedMmMin, GcodeHeader, JobOperation, KeepOut, LegArc, Level,
    Move, MoveKind, OpKind, OperationSettings, OutputFormat, PathLeg, RaiseOver, Tolerance, Tool,
    ToolChange, Top, Xyz, build_job, crossings, raise_over_fixtures, write_gcode,
};
use curvyo_document_core::{Length, Point, Vec2};
use gcode_read::Seg;

const TOL: f64 = 0.01;
const ABOVE: f64 = 5.0;

// ---------------------------------------------------------------- random numbers

struct Rng(u64);

impl Rng {
    fn u(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn f(&mut self) -> f64 {
        (self.u() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn r(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f()
    }
    fn n(&mut self, n: usize) -> usize {
        (self.u() % n as u64) as usize
    }
    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.n(xs.len())]
    }
    fn chance(&mut self, p: f64) -> bool {
        self.f() < p
    }
}

// ---------------------------------------------------------------- geometry oracle

type P = [f64; 2];

fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    libm::hypot(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy)
}

/// Distance from `p` to a convex polygon (any winding): 0 inside.
fn poly_dist(poly: &[P], p: P) -> f64 {
    let (mut pos, mut neg) = (false, false);
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let c = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        if c > 0.0 {
            pos = true;
        } else if c < 0.0 {
            neg = true;
        }
    }
    if !(pos && neg) {
        return 0.0;
    }
    (0..poly.len())
        .map(|i| seg_dist(p, poly[i], poly[(i + 1) % poly.len()]))
        .fold(f64::INFINITY, f64::min)
}

fn xyz(x: f64, y: f64, z: f64) -> Xyz {
    Xyz::new(x, y, z).unwrap()
}

fn leg_line(a: [f64; 3], b: [f64; 3], kind: CrossKind) -> PathLeg {
    PathLeg {
        from: xyz(a[0], a[1], a[2]),
        to: xyz(b[0], b[1], b[2]),
        arc: None,
        kind,
    }
}

/// Dense samples of a leg, spaced at most 0.1 mm in XY arc length and in Z.
fn samples(leg: &PathLeg) -> Vec<[f64; 3]> {
    let (a, b) = (
        [leg.from.x(), leg.from.y(), leg.from.z().get()],
        [leg.to.x(), leg.to.y(), leg.to.z().get()],
    );
    let dz = (b[2] - a[2]).abs();
    let mut out = Vec::new();
    if let Some(arc) = leg.arc {
        let c = arc.centre;
        let r = libm::hypot(a[0] - c[0], a[1] - c[1]);
        let a0 = libm::atan2(a[1] - c[1], a[0] - c[0]);
        let a1 = libm::atan2(b[1] - c[1], b[0] - c[0]);
        let tau = std::f64::consts::TAU;
        let same = libm::hypot(a[0] - b[0], a[1] - b[1]) < 1e-9;
        let raw = if arc.clockwise { a0 - a1 } else { a1 - a0 };
        let sweep = if same { tau } else { raw.rem_euclid(tau) };
        let n = ((r * sweep).max(dz) / 0.1).ceil().clamp(1.0, 40000.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let ang = if arc.clockwise {
                a0 - sweep * t
            } else {
                a0 + sweep * t
            };
            out.push([
                c[0] + r * libm::cos(ang),
                c[1] + r * libm::sin(ang),
                a[2] + (b[2] - a[2]) * t,
            ]);
        }
    } else {
        let len = libm::hypot(b[0] - a[0], b[1] - a[1]);
        let n = (len.max(dz) / 0.1).ceil().clamp(1.0, 40000.0) as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            out.push([
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]);
        }
    }
    out
}

struct Verdict {
    /// Some sample is clearly inside (sides and height, with margins).
    definite: bool,
    /// Some sample is inside with slack for the sampling.
    loose: bool,
    min_z_strict: f64,
    min_z_loose: f64,
}

fn oracle(leg: &PathLeg, poly: &[P], top: Top, side: f64) -> Verdict {
    let thr = match top {
        Top::Known(l) => Some(l.get() + ABOVE),
        Top::Unknown => None,
    };
    let mut v = Verdict {
        definite: false,
        loose: false,
        min_z_strict: f64::INFINITY,
        min_z_loose: f64::INFINITY,
    };
    for s in samples(leg) {
        let d = poly_dist(poly, [s[0], s[1]]);
        if d <= side {
            v.min_z_strict = v.min_z_strict.min(s[2]);
        }
        if d <= side + TOL + 0.12 {
            v.min_z_loose = v.min_z_loose.min(s[2]);
        }
        if d <= side - 0.02 && thr.is_none_or(|t| s[2] <= t - TOL - 0.03) {
            v.definite = true;
        }
        if d <= side + TOL + 0.12 && thr.is_none_or(|t| s[2] <= t + 0.12) {
            v.loose = true;
        }
    }
    v
}

// ---------------------------------------------------------------- layouts

fn rect_poly(c: P, w: f64, h: f64, ang: f64) -> Vec<P> {
    let (s, co) = libm::sincos(ang);
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|(sx, sy)| {
            let (x, y) = (sx * w / 2.0, sy * h / 2.0);
            [c[0] + x * co - y * s, c[1] + x * s + y * co]
        })
        .collect()
}

fn pick_z(rng: &mut Rng, top: Top) -> f64 {
    match top {
        Top::Known(l) if rng.chance(0.6) => {
            l.get() + ABOVE + rng.pick(&[-1.0, -0.02, -0.005, 0.0, 0.005, 0.02, 1.0])
        }
        _ => rng.r(-10.0, 40.0),
    }
}

fn kind(rng: &mut Rng) -> CrossKind {
    if rng.chance(0.5) {
        CrossKind::Rapid
    } else {
        CrossKind::Cut
    }
}

fn arc_leg(c: P, r: f64, a0: f64, sweep: f64, cw: bool, z: (f64, f64)) -> PathLeg {
    let a1 = if cw { a0 - sweep } else { a0 + sweep };
    let from = [c[0] + r * libm::cos(a0), c[1] + r * libm::sin(a0)];
    let to = if sweep >= std::f64::consts::TAU - 1e-12 {
        from
    } else {
        [c[0] + r * libm::cos(a1), c[1] + r * libm::sin(a1)]
    };
    PathLeg {
        from: xyz(from[0], from[1], z.0),
        to: xyz(to[0], to[1], z.1),
        arc: Some(LegArc {
            centre: c,
            clockwise: cw,
        }),
        kind: CrossKind::Cut,
    }
}

fn gen_leg(rng: &mut Rng, poly: &[P], side: f64, top: Top) -> PathLeg {
    let centre = [
        poly.iter().map(|p| p[0]).sum::<f64>() / 4.0,
        poly.iter().map(|p| p[1]).sum::<f64>() / 4.0,
    ];
    let z0 = pick_z(rng, top);
    let z1 = if rng.chance(0.6) {
        z0
    } else {
        pick_z(rng, top)
    };
    let kd = kind(rng);
    let offs = |rng: &mut Rng| {
        rng.pick(&[
            side - 0.5,
            side - 0.02,
            side - 0.005,
            side,
            side + 0.005,
            side + 0.02,
            side + 0.5,
        ])
    };
    match rng.n(10) {
        0 => {
            let a = [rng.r(0.0, 120.0), rng.r(0.0, 120.0)];
            let b = [rng.r(0.0, 120.0), rng.r(0.0, 120.0)];
            leg_line([a[0], a[1], z0], [b[0], b[1], z1], kd)
        }
        1 => {
            // graze a corner
            let c = poly[rng.n(4)];
            let phi = rng.r(0.0, std::f64::consts::TAU);
            let (d, nrm) = (
                [libm::cos(phi), libm::sin(phi)],
                [-libm::sin(phi), libm::cos(phi)],
            );
            let off = offs(rng) * rng.pick(&[-1.0, 1.0]);
            let l = rng.r(2.0, 30.0);
            let m = [c[0] + nrm[0] * off, c[1] + nrm[1] * off];
            leg_line(
                [m[0] - d[0] * l, m[1] - d[1] * l, z0],
                [m[0] + d[0] * l, m[1] + d[1] * l, z1],
                kd,
            )
        }
        2 => {
            // run along an edge
            let i = rng.n(4);
            let (a, b) = (poly[i], poly[(i + 1) % 4]);
            let len = libm::hypot(b[0] - a[0], b[1] - a[1]);
            let e = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
            let nrm = [e[1], -e[0]];
            let o = offs(rng);
            let (k1, k2) = (rng.r(-10.0, 10.0), rng.r(-10.0, 10.0));
            leg_line(
                [
                    a[0] + nrm[0] * o - e[0] * k1,
                    a[1] + nrm[1] * o - e[1] * k1,
                    z0,
                ],
                [
                    b[0] + nrm[0] * o + e[0] * k2,
                    b[1] + nrm[1] * o + e[1] * k2,
                    z1,
                ],
                kd,
            )
        }
        3 => {
            // end exactly on the grown edge (outwards of an edge midpoint)
            let i = rng.n(4);
            let (a, b) = (poly[i], poly[(i + 1) % 4]);
            let len = libm::hypot(b[0] - a[0], b[1] - a[1]);
            let nrm = [(b[1] - a[1]) / len, -(b[0] - a[0]) / len];
            let o = offs(rng);
            let mid = [f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1])];
            let end = [mid[0] + nrm[0] * o, mid[1] + nrm[1] * o];
            let far = [
                end[0] + nrm[0] * rng.r(1.0, 30.0) + rng.r(-10.0, 10.0),
                end[1] + nrm[1] * rng.r(1.0, 30.0) + rng.r(-10.0, 10.0),
            ];
            leg_line([far[0], far[1], z0], [end[0], end[1], z1], kd)
        }
        4 => {
            // starts inside
            let a = [centre[0] + rng.r(-1.0, 1.0), centre[1] + rng.r(-1.0, 1.0)];
            let b = [rng.r(0.0, 120.0), rng.r(0.0, 120.0)];
            leg_line([a[0], a[1], z0], [b[0], b[1], z1], kd)
        }
        5 => {
            // zero length near the polygon
            let p = [
                centre[0] + rng.r(-25.0, 25.0),
                centre[1] + rng.r(-25.0, 25.0),
            ];
            leg_line([p[0], p[1], z0], [p[0], p[1], z0], kd)
        }
        6 => {
            // vertical only
            let p = [
                centre[0] + rng.r(-25.0, 25.0),
                centre[1] + rng.r(-25.0, 25.0),
            ];
            leg_line([p[0], p[1], z0], [p[0], p[1], pick_z(rng, top)], kd)
        }
        7 => {
            // an arc anywhere near
            let c = [
                centre[0] + rng.r(-30.0, 30.0),
                centre[1] + rng.r(-30.0, 30.0),
            ];
            let r = rng.r(1.0, 40.0);
            let cands = [
                std::f64::consts::TAU,
                rng.r(0.1, 6.2),
                rng.r(0.5, 3.0),
                rng.r(0.001, 0.05),
            ];
            let sweep = rng.pick(&cands);
            let (a0, cw) = (rng.r(0.0, std::f64::consts::TAU), rng.chance(0.5));
            arc_leg(c, r, a0, sweep, cw, (z0, z1))
        }
        8 => {
            // tiny arc at the boundary
            let i = rng.n(4);
            let (a, b) = (poly[i], poly[(i + 1) % 4]);
            let len = libm::hypot(b[0] - a[0], b[1] - a[1]);
            let nrm = [(b[1] - a[1]) / len, -(b[0] - a[0]) / len];
            let t = rng.f();
            let o = offs(rng);
            let c = [
                a[0] + (b[0] - a[0]) * t + nrm[0] * o,
                a[1] + (b[1] - a[1]) * t + nrm[1] * o,
            ];
            let r = rng.r(0.05, 0.5);
            let cands = [std::f64::consts::TAU, rng.r(0.2, 6.0)];
            let sweep = rng.pick(&cands);
            let (a0, cw) = (rng.r(0.0, std::f64::consts::TAU), rng.chance(0.5));
            arc_leg(c, r, a0, sweep, cw, (z0, z1))
        }
        _ => {
            // a short arc around the polygon's centre: the chord misses, the bulge may enter
            let half_diag = libm::hypot(poly[0][0] - centre[0], poly[0][1] - centre[1]);
            let r = half_diag + side + rng.r(-0.5, 3.0);
            let (a0, sweep, cw) = (
                rng.r(0.0, std::f64::consts::TAU),
                rng.r(0.2, 1.5),
                rng.chance(0.5),
            );
            arc_leg(centre, r.max(0.2), a0, sweep, cw, (z0, z1))
        }
    }
}

struct Layout {
    keep: Vec<KeepOut>,
    polys: Vec<Vec<P>>,
    radius: f64,
    legs: Vec<PathLeg>,
}

fn layout(seed: u64) -> Layout {
    let mut rng = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0xA5A5);
    let radius = rng.pick(&[0.0, 1.5, 3.175]);
    let side = radius + 2.0;
    let nk = 1 + rng.n(3);
    let mut keep = Vec::new();
    let mut polys = Vec::new();
    for i in 0..nk {
        let ang = if rng.chance(0.5) {
            0.0
        } else {
            rng.r(0.0, std::f64::consts::TAU)
        };
        let poly = rect_poly(
            [rng.r(20.0, 100.0), rng.r(20.0, 100.0)],
            rng.r(4.0, 40.0),
            rng.r(4.0, 40.0),
            ang,
        );
        let top = if rng.chance(0.25) {
            Top::Unknown
        } else {
            Top::Known(Level::new(rng.r(-3.0, 25.0)).unwrap())
        };
        keep.push(KeepOut {
            id: format!("k{i}"),
            name: format!("Fixture {i}"),
            footprint: poly.clone(),
            top,
        });
        polys.push(poly);
    }
    let mut legs = Vec::new();
    for _ in 0..8 {
        let k = rng.n(nk);
        legs.push(gen_leg(&mut rng, &polys[k], side, keep[k].top));
    }
    Layout {
        keep,
        polys,
        radius,
        legs,
    }
}

// ---------------------------------------------------------------- (a) the check against the oracle

#[test]
fn s15_c4_crossings_agrees_with_a_brute_force_sampler_on_random_layouts() {
    let mut false_negatives = Vec::new();
    let mut false_positives = Vec::new();
    let mut bad_z = Vec::new();
    let (mut definite, mut hits, mut arc_bulge_only) = (0, 0, 0);
    for seed in 0..3000u64 {
        let l = layout(seed);
        let cl = Clearance::for_tool(l.radius);
        let side = l.radius + 2.0;
        let found = crossings(&l.legs, &l.keep, cl, Tolerance::DEFAULT);
        for (i, leg) in l.legs.iter().enumerate() {
            for (k, ko) in l.keep.iter().enumerate() {
                let v = oracle(leg, &l.polys[k], ko.top, side);
                let hit = found.iter().find(|c| c.leg == i && c.id == ko.id);
                if v.definite {
                    definite += 1;
                    if hit.is_none() {
                        false_negatives.push(format!(
                            "seed {seed} leg {i} fixture {k}: {leg:?} footprint {:?} top {:?} side {side}",
                            l.polys[k], ko.top
                        ));
                    }
                }
                if let Some(c) = hit {
                    hits += 1;
                    if !v.loose {
                        false_positives.push(format!(
                            "seed {seed} leg {i} fixture {k}: {leg:?} footprint {:?} top {:?} side {side}",
                            l.polys[k], ko.top
                        ));
                    }
                    if v.min_z_strict.is_finite()
                        && (c.lowest_z.get() > v.min_z_strict + 0.15
                            || c.lowest_z.get() < v.min_z_loose - 0.15)
                    {
                        bad_z.push(format!(
                            "seed {seed} leg {i} fixture {k}: lowest_z {} vs strict {} loose {}",
                            c.lowest_z.get(),
                            v.min_z_strict,
                            v.min_z_loose
                        ));
                    }
                    assert_eq!(c.kind, leg.kind, "seed {seed}: kind");
                    assert_eq!(c.name, ko.name);
                }
                if leg.arc.is_some() && v.definite {
                    let chord = PathLeg { arc: None, ..*leg };
                    if crossings(&[chord], &l.keep[k..=k], cl, Tolerance::DEFAULT).is_empty() {
                        arc_bulge_only += 1;
                    }
                }
            }
        }
        // order: crossings are in leg order
        assert!(
            found.windows(2).all(|w| w[0].leg <= w[1].leg),
            "seed {seed}"
        );
    }
    eprintln!(
        "oracle: {definite} definite, {hits} reported, {arc_bulge_only} arcs whose chord misses"
    );
    assert!(definite > 1500 && arc_bulge_only > 30, "test has no power");
    assert!(
        false_negatives.is_empty(),
        "{} FALSE NEGATIVES, first: {:#?}",
        false_negatives.len(),
        &false_negatives[..false_negatives.len().min(5)]
    );
    assert!(
        false_positives.is_empty(),
        "{} false positives beyond tolerance: {:#?}",
        false_positives.len(),
        &false_positives[..false_positives.len().min(5)]
    );
    assert!(
        bad_z.is_empty(),
        "{} lowest_z off: {:#?}",
        bad_z.len(),
        &bad_z[..bad_z.len().min(5)]
    );
}

fn one(legs: &[PathLeg], top: Top, radius: f64) -> Vec<curvyo_cnc_core::Crossing> {
    let k = KeepOut {
        id: "c".into(),
        name: "Clamp".into(),
        footprint: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
        top,
    };
    crossings(legs, &[k], Clearance::for_tool(radius), Tolerance::DEFAULT)
}

fn known(z: f64) -> Top {
    Top::Known(Level::new(z).unwrap())
}

#[test]
fn s15_c4_golden_table_touching_outside_inside_above_below_unknown() {
    // radius 0: the keep-out is the footprint grown by 2; top 0 plus 5 above.
    let hz = |y: f64, z: f64, k| leg_line([-5.0, y, z], [15.0, y, z], k);
    let t = known(0.0);
    // touching and just inside (within 0.01) hit; just outside misses
    assert_eq!(one(&[hz(-2.0, 0.0, CrossKind::Cut)], t, 0.0).len(), 1);
    assert_eq!(one(&[hz(-2.005, 0.0, CrossKind::Cut)], t, 0.0).len(), 1);
    assert_eq!(one(&[hz(-1.99, 0.0, CrossKind::Cut)], t, 0.0).len(), 1);
    assert!(one(&[hz(-2.02, 0.0, CrossKind::Cut)], t, 0.0).is_empty());
    assert!(one(&[hz(-2.5, 0.0, CrossKind::Cut)], t, 0.0).is_empty());
    // a rapid above top plus 5 is clear, exactly at it is clear, just below it is flagged
    assert!(one(&[hz(5.0, 5.1, CrossKind::Rapid)], t, 0.0).is_empty());
    assert!(one(&[hz(5.0, 5.0, CrossKind::Rapid)], t, 0.0).is_empty());
    assert!(one(&[hz(5.0, 4.995, CrossKind::Rapid)], t, 0.0).is_empty());
    assert_eq!(one(&[hz(5.0, 4.98, CrossKind::Rapid)], t, 0.0).len(), 1);
    assert_eq!(one(&[hz(5.0, 4.0, CrossKind::Rapid)], t, 0.0).len(), 1);
    // a cut below
    let c = one(&[hz(5.0, -1.0, CrossKind::Cut)], t, 0.0);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].kind, CrossKind::Cut);
    assert!((c[0].lowest_z.get() + 1.0).abs() < 1e-9);
    // an unknown height: every entry counts, whatever the height
    assert_eq!(
        one(&[hz(5.0, 400.0, CrossKind::Rapid)], Top::Unknown, 0.0).len(),
        1
    );
    assert!(one(&[hz(-3.0, 0.0, CrossKind::Rapid)], Top::Unknown, 0.0).is_empty());
    // the tool radius widens the side reach (radius 3: 5 mm)
    assert_eq!(one(&[hz(-4.9, 0.0, CrossKind::Cut)], t, 3.0).len(), 1);
    assert!(one(&[hz(-5.1, 0.0, CrossKind::Cut)], t, 3.0).is_empty());
}

#[test]
fn s15_c4_the_grown_corner_is_round_and_a_rotated_footprint_is_no_box() {
    // the corner (10,10), reach 2: a vertical line at x = 12 touches only at y = 10
    let v = |x: f64, y0: f64, y1: f64| leg_line([x, y0, 0.0], [x, y1, 0.0], CrossKind::Cut);
    assert_eq!(one(&[v(12.0, 5.0, 15.0)], known(0.0), 0.0).len(), 1);
    assert!(
        one(&[v(12.0, 10.5, 20.0)], known(0.0), 0.0).is_empty(),
        "2.06 mm from the corner is outside"
    );
    assert!(
        one(&[v(11.9, 11.5, 20.0)], known(0.0), 0.0).is_empty(),
        "the corner of the grown box is no keep-out"
    );
    // a diamond: the bounding box corner is far from the footprint
    let diamond = vec![[10.0, 0.0], [20.0, 10.0], [10.0, 20.0], [0.0, 10.0]];
    let k = KeepOut {
        id: "d".into(),
        name: "Diamond".into(),
        footprint: diamond,
        top: Top::Unknown,
    };
    let far = leg_line([0.0, 0.0, 0.0], [1.0, 0.5, 0.0], CrossKind::Cut);
    assert!(
        crossings(
            &[far],
            std::slice::from_ref(&k),
            Clearance::for_tool(0.0),
            Tolerance::DEFAULT
        )
        .is_empty()
    );
    let near = leg_line([5.0, 5.0, 0.0], [5.1, 5.0, 0.0], CrossKind::Cut);
    assert_eq!(
        crossings(&[near], &[k], Clearance::for_tool(0.0), Tolerance::DEFAULT).len(),
        1
    );
}

#[test]
fn s15_c4_degenerate_legs_vertical_inside_start_inside_zero_length() {
    let t = known(0.0);
    // a plunge inside the footprint down through the top plus 5
    assert_eq!(
        one(
            &[leg_line(
                [5.0, 5.0, 30.0],
                [5.0, 5.0, 2.0],
                CrossKind::Rapid
            )],
            t,
            0.0
        )
        .len(),
        1
    );
    // a vertical leg wholly above is clear
    assert!(
        one(
            &[leg_line(
                [5.0, 5.0, 30.0],
                [5.0, 5.0, 6.0],
                CrossKind::Rapid
            )],
            t,
            0.0
        )
        .is_empty()
    );
    // zero length inside, below and above
    assert_eq!(
        one(
            &[leg_line([5.0, 5.0, 1.0], [5.0, 5.0, 1.0], CrossKind::Cut)],
            t,
            0.0
        )
        .len(),
        1
    );
    assert!(
        one(
            &[leg_line([5.0, 5.0, 9.0], [5.0, 5.0, 9.0], CrossKind::Cut)],
            t,
            0.0
        )
        .is_empty()
    );
    // starts inside, leaves
    assert_eq!(
        one(
            &[leg_line([5.0, 5.0, 0.0], [50.0, 50.0, 0.0], CrossKind::Cut)],
            t,
            0.0
        )
        .len(),
        1
    );
    // a leg that descends: only the part inside is judged, the low point is reported
    let c = one(
        &[leg_line(
            [-20.0, 5.0, 20.0],
            [5.0, 5.0, 0.0],
            CrossKind::Rapid,
        )],
        t,
        0.0,
    );
    assert_eq!(c.len(), 1);
    assert!(c[0].lowest_z.get() <= 0.01);
}

#[test]
fn s15_c4_full_circles_tiny_arcs_and_arcs_whose_bulge_enters() {
    let circle = |c: P, _r: f64, start: P, cw: bool, z: f64| PathLeg {
        from: xyz(start[0], start[1], z),
        to: xyz(start[0], start[1], z),
        arc: Some(LegArc {
            centre: c,
            clockwise: cw,
        }),
        kind: CrossKind::Cut,
    };
    let _ = 0.0f64 * 1.0;
    // a full circle of radius 8 round (5,5) lies entirely inside the footprint's reach
    for cw in [true, false] {
        assert_eq!(
            one(
                &[circle([5.0, 5.0], 8.0, [13.0, 5.0], cw, 0.0)],
                known(0.0),
                0.0
            )
            .len(),
            1,
            "full circle cw={cw}"
        );
        // a full circle far away is no crossing
        assert!(
            one(
                &[circle([50.0, 50.0], 8.0, [58.0, 50.0], cw, 0.0)],
                known(0.0),
                0.0
            )
            .is_empty()
        );
        // a full circle whose start and chord are outside but whose body enters
        assert_eq!(
            one(
                &[circle([-6.0, 5.0], 6.0, [-12.0, 5.0], cw, 0.0)],
                known(0.0),
                0.0
            )
            .len(),
            1
        );
    }
    // a tiny arc (radius 0.1) right at the grown edge: touching hits
    let tiny = PathLeg {
        from: xyz(-2.0, 5.0, 0.0),
        to: xyz(-2.1, 5.1, 0.0),
        arc: Some(LegArc {
            centre: [-2.1, 5.0],
            clockwise: true,
        }),
        kind: CrossKind::Cut,
    };
    assert_eq!(one(&[tiny], known(0.0), 0.0).len(), 1);
    // an arc whose chord misses the keep-out but whose bulge enters: start and end at x = -5,
    // the arc bulges to the right (centre far left of ... ) through x = 0 .. 20
    let bulge = |cw: bool| PathLeg {
        from: xyz(-5.0, -5.0, 0.0),
        to: xyz(-5.0, 15.0, 0.0),
        arc: Some(LegArc {
            centre: [-5.0, 5.0],
            clockwise: cw,
        }),
        kind: CrossKind::Cut,
    };
    // centre (-5,5), r = 10: half circle through x = +5 (cw from bottom goes left/west first)
    let hits: Vec<bool> = [true, false]
        .iter()
        .map(|&cw| !one(&[bulge(cw)], known(0.0), 0.0).is_empty())
        .collect();
    assert_eq!(
        hits.iter().filter(|h| **h).count(),
        1,
        "one side bulges in: {hits:?}"
    );
    // the straight chord (x = -5) is outside
    assert!(
        one(
            &[leg_line(
                [-5.0, -5.0, 0.0],
                [-5.0, 15.0, 0.0],
                CrossKind::Cut
            )],
            known(0.0),
            0.0
        )
        .is_empty()
    );
}

#[test]
fn s15_c4_non_finite_input_never_panics_or_hangs() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let bad = [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1e300,
            -1e300,
            0.0,
            1e-300,
        ];
        let ok = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        for &c0 in &bad {
            for &c1 in &bad {
                for cw in [true, false] {
                    let leg = PathLeg {
                        from: xyz(1.0, 1.0, 0.0),
                        to: xyz(9.0, 9.0, 0.0),
                        arc: Some(LegArc {
                            centre: [c0, c1],
                            clockwise: cw,
                        }),
                        kind: CrossKind::Cut,
                    };
                    let k = KeepOut {
                        id: "a".into(),
                        name: "A".into(),
                        footprint: ok.to_vec(),
                        top: Top::Unknown,
                    };
                    let _ = crossings(&[leg], &[k], Clearance::for_tool(1.0), Tolerance::DEFAULT);
                    // non-finite footprint corners
                    let bad_fp = KeepOut {
                        id: "b".into(),
                        name: "B".into(),
                        footprint: vec![[c0, c1], [10.0, 0.0], [10.0, 10.0], [0.0, c0]],
                        top: Top::Known(Level::new(0.0).unwrap()),
                    };
                    let line = leg_line([1.0, 1.0, 0.0], [9.0, 9.0, 0.0], CrossKind::Rapid);
                    let _ = crossings(
                        &[line],
                        &[bad_fp],
                        Clearance::for_tool(1.0),
                        Tolerance::DEFAULT,
                    );
                }
            }
        }
        // huge finite legs and a degenerate footprint
        let huge = leg_line([-1e300, -1e300, 0.0], [1e300, 1e300, 0.0], CrossKind::Rapid);
        let k = KeepOut {
            id: "h".into(),
            name: "H".into(),
            footprint: ok.to_vec(),
            top: Top::Unknown,
        };
        let _ = crossings(&[huge], &[k], Clearance::for_tool(1.0), Tolerance::DEFAULT);
        let flat = KeepOut {
            id: "f".into(),
            name: "F".into(),
            footprint: vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0]],
            top: Top::Unknown,
        };
        let l = leg_line([1.0, 1.0, 0.0], [2.0, 2.0, 0.0], CrossKind::Cut);
        let _ = crossings(&[l], &[flat], Clearance::for_tool(1.0), Tolerance::DEFAULT);
        // a huge arc radius (finite): must not allocate without bound
        let big = PathLeg {
            from: xyz(0.0, 0.0, 0.0),
            to: xyz(1e12, 1e12, 0.0),
            arc: Some(LegArc {
                centre: [5e11, 5e11],
                clockwise: false,
            }),
            kind: CrossKind::Cut,
        };
        let k = KeepOut {
            id: "h".into(),
            name: "H".into(),
            footprint: ok.to_vec(),
            top: Top::Unknown,
        };
        let _ = crossings(&[big], &[k], Clearance::for_tool(1.0), Tolerance::DEFAULT);
        tx.send(()).unwrap();
    });
    rx.recv_timeout(std::time::Duration::from_secs(8))
        .expect("a non-finite or huge input panicked or hung the check");
}

// ---------------------------------------------------------------- (b) Raise over fixtures

fn rect_outline(x: f64, y: f64, w: f64, h: f64) -> curvyo_cnc_core::ItemOutline {
    let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    curvyo_cnc_core::ItemOutline {
        anchors: p
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn circle_outline(cx: f64, cy: f64, r: f64) -> curvyo_cnc_core::ItemOutline {
    let k = 0.552_284_749_830_793_4 * r;
    let a = |x: f64, y: f64, i: (f64, f64), o: (f64, f64)| {
        (Point::new(x, y), Vec2::new(i.0, i.1), Vec2::new(o.0, o.1))
    };
    curvyo_cnc_core::ItemOutline {
        anchors: vec![
            a(cx + r, cy, (0.0, -k), (0.0, k)),
            a(cx, cy + r, (k, 0.0), (-k, 0.0)),
            a(cx - r, cy, (0.0, k), (0.0, -k)),
            a(cx, cy - r, (-k, 0.0), (k, 0.0)),
        ],
        closed: true,
    }
}

fn base_job() -> (CncJob, Tool) {
    let tool = Tool::default_with_id("default");
    let settings = OperationSettings::new(OpKind::Profile, &tool, 10.0);
    let op = JobOperation {
        settings,
        tool: tool.clone(),
        items: vec![vec![rect_outline(20.0, 20.0, 40.0, 30.0)]],
        own_tabs: Vec::new(),
    };
    (
        build_job(&[op], Length::from_mm(150.0), Length::from_mm(5.0)),
        tool,
    )
}

fn text_of(job: &CncJob, tool: &Tool, format: OutputFormat) -> String {
    let safe = Length::from_mm(5.0);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "S15",
        tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    write_gcode(job, &header, format, tool.rpm)
}

fn mv(kind: MoveKind, to: [f64; 3]) -> Move {
    Move {
        kind,
        to: curvyo_cnc_core::WorkPoint::mm(to[0], to[1], to[2]),
        feed: (kind != MoveKind::Rapid).then(|| FeedMmMin::new(600.0).unwrap()),
        operation: 0,
        pass: u32::from(kind != MoveKind::Rapid),
        arc: None,
    }
}

fn keep_out(id: &str, poly: Vec<P>, top: Top) -> KeepOut {
    KeepOut {
        id: id.into(),
        name: id.into(),
        footprint: poly,
        top,
    }
}

/// A random job on the base job: parts of rapid, plunge, cuts (some arcs) and a retract.
fn random_job(rng: &mut Rng) -> CncJob {
    let (mut job, _) = base_job();
    let mut moves = vec![mv(MoveKind::Rapid, [0.0, 0.0, 5.0])];
    let mut at;
    for _ in 0..=(1 + rng.n(4)) {
        let p = [rng.r(5.0, 120.0), rng.r(5.0, 120.0)];
        if rng.chance(0.3) {
            moves.push(mv(MoveKind::Rapid, [p[0], p[1], 5.0 + rng.r(0.0, 3.0)]));
            moves.push(mv(MoveKind::Rapid, [p[0], p[1], 2.0]));
        } else {
            moves.push(mv(MoveKind::Rapid, [p[0], p[1], 5.0]));
        }
        moves.push(mv(MoveKind::Plunge, [p[0], p[1], -1.0]));
        at = [p[0], p[1], -1.0];
        for _ in 0..=rng.n(3) {
            let q = [rng.r(5.0, 120.0), rng.r(5.0, 120.0)];
            if rng.chance(0.3) {
                let (cx, cy) = (rng.r(5.0, 120.0), rng.r(5.0, 120.0));
                let r = libm::hypot(at[0] - cx, at[1] - cy).max(1.0);
                let a0 = libm::atan2(at[1] - cy, at[0] - cx);
                let cw = rng.chance(0.5);
                let a1 = if cw { a0 - 1.2 } else { a0 + 1.2 };
                let to = [
                    ((cx + r * libm::cos(a1)) * 1000.0).round() / 1000.0,
                    ((cy + r * libm::sin(a1)) * 1000.0).round() / 1000.0,
                    -1.0,
                ];
                let mut m = mv(MoveKind::Cut, to);
                m.arc = Some(curvyo_cnc_core::ArcTo {
                    centre: curvyo_cnc_core::WorkPoint::mm(cx, cy, -1.0),
                    clockwise: cw,
                });
                moves.push(m);
                at = to;
            } else {
                moves.push(mv(MoveKind::Cut, [q[0], q[1], -1.0]));
                at = [q[0], q[1], -1.0];
            }
        }
        moves.push(mv(MoveKind::Rapid, [at[0], at[1], 5.0]));
    }
    job.moves = moves;
    for r in &mut job.runs {
        r.first_move = 0;
    }
    job
}

fn rapids_of(text: &str) -> Vec<([f64; 3], [f64; 3])> {
    let read = gcode_read::read(text);
    let mut prev = [0.0; 3];
    let mut out = Vec::new();
    for (seg, _) in &read.segs {
        if let Seg::Line { to, rapid: true } = seg {
            out.push((prev, *to));
        }
        prev = seg.to();
    }
    out
}

fn non_rapid_lines(text: &str) -> Vec<&str> {
    text.lines().filter(|l| !l.starts_with("G0")).collect()
}

#[test]
fn s15_c7_c8_every_rapid_written_stays_above_the_fixtures_in_every_dialect() {
    let (_, tool) = base_job();
    let mut raised_total = 0;
    for seed in 0..120u64 {
        let mut rng = Rng(seed ^ 0x77AA);
        let job = random_job(&mut rng);
        let radius = rng.pick(&[0.0, 1.5]);
        let cl = Clearance::for_tool(radius);
        let side = radius + 2.0;
        let nk = 1 + rng.n(3);
        let mut keeps = Vec::new();
        for i in 0..nk {
            let ang = if rng.chance(0.5) {
                0.0
            } else {
                rng.r(0.0, 3.0)
            };
            let top = if rng.chance(0.25) {
                Top::Unknown
            } else {
                {
                    let cands = [0.0, 8.0, 20.0, 25.0, rng.r(0.0, 25.0)];
                    Top::Known(Level::new(rng.pick(&cands)).unwrap())
                }
            };
            keeps.push(keep_out(
                &format!("c{i}"),
                rect_poly(
                    [rng.r(20.0, 100.0), rng.r(20.0, 100.0)],
                    rng.r(4.0, 30.0),
                    rng.r(4.0, 30.0),
                    ang,
                ),
                top,
            ));
        }
        let z_top = rng.pick(&[30.0, 12.0]);
        let raise = RaiseOver {
            keep_out: &keeps,
            clearance: cl,
            retract: Level::new(5.0).unwrap(),
            leave_drills: false,
            z_top: Some(Level::new(z_top).unwrap()),
        };
        let raised = raise_over_fixtures(&job, &raise);
        assert_eq!(raised.runs.len(), job.runs.len());
        for format in OutputFormat::ALL {
            let before = text_of(&job, &tool, format);
            let after = text_of(&raised, &tool, format);
            // cutting moves and everything but rapids are byte-identical, in order
            assert_eq!(
                non_rapid_lines(&before),
                non_rapid_lines(&after),
                "seed {seed} {format:?}: a non-rapid line changed"
            );
            if before != after {
                raised_total += 1;
            }
            let max_before = rapids_of(&before)
                .iter()
                .fold(f64::MIN, |m, r| m.max(r.1[2]));
            for (a, b) in rapids_of(&after) {
                assert!(
                    b[2] <= max_before.max(z_top) + 1e-6,
                    "seed {seed} {format:?}: a raise above the Z travel: {b:?}"
                );
                if libm::hypot(a[0] - b[0], a[1] - b[1]) <= 0.01 {
                    continue;
                }
                for (ko, poly) in keeps.iter().zip(keeps.iter().map(|k| &k.footprint)) {
                    let needed = match ko.top {
                        Top::Known(l) => l.get() + ABOVE,
                        Top::Unknown => z_top,
                    };
                    if needed > z_top + TOL {
                        continue; // the cap: stays flagged, not raised
                    }
                    let leg = leg_line(a, b, CrossKind::Rapid);
                    let v = oracle(&leg, poly, ko.top, side);
                    // with an unknown top the oracle treats every height as inside: use z_top
                    let bad = if matches!(ko.top, Top::Unknown) {
                        samples(&leg).iter().any(|s| {
                            poly_dist(poly, [s[0], s[1]]) <= side - 0.02
                                && s[2] < z_top - TOL - 0.03
                        })
                    } else {
                        v.definite
                    };
                    assert!(
                        !bad,
                        "seed {seed} {format:?}: rapid {a:?} -> {b:?} inside {} (top {:?}, side {side})",
                        ko.id, ko.top
                    );
                }
            }
        }
    }
    assert!(
        raised_total > 100,
        "the layouts raised nothing: {raised_total}"
    );
}

#[test]
fn s15_c7_the_retract_comes_before_the_xy_move_and_the_plunge_after() {
    let (mut job, tool) = base_job();
    job.moves = vec![
        mv(MoveKind::Rapid, [0.0, 0.0, 5.0]),
        mv(MoveKind::Rapid, [10.0, 50.0, 5.0]),
        mv(MoveKind::Plunge, [10.0, 50.0, -1.0]),
        mv(MoveKind::Cut, [20.0, 50.0, -1.0]),
        mv(MoveKind::Rapid, [20.0, 50.0, 5.0]),
        // this rapid crosses the clamp at x 60..80, y 40..60 (top 20 -> hop to 25)
        mv(MoveKind::Rapid, [100.0, 50.0, 5.0]),
        mv(MoveKind::Plunge, [100.0, 50.0, -1.0]),
        mv(MoveKind::Cut, [110.0, 50.0, -1.0]),
        mv(MoveKind::Rapid, [110.0, 50.0, 5.0]),
    ];
    for r in &mut job.runs {
        r.first_move = 0;
    }
    let keeps = vec![keep_out(
        "clamp",
        vec![[60.0, 40.0], [80.0, 40.0], [80.0, 60.0], [60.0, 60.0]],
        Top::Known(Level::new(20.0).unwrap()),
    )];
    let raise = RaiseOver {
        keep_out: &keeps,
        clearance: Clearance::for_tool(0.0),
        retract: Level::new(5.0).unwrap(),
        leave_drills: false,
        z_top: Some(Level::new(60.0).unwrap()),
    };
    let raised = raise_over_fixtures(&job, &raise);
    for format in OutputFormat::ALL {
        let text = text_of(&raised, &tool, format);
        let rapids: Vec<_> = rapids_of(&text);
        // find the XY rapid along y 50 from x 20 to 100: it is split
        let i = rapids
            .iter()
            .position(|(a, b)| {
                (a[0] - 20.0).abs() < 1e-6 && a[1] == 50.0 && b[2] > 5.0 && b[0] == 20.0
            })
            .unwrap_or_else(|| panic!("{format:?}: no hop up at the start: {rapids:?}"));
        let (up_a, up_b) = rapids[i];
        assert!(
            (up_b[2] - 25.0).abs() < 1e-6,
            "{format:?}: hop to top + 5, got {up_b:?}"
        );
        assert!(
            up_a[0] == up_b[0] && up_a[1] == up_b[1],
            "hop up is vertical"
        );
        let (xa, xb) = rapids[i + 1];
        assert!((xa[2] - 25.0).abs() < 1e-6 && (xb[2] - 25.0).abs() < 1e-6);
        assert!(
            (xb[0] - 100.0).abs() < 1e-6,
            "{format:?}: XY at the hop to the target"
        );
        let (da, db) = rapids[i + 2];
        assert!(
            da[0] == db[0] && da[1] == db[1] && (db[2] - 5.0).abs() < 1e-6,
            "{format:?}: way down at the end"
        );
        // nothing but the first part's retract and the first rapids touch z other than before
        assert_eq!(
            non_rapid_lines(&text_of(&job, &tool, format)),
            non_rapid_lines(&text),
            "{format:?}"
        );
    }
}

#[test]
fn s15_c2_c7_an_unknown_height_raises_to_the_top_of_the_z_travel_and_never_guesses() {
    let (mut job, tool) = base_job();
    job.moves = vec![
        mv(MoveKind::Rapid, [0.0, 50.0, 5.0]),
        mv(MoveKind::Rapid, [100.0, 50.0, 5.0]),
        mv(MoveKind::Plunge, [100.0, 50.0, -1.0]),
        mv(MoveKind::Cut, [110.0, 50.0, -1.0]),
    ];
    for r in &mut job.runs {
        r.first_move = 0;
    }
    let keeps = vec![keep_out(
        "unknown",
        vec![[40.0, 40.0], [60.0, 40.0], [60.0, 60.0], [40.0, 60.0]],
        Top::Unknown,
    )];
    let mk = |z_top: Option<f64>| RaiseOver {
        keep_out: &keeps,
        clearance: Clearance::for_tool(0.0),
        retract: Level::new(5.0).unwrap(),
        leave_drills: false,
        z_top: z_top.map(|z| Level::new(z).unwrap()),
    };
    // a known top of the travel: the hop goes there exactly
    let raised = raise_over_fixtures(&job, &mk(Some(37.0)));
    for format in OutputFormat::ALL {
        let text = text_of(&raised, &tool, format);
        let top = rapids_of(&text).iter().fold(f64::MIN, |m, r| m.max(r.1[2]));
        assert!((top - 37.0).abs() < 1e-6, "{format:?}: raised to {top}");
        assert!(rapids_of(&text).iter().all(|r| r.1[2] <= 37.0 + 1e-9));
    }
    // no known travel top: nothing is raised and nothing is guessed
    let same = raise_over_fixtures(&job, &mk(None));
    assert_eq!(same, job);
    for format in OutputFormat::ALL {
        assert_eq!(text_of(&same, &tool, format), text_of(&job, &tool, format));
    }
    // a hop never goes below the global retract
    let mut high = mk(Some(37.0));
    high.retract = Level::new(15.0).unwrap();
    let keeps2 = vec![keep_out(
        "low",
        vec![[40.0, 40.0], [60.0, 40.0], [60.0, 60.0], [40.0, 60.0]],
        Top::Known(Level::new(3.0).unwrap()),
    )];
    high.keep_out = &keeps2;
    let r = raise_over_fixtures(&job, &high);
    let max = r.moves.iter().fold(f64::MIN, |m, mv| m.max(mv.to.z()));
    assert!((max - 15.0).abs() < 1e-6, "retract 15 > top 3 + 5: {max}");
    // a cap below the needed height: raised no higher than the cap
    let capped = RaiseOver {
        keep_out: &keeps2,
        clearance: Clearance::for_tool(0.0),
        retract: Level::new(5.0).unwrap(),
        leave_drills: false,
        z_top: Some(Level::new(3.0).unwrap()),
    };
    let top3 = raise_over_fixtures(&job, &capped);
    assert!(
        top3.moves.iter().all(|m| m.to.z() <= 5.0 + 1e-9),
        "cap at 3 never raises over the 5 in use"
    );
}

#[test]
fn s15_c9_a_job_that_crosses_nothing_is_byte_identical_and_equals_the_golden() {
    // the committed golden of two parts, built as `grbl_goldens.rs` builds it
    let tool = Tool::default_with_id("default");
    let mut settings = OperationSettings::new(OpKind::Profile, &tool, 10.0);
    settings.side = curvyo_cnc_core::Side::Outside;
    settings.depth = curvyo_cnc_core::Depth::new(3.0).unwrap();
    let op = JobOperation {
        settings,
        tool: tool.clone(),
        items: vec![
            vec![
                rect_outline(20.0, 20.0, 40.0, 30.0),
                circle_outline(40.0, 35.0, 6.0),
            ],
            vec![
                rect_outline(90.0, 20.0, 40.0, 30.0),
                circle_outline(110.0, 35.0, 6.0),
            ],
        ],
        own_tabs: Vec::new(),
    };
    let job = build_job(&[op], Length::from_mm(150.0), Length::from_mm(5.0));
    let far = vec![
        keep_out(
            "far",
            vec![
                [300.0, 300.0],
                [320.0, 300.0],
                [320.0, 320.0],
                [300.0, 320.0],
            ],
            Top::Unknown,
        ),
        keep_out(
            "above",
            vec![[70.0, 100.0], [80.0, 100.0], [80.0, 130.0], [70.0, 130.0]],
            Top::Known(Level::new(-30.0).unwrap()),
        ),
    ];
    let raise = RaiseOver {
        keep_out: &far,
        clearance: Clearance::for_tool(1.5875),
        retract: Level::new(5.0).unwrap(),
        leave_drills: false,
        z_top: Some(Level::new(60.0).unwrap()),
    };
    let raised = raise_over_fixtures(&job, &raise);
    assert_eq!(raised, job, "nothing crossed: the job is the job");
    let want = std::fs::read_to_string(format!(
        "{}/tests/fixtures/cnc_grbl_two_parts.nc",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    // the golden of grbl_goldens.rs is written from the same job with the same header
    let text = text_of(&raised, &tool, OutputFormat::Grbl);
    let header_line = |t: &str| t.lines().next().map(str::to_owned);
    assert!(header_line(&text).is_some());
    // compare everything after the header (page name differs)
    let body = |t: &str| t.lines().skip(1).collect::<Vec<_>>().join("\n");
    assert_eq!(
        body(&text),
        body(&want),
        "equals the committed golden below the page name"
    );
    for format in OutputFormat::ALL {
        assert_eq!(
            text_of(&raised, &tool, format),
            text_of(&job, &tool, format)
        );
    }
    // and with an empty fixture list, and with no keep-out at all, even with no known top
    let none = RaiseOver {
        keep_out: &[],
        z_top: None,
        ..raise
    };
    assert_eq!(raise_over_fixtures(&job, &none), job);
}

#[test]
fn s15_c7_a_clamp_between_two_real_parts_changes_only_rapids() {
    let tool = Tool::default_with_id("default");
    let mut settings = OperationSettings::new(OpKind::Profile, &tool, 10.0);
    settings.side = curvyo_cnc_core::Side::Outside;
    settings.depth = curvyo_cnc_core::Depth::new(3.0).unwrap();
    let op = JobOperation {
        settings,
        tool: tool.clone(),
        items: vec![
            vec![rect_outline(20.0, 20.0, 40.0, 30.0)],
            vec![rect_outline(90.0, 20.0, 40.0, 30.0)],
        ],
        own_tabs: Vec::new(),
    };
    let job = build_job(&[op], Length::from_mm(150.0), Length::from_mm(5.0));
    // work y = 150 - page y: the parts lie at y 100..130; the clamp is between them
    let clamp = vec![keep_out(
        "clamp",
        vec![[70.0, 90.0], [80.0, 90.0], [80.0, 112.0], [70.0, 112.0]],
        Top::Known(Level::new(20.0).unwrap()),
    )];
    let raise = RaiseOver {
        keep_out: &clamp,
        clearance: Clearance::for_tool(1.5875),
        retract: Level::new(5.0).unwrap(),
        leave_drills: false,
        z_top: Some(Level::new(60.0).unwrap()),
    };
    let raised = raise_over_fixtures(&job, &raise);
    let before = text_of(&job, &tool, OutputFormat::Grbl);
    let after = text_of(&raised, &tool, OutputFormat::Grbl);
    assert_ne!(
        before, after,
        "the rapid between the parts crosses the clamp"
    );
    assert_eq!(non_rapid_lines(&before), non_rapid_lines(&after));
    assert!(
        rapids_of(&after)
            .iter()
            .any(|r| (r.1[2] - 25.0).abs() < 1e-6)
    );
    // the cutting moves of the job in order are the same moves
    let cuts = |j: &CncJob| -> Vec<Move> {
        j.moves
            .iter()
            .filter(|m| m.kind != MoveKind::Rapid)
            .copied()
            .collect()
    };
    assert_eq!(cuts(&job), cuts(&raised));
}

#[test]
fn s15_c8_c11_toolpath_legs_match_the_moves_one_to_one() {
    let mut rng = Rng(99);
    for _ in 0..50 {
        let job = random_job(&mut rng);
        let legs = curvyo_cnc_core::toolpath_legs(&job);
        assert_eq!(legs.len(), job.moves.len());
        let mut at = [0.0, 0.0, 0.0];
        for (leg, m) in legs.iter().zip(&job.moves) {
            assert_eq!([leg.from.x(), leg.from.y(), leg.from.z().get()], at);
            assert_eq!(
                [leg.to.x(), leg.to.y(), leg.to.z().get()],
                [m.to.x(), m.to.y(), m.to.z()]
            );
            assert_eq!(leg.arc.is_some(), m.arc.is_some());
            assert_eq!(leg.kind == CrossKind::Rapid, m.kind == MoveKind::Rapid);
            at = [m.to.x(), m.to.y(), m.to.z()];
        }
    }
}

#[test]
#[ignore = "FINDING: a diagonal rapid that climbs to the hop height is not hopped (hop > max(from, to) test)"]
fn s15_c7_a_diagonal_rapid_climbing_to_the_retract_is_raised_over_the_clamp_first() {
    // The rapid from z -1 to z 5 runs diagonally through a clamp of top 0 (top + 5 = 5, retract 5):
    // it dips below top + 5 inside the keep-out, so it must climb first and then move at 5.
    let (mut job, tool) = base_job();
    job.moves = vec![
        mv(MoveKind::Rapid, [0.0, 50.0, -1.0]),
        mv(MoveKind::Rapid, [100.0, 50.0, 5.0]),
    ];
    for r in &mut job.runs {
        r.first_move = 0;
    }
    let keeps = vec![keep_out(
        "pin",
        vec![[40.0, 40.0], [60.0, 40.0], [60.0, 60.0], [40.0, 60.0]],
        Top::Known(Level::new(0.0).unwrap()),
    )];
    let raise = RaiseOver {
        keep_out: &keeps,
        clearance: Clearance::for_tool(0.0),
        retract: Level::new(5.0).unwrap(),
        leave_drills: false,
        z_top: Some(Level::new(60.0).unwrap()),
    };
    let raised = raise_over_fixtures(&job, &raise);
    let text = text_of(&raised, &tool, OutputFormat::Grbl);
    for (a, b) in rapids_of(&text) {
        let leg = leg_line(a, b, CrossKind::Rapid);
        assert!(
            !oracle(&leg, &keeps[0].footprint, keeps[0].top, 2.0).definite,
            "rapid {a:?} -> {b:?} still dips into the pin's keep-out"
        );
    }
}
