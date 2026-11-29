//! Acceptance tests for the timed-corner extension of `specs/0158-pen-display` slice 5 criterion 5
//! (regular polygons with 7 or 8 corners only when the pen stops at each corner). Written from the
//! criterion before `stroke_shapes/stops.rs` was read, with the tester's OWN model of hand timing
//! (per-side speed profile between corner speed floors, dwell of 0 to 150 ms, uneven corners,
//! mid-side pauses, 60 to 1000 Hz sample rates, jitter, rounded ms clocks, coalesced timestamps),
//! not the implementer's two-thirds power law. Sweeps print a confusion table (run with
//! `--no-capture`); every assertion is about a wrong kind, a panic or an answer that depends on
//! the batch split.
#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_arithmetic,
    dead_code,
    unused,
    missing_docs
)]

use std::collections::BTreeMap;

use curvyo_document_core::{Direction, Document, NodeId, Point, Shape, unpack};
use curvyo_editor_wasm::{Session, Tool};
use curvyo_geometry_core::{DrawnShape, recognise_stroke, recognise_timed_stroke};

type P = (f64, f64);

// ================================================================ rng

#[derive(Clone)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        let mut r = Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03);
        for _ in 0..4 {
            r.next();
        }
        r
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn u(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.u()
    }
    fn gauss(&mut self) -> f64 {
        let (a, b) = (self.u().max(1e-12), self.u());
        (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    }
    fn coin(&mut self) -> bool {
        self.u() < 0.5
    }
}

fn hash(parts: &[&str], n: u64) -> u64 {
    let mut h = 1469598103934665603u64 ^ n;
    for p in parts {
        for b in p.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(1099511628211);
        }
        h = h.wrapping_mul(31).wrapping_add(7);
    }
    h
}

// ================================================================ geometry helpers

fn lerp(a: P, b: P, t: f64) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}
fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Resamples a polyline every `ds` mm; maps `anchors` (indices of the input) to output indices.
fn resample(pts: &[P], ds: f64, anchors: &[usize]) -> (Vec<P>, Vec<usize>) {
    let mut cum = vec![0.0];
    for w in pts.windows(2) {
        cum.push(cum[cum.len() - 1] + dist(w[0], w[1]));
    }
    let total = cum[cum.len() - 1];
    let n = ((total / ds).ceil() as usize).max(2);
    let step = total / n as f64;
    let mut out = Vec::with_capacity(n + 1);
    let mut j = 0;
    for k in 0..=n {
        let s = k as f64 * step;
        while j + 2 < pts.len() && cum[j + 1] < s {
            j += 1;
        }
        let seg = (cum[j + 1] - cum[j]).max(1e-12);
        out.push(lerp(
            pts[j],
            pts[j + 1],
            ((s - cum[j]) / seg).clamp(0.0, 1.0),
        ));
    }
    let idx = anchors
        .iter()
        .map(|&a| ((cum[a] / step).round() as usize).min(n))
        .collect();
    (out, idx)
}

fn smooth(p: &mut Vec<P>, m: usize) {
    if m == 0 {
        return;
    }
    let src = p.clone();
    let n = src.len();
    for i in 0..n {
        let w = m.min(i).min(n - 1 - i);
        let (mut x, mut y) = (0.0, 0.0);
        for q in &src[i - w..=i + w] {
            x += q.0;
            y += q.1;
        }
        let c = (2 * w + 1) as f64;
        p[i] = (x / c, y / c);
    }
}

// ================================================================ ideal strokes

/// A coarse stroke (corner points) with the indices that carry a corner or hesitation spot.
#[derive(Clone)]
struct Ideal {
    coarse: Vec<P>,
    anchors: Vec<usize>,
    /// Hand rounding of the corners, mm (moving-average half window).
    round_mm: f64,
    wob_mm: f64,
}

fn poly_verts(n: usize, r: f64, rot: f64, rjit: f64, ajit: f64, rng: &mut Rng) -> Vec<P> {
    loop {
        let v: Vec<P> = (0..n)
            .map(|i| {
                let a = rot
                    + std::f64::consts::TAU * i as f64 / n as f64
                    + rng.gauss() * ajit.to_radians();
                let rr = r * (1.0 + rng.gauss() * rjit);
                (120.0 + rr * a.cos(), 90.0 + rr * a.sin())
            })
            .collect();
        let sides: Vec<f64> = (0..n).map(|i| dist(v[i], v[(i + 1) % n])).collect();
        let mean = sides.iter().sum::<f64>() / n as f64;
        if sides.iter().all(|s| (s / mean - 1.0).abs() <= 0.12) {
            return v;
        }
    }
}

/// A closed polygon stroke: starts at a corner, ends with a small overshoot or gap.
fn closed_poly(v: &[P], round_mm: f64, wob_mm: f64, rng: &mut Rng) -> Ideal {
    let n = v.len();
    let k0 = (rng.u() * n as f64) as usize % n;
    let dir = if rng.coin() { 1 } else { n - 1 };
    let ordered: Vec<P> = (0..n).map(|i| v[(k0 + dir * i) % n]).collect();
    let mut coarse = ordered.clone();
    coarse.push(ordered[0]);
    let e = rng.range(-0.08, 0.12);
    if e > 0.0 {
        coarse.push(lerp(ordered[0], ordered[1], e));
    } else {
        let last = coarse.len() - 1;
        coarse[last] = lerp(ordered[0], ordered[n - 1], -e);
    }
    let anchors = (0..=n).collect();
    Ideal {
        coarse,
        anchors,
        round_mm,
        wob_mm,
    }
}

fn open_poly(v: &[P], round_mm: f64) -> Ideal {
    Ideal {
        coarse: v.to_vec(),
        anchors: (0..v.len()).collect(),
        round_mm,
        wob_mm: 0.0,
    }
}

/// A closed curve given by a function of the turn t in [0,1); anchors at the given fractions.
fn closed_curve(f: impl Fn(f64) -> P, start: f64, marks: &[f64], over: f64, wob_mm: f64) -> Ideal {
    let n = 720;
    let coarse: Vec<P> = (0..=n)
        .map(|i| f(start + over.max(1.0) * i as f64 / n as f64 * (1.0 + (over - 1.0).max(0.0))))
        .collect();
    let anchors: Vec<usize> = marks
        .iter()
        .map(|m| ((m.rem_euclid(1.0) * n as f64).round() as usize).min(n))
        .collect();
    Ideal {
        coarse,
        anchors,
        round_mm: 0.0,
        wob_mm,
    }
}

// ================================================================ timing model

#[derive(Clone, Copy)]
struct Stop {
    idx: usize,
    f: f64,
    dwell: f64,
}

#[derive(Clone, Copy)]
struct Rate {
    hz: f64,
    jit_frac: f64,
    round_ms: bool,
    coalesce: usize,
    still_jit: f64,
}

const R125: Rate = Rate {
    hz: 125.0,
    jit_frac: 0.15,
    round_ms: false,
    coalesce: 1,
    still_jit: 0.0,
};

fn rate(hz: f64) -> Rate {
    Rate { hz, ..R125 }
}

struct Rendered {
    tips: Vec<P>,
    times: Vec<f64>,
    /// Time of the last sample.
    end: f64,
}

/// Renders an ideal stroke with the stops through the hand model.
fn render(
    ideal: &Ideal,
    stops_in: &[Stop],
    cruise: f64,
    exponent: f64,
    noise: f64,
    rt: Rate,
    rng: &mut Rng,
) -> Rendered {
    let ds = 0.25;
    let (mut pos, anchor_idx) = resample(&ideal.coarse, ds, &ideal.anchors);
    let n = pos.len();
    // stops are given by anchor number; map to dense index
    let mut stops: Vec<Stop> = stops_in
        .iter()
        .map(|s| Stop {
            idx: anchor_idx[s.idx],
            ..*s
        })
        .filter(|s| s.idx > 2 && s.idx + 3 < n)
        .collect();
    stops.push(Stop {
        idx: 0,
        f: rng.range(0.3, 0.8),
        dwell: 0.0,
    });
    stops.push(Stop {
        idx: n - 1,
        f: rng.range(0.3, 0.8),
        dwell: 0.0,
    });
    stops.sort_by_key(|s| s.idx);
    stops.dedup_by_key(|s| s.idx);
    // timeline (ms per dense index), speed from the per-side profile
    let mut tab_t = Vec::with_capacity(n + stops.len());
    let mut tab_p = Vec::with_capacity(n + stops.len());
    let mut t = 0.0;
    let ph = rng.range(0.0, 6.28);
    let mut seg = 0;
    // the hand's rounding of the corners acts on positions only
    smooth(&mut pos, (ideal.round_mm / ds).round() as usize);
    // wobble
    if ideal.wob_mm > 0.0 {
        let p1 = rng.range(0.0, 6.28);
        let p2 = rng.range(0.0, 6.28);
        let p3 = rng.range(0.0, 6.28);
        let p4 = rng.range(0.0, 6.28);
        for (k, p) in pos.iter_mut().enumerate() {
            let s = k as f64 / n as f64;
            p.0 += ideal.wob_mm
                * ((std::f64::consts::TAU * 3.1 * s + p1).sin()
                    + 0.5 * (std::f64::consts::TAU * 7.3 * s + p2).sin());
            p.1 += ideal.wob_mm
                * ((std::f64::consts::TAU * 2.7 * s + p3).sin()
                    + 0.5 * (std::f64::consts::TAU * 6.1 * s + p4).sin());
        }
    }
    for k in 0..n {
        while seg + 1 < stops.len() - 1 && stops[seg + 1].idx <= k {
            seg += 1;
        }
        let (a, b) = (stops[seg], stops[seg + 1]);
        let u = ((k as f64 - a.idx as f64) / (b.idx - a.idx).max(1) as f64).clamp(0.0, 1.0);
        let floor = a.f + (b.f - a.f) * u;
        let mut g =
            floor + (1.0 - floor) * (std::f64::consts::PI * u).sin().max(0.0).powf(exponent);
        g *= 1.0 + noise * (k as f64 * 0.05 + ph).sin();
        let g = g.max(0.015);
        tab_t.push(t);
        tab_p.push(pos[k]);
        t += ds * 1000.0 / (cruise * g);
        if let Some(s) = stops.iter().find(|s| s.idx == k) {
            if s.dwell > 0.0 {
                tab_t.push(t);
                tab_p.push(pos[k]);
                t += s.dwell;
            }
        }
    }
    tab_t.push(t);
    tab_p.push(pos[n - 1]);
    let total = t;
    // sampling
    let period = 1000.0 / rt.hz;
    let t0 = 1_000_000.0 + (rng.u() * 1000.0).floor();
    let mut tips = Vec::new();
    let mut times = Vec::new();
    let mut i = 0usize;
    loop {
        let mut ts = i as f64 * period + rng.range(-rt.jit_frac, rt.jit_frac) * period;
        ts = ts.clamp(0.0, total);
        let prev = times.last().map_or(-1.0, |x: &f64| x - t0);
        if i > 0 && ts <= prev {
            ts = times[times.len() - 1] - t0 + 0.01;
        }
        let last = ts >= total || i as f64 * period > total;
        let ts = if last { total } else { ts };
        let j = tab_t
            .partition_point(|&x| x <= ts)
            .clamp(1, tab_t.len() - 1);
        let w = (tab_t[j] - tab_t[j - 1]).max(1e-12);
        let mut p = lerp(
            tab_p[j - 1],
            tab_p[j],
            ((ts - tab_t[j - 1]) / w).clamp(0.0, 1.0),
        );
        if rt.still_jit > 0.0 {
            p.0 += rng.gauss() * rt.still_jit;
            p.1 += rng.gauss() * rt.still_jit;
        }
        tips.push(p);
        times.push(t0 + ts);
        if last {
            break;
        }
        i += 1;
    }
    if rt.coalesce > 1 {
        let m = times.len();
        for g in (0..m).step_by(rt.coalesce) {
            let hi = (g + rt.coalesce).min(m);
            let tl = times[hi - 1];
            for q in g..hi {
                times[q] = tl;
            }
        }
    }
    if rt.round_ms {
        for q in &mut times {
            *q = q.round();
        }
        for i in 1..times.len() {
            if times[i] < times[i - 1] {
                times[i] = times[i - 1];
            }
        }
    }
    let end = times[times.len() - 1];
    Rendered { tips, times, end }
}

// ================================================================ patterns

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pat {
    Even,
    Mild,
    Sharp,
    ZeroDwell,
    Mixed,
    Moderate,
    Some5,
    AllButOne,
    SlowCareful,
    Fast,
    SharpMid,
    EvenMid,
    Edge,
}

impl Pat {
    fn name(self) -> &'static str {
        match self {
            Pat::Even => "even",
            Pat::Mild => "mild",
            Pat::Sharp => "sharp",
            Pat::ZeroDwell => "nodwell",
            Pat::Mixed => "mixed",
            Pat::Moderate => "moderate",
            Pat::Some5 => "some5",
            Pat::AllButOne => "all-1",
            Pat::SlowCareful => "slow",
            Pat::Fast => "fast",
            Pat::SharpMid => "sharp+mid",
            Pat::EvenMid => "even+mid",
            Pat::Edge => "edge",
        }
    }
}

const ALL_PATS: [Pat; 13] = [
    Pat::Even,
    Pat::Mild,
    Pat::Sharp,
    Pat::ZeroDwell,
    Pat::Mixed,
    Pat::Moderate,
    Pat::Some5,
    Pat::AllButOne,
    Pat::SlowCareful,
    Pat::Fast,
    Pat::SharpMid,
    Pat::EvenMid,
    Pat::Edge,
];

/// Stops for the anchors 1..last-1 (the ends are handled by the renderer); returns (stops,
/// cruise mm/s, exponent, noise).
fn pattern_stops(
    pat: Pat,
    anchors: usize,
    include_last: bool,
    side_mm: f64,
    rng: &mut Rng,
) -> (Vec<Stop>, f64, f64, f64) {
    let inner: Vec<usize> = (1..if include_last {
        anchors
    } else {
        anchors.saturating_sub(1)
    })
        .collect();
    let mut stops = Vec::new();
    let mut cruise = rng.range(120.0, 450.0);
    let exponent = rng.range(0.5, 1.0);
    let mut noise = 0.05;
    let mut skip: Option<usize> = None;
    let mut some: Vec<usize> = Vec::new();
    if pat == Pat::Some5 || pat == Pat::AllButOne {
        let want = if pat == Pat::Some5 {
            5.min(inner.len())
        } else {
            inner.len().saturating_sub(1)
        };
        let mut pool = inner.clone();
        while some.len() < want && !pool.is_empty() {
            some.push(pool.swap_remove((rng.u() * pool.len() as f64) as usize % pool.len()));
        }
    }
    if pat == Pat::SlowCareful {
        cruise = rng.range(35.0, 60.0);
    }
    if pat == Pat::Fast {
        cruise = side_mm / 0.030;
    }
    for &a in &inner {
        let sharp = Stop {
            idx: a,
            f: rng.range(0.02, 0.2),
            dwell: rng.range(40.0, 150.0),
        };
        let mild = Stop {
            idx: a,
            f: rng.range(0.55, 0.85),
            dwell: 0.0,
        };
        let s = match pat {
            Pat::Even | Pat::EvenMid => Stop {
                idx: a,
                f: 1.0,
                dwell: 0.0,
            },
            Pat::Mild => mild,
            Pat::Sharp | Pat::SharpMid => sharp,
            Pat::ZeroDwell => Stop {
                idx: a,
                f: rng.range(0.05, 0.35),
                dwell: 0.0,
            },
            Pat::Mixed => {
                if rng.coin() {
                    sharp
                } else {
                    Stop {
                        idx: a,
                        f: rng.range(0.6, 0.9),
                        dwell: 0.0,
                    }
                }
            }
            Pat::Moderate => Stop {
                idx: a,
                f: rng.range(0.25, 0.45),
                dwell: rng.range(0.0, 30.0),
            },
            Pat::Some5 | Pat::AllButOne => {
                if some.contains(&a) {
                    sharp
                } else {
                    mild
                }
            }
            Pat::SlowCareful => Stop {
                idx: a,
                f: rng.range(0.3, 0.6),
                dwell: rng.range(0.0, 60.0),
            },
            Pat::Fast => Stop {
                idx: a,
                f: rng.range(0.1, 0.4),
                dwell: rng.range(0.0, 10.0),
            },
            Pat::Edge => Stop {
                idx: a,
                f: rng.range(0.4, 0.6),
                dwell: 0.0,
            },
        };
        stops.push(s);
    }
    (stops, cruise, exponent, noise)
}

// ================================================================ generators

#[derive(Clone, Copy, PartialEq, Debug)]
enum Expect {
    /// Path, or the polygon with this many corners.
    Poly(usize),
    /// Always a path (a wrong kind is a defect).
    PathOnly,
    /// The answer of the untimed recogniser, whatever it is.
    Keep,
    /// The untimed answer, or this label (the true shape, a gain from the times).
    Truth(&'static str),
}

struct Gen {
    name: &'static str,
    expect: Expect,
    wobbly: bool,
    build: fn(bool, &mut Rng) -> Ideal,
    /// Mid-side pauses use sides this long (mm), for the Fast pattern.
    side_mm: f64,
}

fn poly_gen(n: usize, wobbly: bool, rng: &mut Rng) -> Ideal {
    let r = rng.range(18.0, 40.0);
    let rot = rng.range(0.0, 6.28);
    let (rj, aj, round, wob) = if wobbly {
        (0.03, 2.0, rng.range(0.8, 2.2), 0.25)
    } else {
        (0.0, 0.0, rng.range(0.0, 0.4), 0.0)
    };
    let v = poly_verts(n, r, rot, rj, aj, rng);
    closed_poly(&v, round, wob, rng)
}

fn irregular(n: usize, spread: f64, rng: &mut Rng) -> Ideal {
    let r = rng.range(20.0, 40.0);
    let rot = rng.range(0.0, 6.28);
    let v: Vec<P> = (0..n)
        .map(|i| {
            let a = rot
                + std::f64::consts::TAU * i as f64 / n as f64
                + rng.range(-spread, spread) * 0.5;
            let rr = r * rng.range(1.0 - spread, 1.0 + spread * 0.5);
            (120.0 + rr * a.cos(), 90.0 + rr * a.sin())
        })
        .collect();
    closed_poly(&v, rng.range(0.0, 1.0), 0.15, rng)
}

fn gens() -> Vec<Gen> {
    macro_rules! g {
        ($name:expr, $exp:expr, $side:expr, $b:expr) => {
            Gen {
                name: $name,
                expect: $exp,
                wobbly: false,
                side_mm: $side,
                build: $b,
            }
        };
    }
    vec![
        g!("hept-clean", Expect::Poly(7), 30.0, |_, r| poly_gen(
            7, false, r
        )),
        g!("hept-wobbly", Expect::Poly(7), 30.0, |_, r| poly_gen(
            7, true, r
        )),
        g!("oct-clean", Expect::Poly(8), 25.0, |_, r| poly_gen(
            8, false, r
        )),
        g!("oct-wobbly", Expect::Poly(8), 25.0, |_, r| poly_gen(
            8, true, r
        )),
        g!("nonagon", Expect::PathOnly, 20.0, |w, r| poly_gen(9, w, r)),
        g!("nonagon-w", Expect::PathOnly, 20.0, |_, r| poly_gen(
            9, true, r
        )),
        g!("decagon", Expect::PathOnly, 18.0, |_, r| poly_gen(
            10, false, r
        )),
        g!("12-gon", Expect::PathOnly, 14.0, |_, r| poly_gen(
            12, true, r
        )),
        g!("tri", Expect::Truth("poly3"), 50.0, |_, r| poly_gen(
            3, true, r
        )),
        g!("penta", Expect::Truth("poly5"), 30.0, |_, r| poly_gen(
            5, true, r
        )),
        g!("hexa", Expect::Truth("poly6"), 30.0, |_, r| poly_gen(
            6, true, r
        )),
        g!("tri-clean", Expect::Truth("poly3"), 50.0, |_, r| poly_gen(
            3, false, r
        )),
        g!(
            "penta-clean",
            Expect::Truth("poly5"),
            30.0,
            |_, r| poly_gen(5, false, r)
        ),
        g!("hexa-clean", Expect::Truth("poly6"), 30.0, |_, r| poly_gen(
            6, false, r
        )),
        g!("square", Expect::Truth("rectangle"), 40.0, |_, r| poly_gen(
            4, true, r
        )),
        // curves
        g!("circle", Expect::Keep, 25.0, |_, r| circle_ideal(1.0, r)),
        g!("ellipse1.3", Expect::Keep, 25.0, |_, r| circle_ideal(
            1.3, r
        )),
        g!("ellipse1.8", Expect::Keep, 25.0, |_, r| circle_ideal(
            1.8, r
        )),
        g!("rounded-sq", Expect::Keep, 30.0, |_, r| rounded_sq(r)),
        g!("stadium", Expect::Keep, 30.0, |_, r| stadium(r)),
        g!("star5", Expect::Keep, 20.0, |_, r| star_ideal(5, r)),
        g!("star4", Expect::Keep, 20.0, |_, r| star_ideal(4, r)),
        g!("star6", Expect::Keep, 20.0, |_, r| star_ideal(6, r)),
        g!("star7", Expect::Keep, 15.0, |_, r| star_ideal(7, r)),
        // negatives
        g!("irr-hept", Expect::PathOnly, 30.0, |_, r| irregular(
            7, 0.45, r
        )),
        g!("irr-oct", Expect::PathOnly, 25.0, |_, r| irregular(
            8, 0.45, r
        )),
        g!("irr-oct2", Expect::PathOnly, 25.0, |_, r| irregular(
            8, 0.3, r
        )),
        g!("letter-M", Expect::PathOnly, 20.0, |_, r| letter(
            &[(0., 40.), (0., 0.), (20., 25.), (40., 0.), (40., 40.)],
            r
        )),
        g!("letter-W", Expect::PathOnly, 20.0, |_, r| letter(
            &[(0., 0.), (10., 40.), (20., 10.), (30., 40.), (40., 0.)],
            r
        )),
        g!("letter-N", Expect::PathOnly, 20.0, |_, r| letter(
            &[(0., 40.), (0., 0.), (30., 40.), (30., 0.)],
            r
        )),
        g!("letter-Z", Expect::PathOnly, 20.0, |_, r| letter(
            &[(0., 0.), (35., 0.), (0., 40.), (35., 40.)],
            r
        )),
        g!("zigzag7", Expect::PathOnly, 20.0, |_, r| letter(
            &[
                (0., 0.),
                (12., 30.),
                (24., 0.),
                (36., 30.),
                (48., 0.),
                (60., 30.),
                (72., 0.),
                (84., 30.)
            ],
            r
        )),
        g!("digit-4", Expect::PathOnly, 20.0, |_, r| letter(
            &[(30., 40.), (30., 0.), (0., 28.), (40., 28.)],
            r
        )),
        g!("digit-7", Expect::PathOnly, 20.0, |_, r| letter(
            &[(0., 0.), (35., 0.), (10., 40.)],
            r
        )),
        g!("digit-8", Expect::PathOnly, 20.0, |_, r| digit8(r)),
        g!("S", Expect::PathOnly, 20.0, |_, r| s_curve(r)),
        g!("heart", Expect::PathOnly, 20.0, |_, r| heart(r)),
        g!("spiral", Expect::PathOnly, 20.0, |_, r| spiral(r)),
        g!("house", Expect::PathOnly, 25.0, |_, r| letter_closed(
            &[(0., 20.), (0., 60.), (50., 60.), (50., 20.), (25., 0.)],
            r
        )),
        g!("L-shape", Expect::PathOnly, 25.0, |_, r| letter_closed(
            &[
                (0., 0.),
                (20., 0.),
                (20., 40.),
                (50., 40.),
                (50., 60.),
                (0., 60.)
            ],
            r
        )),
        g!("plus12", Expect::PathOnly, 15.0, |_, r| letter_closed(
            &[
                (15., 0.),
                (30., 0.),
                (30., 15.),
                (45., 15.),
                (45., 30.),
                (30., 30.),
                (30., 45.),
                (15., 45.),
                (15., 30.),
                (0., 30.),
                (0., 15.),
                (15., 15.)
            ],
            r
        )),
        g!("dent-oct", Expect::PathOnly, 25.0, |_, r| dent_oct(r)),
        g!("trapezoid", Expect::PathOnly, 30.0, |_, r| letter_closed(
            &[(10., 0.), (50., 0.), (60., 40.), (0., 40.)],
            r
        )),
        g!("pentagram", Expect::PathOnly, 30.0, |_, r| pentagram(r)),
        g!("D-shape", Expect::PathOnly, 30.0, |_, r| d_shape(r)),
    ]
}

fn marks_n(n: usize, phase: f64) -> Vec<f64> {
    (0..n).map(|i| phase + i as f64 / n as f64).collect()
}

fn circle_ideal(ratio: f64, rng: &mut Rng) -> Ideal {
    let r = rng.range(18.0, 36.0);
    let rot = rng.range(0.0, 3.14);
    let phase = rng.u();
    let (c, s) = (rot.cos(), rot.sin());
    let f = move |t: f64| {
        let a = std::f64::consts::TAU * t;
        let (x, y) = (r * ratio * a.cos(), r * a.sin());
        (120.0 + x * c - y * s, 90.0 + x * s + y * c)
    };
    // marks are placed by the pattern code through `circle_marks`; start with 8 even points
    closed_curve(f, phase, &marks_n(8, 0.0), 1.04, 0.2)
}

fn rounded_sq(rng: &mut Rng) -> Ideal {
    let a = rng.range(30.0, 60.0);
    let rr = a * rng.range(0.15, 0.3);
    rounded_rect(a, a, rr, rng)
}

fn stadium(rng: &mut Rng) -> Ideal {
    let h = rng.range(20.0, 35.0);
    let w = h * rng.range(1.6, 2.6);
    rounded_rect(w, h, h / 2.0, rng)
}

fn rounded_rect(w: f64, h: f64, r: f64, rng: &mut Rng) -> Ideal {
    let (cx, cy) = (120.0, 90.0);
    let mut pts = Vec::new();
    let mut marks = Vec::new();
    let corners = [
        (cx + w / 2.0 - r, cy - h / 2.0 + r, -90.0),
        (cx + w / 2.0 - r, cy + h / 2.0 - r, 0.0),
        (cx - w / 2.0 + r, cy + h / 2.0 - r, 90.0),
        (cx - w / 2.0 + r, cy - h / 2.0 + r, 180.0),
    ];
    for (i, (x, y, a0)) in corners.iter().enumerate() {
        for k in 0..=12 {
            let a = (a0 + 90.0 * k as f64 / 12.0_f64).to_radians();
            pts.push((x + r * a.cos(), y + r * a.sin()));
            if k == 6 {
                marks.push(pts.len() - 1);
            }
        }
    }
    let first = pts[0];
    pts.push(first);
    let more = lerp(pts[0], pts[1], 3.0);
    pts.push(more);
    Ideal {
        coarse: pts,
        anchors: marks,
        round_mm: 0.0,
        wob_mm: 0.2,
    }
}

fn star_ideal(points: usize, rng: &mut Rng) -> Ideal {
    let r = rng.range(25.0, 40.0);
    let inner = r * rng.range(0.38, 0.5);
    let rot = rng.range(0.0, 6.28);
    let v: Vec<P> = (0..2 * points)
        .map(|i| {
            let a = rot + std::f64::consts::PI * i as f64 / points as f64;
            let rr = if i % 2 == 0 { r } else { inner };
            (120.0 + rr * a.cos(), 90.0 + rr * a.sin())
        })
        .collect();
    closed_poly(&v, rng.range(0.0, 1.0), 0.15, rng)
}

fn letter(v: &[P], rng: &mut Rng) -> Ideal {
    let k = rng.range(0.7, 1.3);
    let pts: Vec<P> = v.iter().map(|p| (80.0 + p.0 * k, 70.0 + p.1 * k)).collect();
    open_poly(&pts, rng.range(0.2, 1.2))
}

fn letter_closed(v: &[P], rng: &mut Rng) -> Ideal {
    let k = rng.range(0.7, 1.2);
    let pts: Vec<P> = v.iter().map(|p| (90.0 + p.0 * k, 60.0 + p.1 * k)).collect();
    closed_poly(&pts, rng.range(0.3, 1.2), 0.15, rng)
}

fn dent_oct(rng: &mut Rng) -> Ideal {
    let r = rng.range(25.0, 38.0);
    let v: Vec<P> = (0..8)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / 8.0;
            let rr = if i == 3 { r * 0.55 } else { r };
            (120.0 + rr * a.cos(), 90.0 + rr * a.sin())
        })
        .collect();
    closed_poly(&v, 0.5, 0.15, rng)
}

fn pentagram(rng: &mut Rng) -> Ideal {
    let r = rng.range(25.0, 40.0);
    let v: Vec<P> = (0..5)
        .map(|i| {
            let a = -1.5708 + std::f64::consts::TAU * (2 * i) as f64 / 5.0;
            (120.0 + r * a.cos(), 90.0 + r * a.sin())
        })
        .collect();
    closed_poly(&v, 0.5, 0.15, rng)
}

fn d_shape(rng: &mut Rng) -> Ideal {
    let r = rng.range(18.0, 30.0);
    let mut pts = vec![(120.0, 90.0 - r)];
    for k in 0..=24 {
        let a = -1.5708 + std::f64::consts::PI * k as f64 / 24.0;
        pts.push((120.0 + r * a.cos(), 90.0 + r * a.sin()));
    }
    pts.push((120.0, 90.0 - r));
    pts.push((120.0, 90.0 - r + 4.0));
    Ideal {
        coarse: pts,
        anchors: vec![0, 1, 13, 25, 26, 27],
        round_mm: 0.0,
        wob_mm: 0.15,
    }
}

fn digit8(rng: &mut Rng) -> Ideal {
    let k = rng.range(0.8, 1.3);
    let f = move |t: f64| {
        let a = std::f64::consts::TAU * t;
        (
            100.0 + 12.0 * k * a.sin(),
            70.0 + 20.0 * k * (0.5 - 0.5 * (2.0 * a).sin().abs() * 0.0) * a.cos() * 0.0
                + 20.0 * k * (a.sin() * a.cos()),
        )
    };
    // Lemniscate-like figure of eight: x = sin t, y = sin t cos t (scaled)
    let pts: Vec<P> = (0..=240)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / 240.0;
            (
                100.0 + 14.0 * k * a.sin(),
                70.0 + 30.0 * k * a.sin() * a.cos(),
            )
        })
        .collect();
    Ideal {
        coarse: pts,
        anchors: vec![0, 30, 60, 90, 120, 150, 180, 210, 240],
        round_mm: 0.0,
        wob_mm: 0.15,
    }
}

fn s_curve(rng: &mut Rng) -> Ideal {
    let k = rng.range(0.8, 1.3);
    let pts: Vec<P> = (0..=120)
        .map(|i| {
            let t = i as f64 / 120.0;
            let a = std::f64::consts::PI * (t * 2.0 - 0.5);
            (
                100.0 + 14.0 * k * (a.sin() * if t < 0.5 { 1.0 } else { -1.0 }),
                60.0 + 40.0 * k * t,
            )
        })
        .collect();
    Ideal {
        coarse: pts,
        anchors: vec![0, 20, 40, 60, 80, 100, 120],
        round_mm: 0.0,
        wob_mm: 0.15,
    }
}

fn heart(rng: &mut Rng) -> Ideal {
    let k = rng.range(1.0, 1.8);
    let n = 400;
    let pts: Vec<P> = (0..=n)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            let x = 16.0 * t.sin().powi(3);
            let y =
                13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            (120.0 + x * k, 90.0 - y * k)
        })
        .collect();
    // cusp at t=0, lobe tops, bottom tip at t=pi
    Ideal {
        coarse: pts,
        anchors: vec![0, 60, 100, 200, 300, 340, 400],
        round_mm: 0.0,
        wob_mm: 0.15,
    }
}

fn spiral(rng: &mut Rng) -> Ideal {
    let k = rng.range(0.8, 1.3);
    let n = 600;
    let pts: Vec<P> = (0..=n)
        .map(|i| {
            let t = 3.0 * std::f64::consts::TAU * i as f64 / n as f64;
            let r = (3.0 + 2.2 * t) * k;
            (120.0 + r * t.cos(), 90.0 + r * t.sin())
        })
        .collect();
    Ideal {
        coarse: pts,
        anchors: vec![0, 100, 200, 300, 400, 500, 600],
        round_mm: 0.0,
        wob_mm: 0.1,
    }
}

// ================================================================ labels and trials

fn lab(d: &Option<DrawnShape>) -> String {
    match d {
        None => "path".into(),
        Some(DrawnShape::Polygon { points, .. }) => format!("poly{points}"),
        Some(DrawnShape::Ellipse { rx, ry, .. }) => {
            if (rx.as_mm() - ry.as_mm()).abs() < 1e-9 {
                "circle".into()
            } else {
                "ellipse".into()
            }
        }
        Some(o) => o.kind_name().to_string(),
    }
}

fn pts_of(t: &[P]) -> Vec<Point> {
    t.iter().map(|&(x, y)| Point::new(x, y)).collect()
}

struct Out {
    tips: Vec<P>,
    times: Vec<f64>,
    end: f64,
    timed: String,
    untimed: String,
}

fn run_trial(g: &Gen, pat: Pat, rt: Rate, seed: u64) -> Out {
    let mut rng = Rng::new(seed);
    let ideal = (g.build)(g.wobbly, &mut rng);
    let (stops, cruise, exp, noise) = pattern_stops(
        pat,
        ideal.anchors.len(),
        ideal
            .anchors
            .last()
            .is_some_and(|&a| a + 1 < ideal.coarse.len()),
        g.side_mm,
        &mut rng,
    );
    let mut stops = stops;
    if matches!(pat, Pat::SharpMid | Pat::EvenMid) {
        // a pause in the middle of a side: between two anchors, as an extra stop at a new anchor
        // (anchor numbers index `ideal.anchors`, so the mid pause is a dense stop handled below)
    }
    let mut ideal = ideal;
    if matches!(pat, Pat::SharpMid | Pat::EvenMid) && ideal.coarse.len() >= 4 {
        // insert a point in the middle of a random segment as a new anchor
        let seg = (rng.u() * (ideal.coarse.len() - 1) as f64) as usize % (ideal.coarse.len() - 1);
        let mid = lerp(ideal.coarse[seg], ideal.coarse[seg + 1], 0.5);
        ideal.coarse.insert(seg + 1, mid);
        for a in &mut ideal.anchors {
            if *a > seg {
                *a += 1;
            }
        }
        ideal.anchors.push(seg + 1);
        stops = pattern_stops_again(&stops, ideal.anchors.len() - 1);
        stops.push(Stop {
            idx: ideal.anchors.len() - 1,
            f: 0.05,
            dwell: rng.range(60.0, 150.0),
        });
    }
    let r = render(&ideal, &stops, cruise, exp, noise, rt, &mut rng);
    let tips = pts_of(&r.tips);
    let timed = lab(&recognise_timed_stroke(&tips, &r.times));
    let untimed = lab(&recognise_stroke(&tips));
    Out {
        tips: r.tips,
        times: r.times,
        end: r.end,
        timed,
        untimed,
    }
}

/// Stops are keyed by anchor number; the mid-pause anchor was appended last, so numbers stay.
fn pattern_stops_again(s: &[Stop], _n: usize) -> Vec<Stop> {
    s.to_vec()
}

#[derive(Default)]
struct Cell {
    labels: BTreeMap<String, usize>,
}

struct Wrong {
    gname: &'static str,
    pat: &'static str,
    hz: f64,
    seed: u64,
    timed: String,
    untimed: String,
    why: &'static str,
}

fn is_wrong(expect: Expect, o: &Out) -> Option<&'static str> {
    match expect {
        Expect::Poly(n) => {
            let ok = o.timed == "path" || o.timed == format!("poly{n}");
            if ok {
                None
            } else {
                Some("wrong kind for a polygon with 7 or 8 corners")
            }
        }
        Expect::PathOnly => {
            if o.timed == "path" {
                None
            } else if o.timed == o.untimed {
                Some("(untimed already says so) kind where a path is expected")
            } else {
                Some("timing created a kind on a path-only shape")
            }
        }
        Expect::Truth(t) => {
            if o.timed == o.untimed {
                None
            } else if o.timed == t && (o.untimed == "path" || o.untimed == t) {
                None
            } else if o.timed == "path" {
                Some("timing lost the true kind the untimed answer had")
            } else {
                Some("timing changed the kind")
            }
        }
        Expect::Keep => {
            if o.timed == o.untimed {
                None
            } else if o.untimed == "path" {
                Some("timing created a kind where the untimed answer is a path")
            } else if o.timed == "path" {
                Some("timing lost a kind the untimed answer had")
            } else {
                Some("timing changed the kind")
            }
        }
    }
}

fn sweep(
    gens: &[Gen],
    pats: &[Pat],
    rt: Rate,
    trials: usize,
    wrong: &mut Vec<Wrong>,
    quiet: bool,
) -> BTreeMap<(String, String), Cell> {
    let mut table = BTreeMap::new();
    for g in gens {
        for &pat in pats {
            let mut cell = Cell::default();
            for i in 0..trials {
                let seed = hash(&[g.name, pat.name(), &format!("{}", rt.hz)], i as u64);
                let o = run_trial(g, pat, rt, seed);
                *cell.labels.entry(o.timed.clone()).or_default() += 1;
                if let Some(why) = is_wrong(g.expect, &o) {
                    wrong.push(Wrong {
                        gname: g.name,
                        pat: pat.name(),
                        hz: rt.hz,
                        seed,
                        timed: o.timed.clone(),
                        untimed: o.untimed.clone(),
                        why,
                    });
                }
            }
            if !quiet {
                println!(
                    "TABLE {:<12} {:<10} {:>4.0}Hz  {:?}",
                    g.name,
                    pat.name(),
                    rt.hz,
                    cell.labels
                );
            }
            table.insert((g.name.to_string(), pat.name().to_string()), cell);
        }
    }
    table
}

fn report_wrong(wrong: &[Wrong]) {
    for w in wrong {
        println!(
            "WRONG gen={} pat={} hz={} seed={} timed={} untimed={} :: {}",
            w.gname, w.pat, w.hz, w.seed, w.timed, w.untimed, w.why
        );
    }
}

fn by(name: &str) -> Gen {
    gens().into_iter().find(|g| g.name == name).unwrap()
}

// ================================================================ tests: sweeps

#[test]
fn t01_confusion_table_all_shapes_all_patterns_125hz() {
    let mut wrong = Vec::new();
    let _ = sweep(&gens(), &ALL_PATS, R125, 24, &mut wrong, false);
    report_wrong(&wrong);
    // timing never creates a kind, never changes one; 7/8 only become their own polygon
    let real: Vec<&Wrong> = wrong
        .iter()
        .filter(|w| !w.why.starts_with("(untimed"))
        .collect();
    println!("T01 wrong total {} (real {})", wrong.len(), real.len());
    assert!(real.is_empty(), "wrong conversions, see WRONG lines");
}

#[test]
fn t02_sample_rates_and_clock_artifacts() {
    let gs: Vec<Gen> = gens()
        .into_iter()
        .filter(|g| {
            matches!(
                g.name,
                "oct-wobbly" | "hept-wobbly" | "circle" | "nonagon" | "letter-M" | "rounded-sq"
            )
        })
        .collect();
    let pats = [Pat::Even, Pat::Sharp, Pat::Mixed, Pat::ZeroDwell, Pat::Fast];
    let mut wrong = Vec::new();
    for rt in [
        rate(60.0),
        rate(125.0),
        rate(200.0),
        rate(266.0),
        Rate {
            round_ms: true,
            ..rate(266.0)
        },
        Rate {
            round_ms: true,
            coalesce: 4,
            ..rate(1000.0)
        },
        Rate {
            coalesce: 3,
            ..rate(200.0)
        },
        Rate {
            still_jit: 0.01,
            ..rate(200.0)
        },
        Rate {
            jit_frac: 0.45,
            round_ms: true,
            ..rate(125.0)
        },
    ] {
        println!(
            "RATE hz={} round={} coalesce={} stilljit={} jit={}",
            rt.hz, rt.round_ms, rt.coalesce, rt.still_jit, rt.jit_frac
        );
        let _ = sweep(&gs, &pats, rt, 24, &mut wrong, false);
    }
    report_wrong(&wrong);
    let real: Vec<&Wrong> = wrong
        .iter()
        .filter(|w| !w.why.starts_with("(untimed"))
        .collect();
    assert!(real.is_empty(), "wrong conversions under clock artifacts");
}

#[test]
fn t03_recall_for_7_and_8_corners_under_my_timing_models() {
    // 96 strokes per cell, as the implementer's table
    for (gname, label) in [
        ("hept-clean", "poly7"),
        ("hept-wobbly", "poly7"),
        ("oct-clean", "poly8"),
        ("oct-wobbly", "poly8"),
    ] {
        let g = by(gname);
        for pat in [
            Pat::Sharp,
            Pat::ZeroDwell,
            Pat::Mixed,
            Pat::Moderate,
            Pat::Some5,
            Pat::AllButOne,
            Pat::Even,
            Pat::Mild,
            Pat::Fast,
            Pat::SlowCareful,
            Pat::Edge,
            Pat::SharpMid,
            Pat::EvenMid,
        ] {
            let mut hit = 0;
            for i in 0..96 {
                let seed = hash(&[g.name, pat.name(), "recall"], i);
                let o = run_trial(&g, pat, R125, seed);
                if o.timed == label {
                    hit += 1;
                }
            }
            println!("RECALL {gname:<12} {:<10} {hit:>2}/96", pat.name());
        }
    }
}

#[test]
fn t04_even_speed_heptagon_and_octagon_always_stay_paths() {
    let mut bad = 0;
    for gname in ["hept-clean", "hept-wobbly", "oct-clean", "oct-wobbly"] {
        let g = by(gname);
        for pat in [Pat::Even, Pat::EvenMid, Pat::Mild] {
            for hz in [60.0, 125.0, 266.0] {
                for i in 0..48 {
                    let o = run_trial(&g, pat, rate(hz), hash(&[gname, pat.name()], i));
                    if o.timed != "path" {
                        bad += 1;
                        println!(
                            "EVEN-NOT-PATH {gname} {} {hz} seed={} -> {}",
                            pat.name(),
                            hash(&[gname, pat.name()], i),
                            o.timed
                        );
                    }
                }
            }
        }
    }
    assert_eq!(bad, 0);
}

#[test]
fn t05_nine_and_more_corners_stay_paths_with_every_stop_pattern() {
    let mut bad = 0;
    for gname in ["nonagon", "nonagon-w", "decagon", "12-gon"] {
        let g = by(gname);
        for pat in ALL_PATS {
            for hz in [60.0, 125.0, 266.0] {
                for i in 0..24 {
                    let seed = hash(&[gname, pat.name(), "t05"], i);
                    let o = run_trial(&g, pat, rate(hz), seed);
                    if o.timed != "path" || o.untimed != "path" {
                        println!(
                            "NINE-NOT-PATH {gname} {} {hz} seed={seed} -> {} (untimed {})",
                            pat.name(),
                            o.timed,
                            o.untimed
                        );
                    }
                    if o.timed != o.untimed && o.timed != "path" {
                        bad += 1;
                        println!(
                            "NINE-TIMING-CHANGED {gname} {} {hz} seed={seed} -> {} (untimed {})",
                            pat.name(),
                            o.timed,
                            o.untimed
                        );
                    }
                }
            }
        }
    }
    assert_eq!(bad, 0, "9 or more corners must stay paths");
}

#[test]
fn t06_polygons_3_to_6_are_never_worse_with_times() {
    let mut worse = 0;
    for gname in [
        "tri",
        "tri-clean",
        "square",
        "penta",
        "penta-clean",
        "hexa",
        "hexa-clean",
    ] {
        let g = by(gname);
        let (mut un, mut ti) = (0, 0);
        for pat in ALL_PATS {
            for i in 0..24 {
                let seed = hash(&[gname, pat.name(), "t06"], i);
                let o = run_trial(&g, pat, R125, seed);
                if o.untimed != "path" {
                    un += 1;
                }
                if o.timed != "path" {
                    ti += 1;
                }
                let truth = match gname {
                    n if n.starts_with("tri") => "poly3",
                    n if n.starts_with("penta") => "poly5",
                    n if n.starts_with("hexa") => "poly6",
                    _ => "rectangle",
                };
                if o.timed != o.untimed && !(o.timed == truth && o.untimed == "path") {
                    worse += 1;
                    println!(
                        "POLY36-DIFF {gname} {} seed={seed} timed={} untimed={}",
                        pat.name(),
                        o.timed,
                        o.untimed
                    );
                }
            }
        }
        println!("POLY36 {gname}: recognised untimed {un}, timed {ti}");
    }
    assert_eq!(worse, 0);
}

#[test]
fn t07_circle_with_hesitations_stays_a_circle() {
    // hesitations: 3, 6, 8 (random), 8 exactly even, 7 even, random count; dwell 0..150 ms, dips
    // to 0..30 % of speed
    let mut bad = Vec::new();
    for (case, kind) in [
        ("h3", 3usize),
        ("h6", 6),
        ("h8", 8),
        ("h8even", 80),
        ("h7even", 70),
        ("hrand", 0),
        ("h4even", 40),
        ("h12even", 120),
    ] {
        for ratio in [1.0, 1.3, 1.8] {
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            for i in 0..64u64 {
                let seed = hash(&[case, &format!("{ratio}")], i);
                let mut rng = Rng::new(seed);
                let r = rng.range(15.0, 36.0);
                let rot = rng.range(0.0, 3.14);
                let (c, s) = (rot.cos(), rot.sin());
                let f = move |t: f64| {
                    let a = std::f64::consts::TAU * t;
                    let (x, y) = (r * ratio * a.cos(), r * a.sin());
                    (120.0 + x * c - y * s, 90.0 + x * s + y * c)
                };
                let phase = rng.u();
                let n = if kind == 0 {
                    1 + (rng.u() * 12.0) as usize
                } else if kind >= 10 {
                    kind / 10
                } else {
                    kind
                };
                let phase_h = rng.u();
                let marks: Vec<f64> = if kind >= 10 {
                    marks_n(n, phase_h)
                } else {
                    (0..n).map(|_| rng.u()).collect()
                };
                let over = 1.0 + rng.range(0.0, 0.08);
                let ideal = closed_curve(f, phase, &marks, over, 0.2);
                let mut ms: Vec<usize> = (0..marks.len()).collect();
                let stops: Vec<Stop> = ms
                    .iter()
                    .map(|&a| Stop {
                        idx: a,
                        f: rng.range(0.0, 0.3).max(0.02),
                        dwell: rng.range(0.0, 150.0),
                    })
                    .collect();
                let rr = render(
                    &ideal,
                    &stops,
                    rng.range(100.0, 400.0),
                    rng.range(0.5, 1.0),
                    0.05,
                    rate([60.0, 125.0, 266.0][(i % 3) as usize]),
                    &mut rng,
                );
                let tips = pts_of(&rr.tips);
                let timed = lab(&recognise_timed_stroke(&tips, &rr.times));
                let untimed = lab(&recognise_stroke(&tips));
                *counts.entry(timed.clone()).or_default() += 1;
                if timed != untimed {
                    bad.push(format!(
                        "{case} ratio={ratio} seed={seed} timed={timed} untimed={untimed}"
                    ));
                }
            }
            println!("CIRCLE {case:<7} ratio {ratio}: {counts:?}");
        }
    }
    for b in &bad {
        println!("CIRCLE-WRONG {b}");
    }
    assert!(bad.is_empty());
}

#[test]
fn t08_circle_drawn_as_eight_arcs_with_real_stops_where_does_it_flip() {
    // side straightness s: 0 = true circle, 1 = straight chords (an octagon)
    let mut first_flip: Option<f64> = None;
    for step in 0..=10 {
        let s = f64::from(step) / 10.0;
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut counts_even: BTreeMap<String, usize> = BTreeMap::new();
        for i in 0..48u64 {
            for (stopped, map) in [(true, &mut counts), (false, &mut counts_even)] {
                let seed = hash(&["arcs", &format!("{step}")], i);
                let mut rng = Rng::new(seed);
                let r = rng.range(18.0, 36.0);
                let rot = rng.range(0.0, 6.28);
                let v: Vec<P> = (0..8)
                    .map(|k| {
                        let a = rot + std::f64::consts::TAU * k as f64 / 8.0;
                        (120.0 + r * a.cos(), 90.0 + r * a.sin())
                    })
                    .collect();
                let mut coarse = Vec::new();
                let mut anchors = Vec::new();
                for k in 0..8 {
                    anchors.push(coarse.len());
                    for q in 0..20 {
                        let t = q as f64 / 20.0;
                        let chord = lerp(v[k], v[(k + 1) % 8], t);
                        let a = rot + std::f64::consts::TAU * (k as f64 + t) / 8.0;
                        let arc = (120.0 + r * a.cos(), 90.0 + r * a.sin());
                        coarse.push(lerp(arc, chord, s));
                    }
                }
                anchors.push(coarse.len());
                coarse.push(v[0]);
                coarse.push(lerp(v[0], v[1], 0.05));
                let ideal = Ideal {
                    coarse,
                    anchors,
                    round_mm: 0.0,
                    wob_mm: 0.15,
                };
                let stops: Vec<Stop> = if stopped {
                    (1..8)
                        .map(|a| Stop {
                            idx: a,
                            f: rng.range(0.02, 0.2),
                            dwell: rng.range(40.0, 150.0),
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let rr = render(
                    &ideal,
                    &stops,
                    rng.range(120.0, 400.0),
                    0.8,
                    0.05,
                    R125,
                    &mut rng,
                );
                let tips = pts_of(&rr.tips);
                let timed = lab(&recognise_timed_stroke(&tips, &rr.times));
                *map.entry(timed).or_default() += 1;
            }
        }
        println!(
            "ARCS straightness {s:.1} (sagitta {:.1}% of side): stops {counts:?}  even {counts_even:?}",
            10.0 * (1.0 - s)
        );
        if first_flip.is_none() && counts.get("poly8").copied().unwrap_or(0) > 0 {
            first_flip = Some(s);
        }
        if s <= 0.2 {
            assert!(
                counts.get("poly8").is_none() && counts_even.get("poly8").is_none(),
                "an arc-sided figure (sagitta >= 8% of the side) became an octagon at s={s}"
            );
        }
    }
    println!("ARCS first octagon at straightness {first_flip:?}");
}

#[test]
fn t09_degenerate_times_never_panic_and_fall_back_to_the_untimed_answer() {
    let g = by("oct-wobbly");
    let o = run_trial(&g, Pat::Sharp, R125, 77);
    let tips = pts_of(&o.tips);
    let untimed = lab(&recognise_stroke(&tips));
    let clean_timed = lab(&recognise_timed_stroke(&tips, &o.times));
    println!("DEGENERATE reference: clean timed {clean_timed}, untimed {untimed}");
    let n = tips.len();
    let mut cases: Vec<(&str, Vec<f64>)> = Vec::new();
    cases.push(("all equal", vec![5.0; n]));
    cases.push(("all zero", vec![0.0; n]));
    let mut rev = o.times.clone();
    rev.reverse();
    cases.push(("reversed", rev));
    let mut dip = o.times.clone();
    dip[n / 2] -= 5000.0;
    cases.push(("one backwards", dip));
    let mut nan = o.times.clone();
    nan[n / 3] = f64::NAN;
    cases.push(("nan", nan));
    let mut inf = o.times.clone();
    inf[n / 3] = f64::INFINITY;
    cases.push(("inf", inf));
    cases.push(("negative", o.times.iter().map(|t| -t).collect()));
    cases.push(("huge", o.times.iter().map(|t| t * 1e12).collect()));
    cases.push(("tiny scale", o.times.iter().map(|t| t * 1e-9).collect()));
    cases.push((
        "wrap 2^32",
        o.times
            .iter()
            .enumerate()
            .map(|(i, t)| if i > n / 2 { t - 4_294_967_296.0 } else { *t })
            .collect(),
    ));
    cases.push(("short", o.times[..n - 1].to_vec()));
    cases.push(("long", {
        let mut t = o.times.clone();
        t.push(t[n - 1] + 4.0);
        t
    }));
    cases.push(("empty", vec![]));
    let mut decreasing = o.times.clone();
    for (i, t) in decreasing.iter_mut().enumerate() {
        *t = 1e6 - i as f64;
    }
    cases.push(("strictly decreasing", decreasing));
    let mut bad = Vec::new();
    for (name, times) in cases {
        let r = std::panic::catch_unwind(|| lab(&recognise_timed_stroke(&tips, &times)));
        match r {
            Err(_) => bad.push(format!("{name}: PANIC")),
            Ok(l) => {
                println!("DEGENERATE {name:<20} -> {l} (untimed {untimed})");
                if l != untimed && l != clean_timed {
                    bad.push(format!(
                        "{name}: {l} is neither untimed {untimed} nor clean timed {clean_timed}"
                    ));
                }
            }
        }
    }
    // tiny inputs
    for len in 0..4 {
        let t: Vec<Point> = tips.iter().take(len).copied().collect();
        let tt: Vec<f64> = o.times.iter().take(len).copied().collect();
        let _ = recognise_timed_stroke(&t, &tt);
    }
    // identical points with times
    let same = vec![Point::new(1.0, 1.0); 50];
    let _ = recognise_timed_stroke(&same, &(0..50).map(f64::from).collect::<Vec<_>>());
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn t10_time_offset_and_scale_do_not_change_the_answer() {
    // same samples, clock origin shifted by a large constant: identical answer
    let mut diff = 0;
    for gname in ["oct-wobbly", "hept-clean", "circle"] {
        let g = by(gname);
        for i in 0..40 {
            let seed = hash(&[gname, "shift"], i);
            let o = run_trial(&g, Pat::Sharp, R125, seed);
            let tips = pts_of(&o.tips);
            let base = lab(&recognise_timed_stroke(&tips, &o.times));
            for off in [-1_000_000.0, 0.0, 3.0e9, 1.0e13] {
                let t2: Vec<f64> = o.times.iter().map(|t| t + off).collect();
                let l = lab(&recognise_timed_stroke(&tips, &t2));
                if l != base {
                    diff += 1;
                    println!("SHIFT {gname} seed={seed} off={off} {base} -> {l}");
                }
            }
        }
    }
    assert_eq!(diff, 0, "a constant clock offset changed the answer");
}

// ================================================================ session level

fn px_of(s: &Session, p: P) -> P {
    let o = s.screen_to_document(0.0, 0.0);
    let k = s.screen_to_document(1.0, 0.0).x - o.x;
    ((p.0 - o.x) / k, (p.1 - o.y) / k)
}

fn rec(s: &Session, at: P, phase: f64, t: f64) -> [f64; 9] {
    let (x, y) = px_of(s, at);
    [x, y, 0.5, f64::NAN, f64::NAN, 0.0, phase, 0.0, t]
}

fn flat(v: &[[f64; 9]]) -> Vec<f64> {
    v.iter().flat_map(|r| r.iter().copied()).collect()
}

fn doc_of(s: &Session) -> Document {
    unpack(7, &s.pack("t").unwrap()).unwrap()
}

const CONVERT: &str = "Convert to shape";

fn blank(shape: bool) -> Session {
    let mut s = Session::new(1);
    s.set_tool(Tool::Pencil);
    let _ = s.draw_list();
    s.resize_viewport(1600.0, 900.0);
    s.set_pencil_shape(shape);
    s
}

fn kind_of(s: &mut Session) -> String {
    let conv = s.history_target_name(Direction::Undo).as_deref() == Some(CONVERT);
    let d = doc_of(s);
    let Some(&id) = d.object_ids().last() else {
        return "none".into();
    };
    if let Some(p) = d.primitive(id) {
        return match p.shape {
            Shape::Rect { .. } => "rectangle".into(),
            Shape::Ellipse { frame, arc, .. } => {
                if arc.is_some() {
                    "arc".into()
                } else if (frame.rx.as_mm() - frame.ry.as_mm()).abs() < 1e-9 {
                    "circle".into()
                } else {
                    "ellipse".into()
                }
            }
            Shape::Polygon { point_count, .. } => format!("poly{}", point_count.get()),
            Shape::Star { .. } => "star".into(),
        };
    }
    if conv { "line".into() } else { "path".into() }
}

fn wrap32(t: f64) -> f64 {
    t.rem_euclid(4_294_967_296.0)
}

/// Feeds the stroke: samples (contact), lift 5 ms after; `chunk` records per batch (0 = all), a
/// frame call before every batch when `frames`.
fn feed(
    s: &mut Session,
    o: &Out,
    chunk: usize,
    frames: bool,
    extra_end_ms: f64,
    wrap_at: Option<f64>,
) {
    // The host unwraps the toolkit's 32 bit event time (TimeUnwrap) before the flat records.
    let shift = wrap_at.map_or(0.0, |w| w - o.times[0]);
    let mut clock = curvyo_ui_core::TimeUnwrap::default();
    let mut tt = |t: f64| match wrap_at {
        Some(_) => clock.unwrap(wrap32(t + shift) as u32),
        None => t,
    };
    let mut r: Vec<[f64; 9]> = o
        .tips
        .iter()
        .zip(&o.times)
        .map(|(&p, &t)| rec(s, p, 1.0, tt(t)))
        .collect();
    r.push(rec(
        s,
        *o.tips.last().unwrap(),
        0.0,
        tt(o.end + extra_end_ms + 5.0),
    ));
    let size = if chunk == 0 { r.len() } else { chunk };
    for c in r.chunks(size) {
        if frames {
            s.pen_frame(c[c.len() - 1][8]);
        }
        s.pen_samples(&flat(c));
    }
}

fn snapshot(s: &mut Session) -> String {
    let d = doc_of(s);
    let k = kind_of(s);
    match d.object_ids().last().and_then(|&i| d.primitive(i)) {
        Some(p) => format!("{k} {:?}", p.shape),
        None => format!("{k} {}", d.object_ids().len()),
    }
}

#[test]
fn s01_octagon_with_stops_converts_in_shape_mode_in_two_steps_and_undoes() {
    let g = by("oct-wobbly");
    let (mut geo_yes, mut conv, mut wrongk) = (0, 0, 0);
    let mut shown = false;
    for i in 0..60 {
        let seed = hash(&["s01"], i);
        let o = run_trial(&g, Pat::Sharp, R125, seed);
        let mut s = blank(true);
        feed(&mut s, &o, 0, true, 0.0, None);
        let k = kind_of(&mut s);
        if o.timed == "poly8" {
            geo_yes += 1;
        }
        if k == "poly8" {
            conv += 1;
            assert_eq!(s.undo_len(), 2, "two steps");
            assert_eq!(
                s.history_target_name(Direction::Undo).as_deref(),
                Some(CONVERT)
            );
            let _ = s.undo();
            assert_eq!(s.undo_len(), 1);
            assert_eq!(kind_of(&mut s), "path", "undo once: the raw stroke is back");
            let _ = s.undo();
            assert_eq!(s.undo_len(), 0);
            assert!(doc_of(&s).object_ids().is_empty());
            shown = true;
        } else if k != "path" {
            wrongk += 1;
            println!("S01 WRONG seed={seed} session={k} geo={}", o.timed);
        }
    }
    println!(
        "S01 geometry-level octagons {geo_yes}/60, converted in session {conv}/60, wrong kinds {wrongk}"
    );
    assert_eq!(wrongk, 0);
    assert!(
        conv > 0 && shown,
        "no octagon with stops converted in Shape mode"
    );
}

#[test]
fn s02_even_speed_octagon_stays_a_path_in_shape_mode_and_under_hold() {
    let g = by("oct-wobbly");
    for i in 0..40 {
        let seed = hash(&["s02"], i);
        let o = run_trial(&g, Pat::Even, R125, seed);
        let mut s = blank(true);
        feed(&mut s, &o, 0, true, 0.0, None);
        assert_eq!(kind_of(&mut s), "path", "Shape mode seed {seed}");
        assert_eq!(s.undo_len(), 1);
        // Hold
        let mut s = blank(false);
        s.set_pencil_hold(0.5);
        let n = o.tips.len();
        let r: Vec<[f64; 9]> = o
            .tips
            .iter()
            .zip(&o.times)
            .map(|(&p, &t)| rec(&s, p, 1.0, wrap32(t)))
            .collect();
        s.pen_frame(wrap32(o.end));
        s.pen_samples(&flat(&r));
        s.pen_frame(wrap32(o.end + 700.0));
        assert_eq!(
            s.pencil_shape_kind(),
            None,
            "hold preview at even speed, seed {seed}"
        );
        let lift = rec(&s, *o.tips.last().unwrap(), 0.0, wrap32(o.end + 705.0));
        s.pen_samples(&lift);
        assert_eq!(kind_of(&mut s), "path");
        assert_eq!(s.undo_len(), 1);
    }
}

#[test]
fn s03_hold_converts_an_octagon_with_stops_the_end_dwell_does_not_count_as_a_corner() {
    let g = by("oct-clean");
    let (mut geo_yes, mut shape_conv, mut hold_conv_still, mut hold_conv_quiet) = (0, 0, 0, 0);
    let mut diff = Vec::new();
    for i in 0..48 {
        let seed = hash(&["s03"], i);
        let o = run_trial(&g, Pat::Sharp, R125, seed);
        if o.timed == "poly8" {
            geo_yes += 1;
        }
        // Shape mode reference
        let mut sh = blank(true);
        feed(&mut sh, &o, 0, true, 0.0, None);
        let shape_kind = kind_of(&mut sh);
        if shape_kind == "poly8" {
            shape_conv += 1;
        }
        // Hold: the pen keeps sending still samples for 700 ms at the end point
        let mut s = blank(false);
        s.set_pencil_hold(0.5);
        let r: Vec<[f64; 9]> = o
            .tips
            .iter()
            .zip(&o.times)
            .map(|(&p, &t)| rec(&s, p, 1.0, wrap32(t)))
            .collect();
        s.pen_frame(wrap32(o.end));
        s.pen_samples(&flat(&r));
        let last = *o.tips.last().unwrap();
        let mut t = o.end;
        while t < o.end + 700.0 {
            t += 8.0;
            s.pen_frame(wrap32(t));
            s.pen_samples(&flat(&[rec(&s, last, 1.0, wrap32(t))]));
        }
        let preview = s.pencil_shape_kind();
        let lift = rec(&s, last, 0.0, wrap32(t + 5.0));
        s.pen_samples(&lift);
        let k = kind_of(&mut s);
        if k == "poly8" {
            hold_conv_still += 1;
            assert_eq!(preview, Some("polygon"), "preview kind name");
            assert_eq!(s.undo_len(), 2);
        }
        if k != "path" && k != "poly8" {
            diff.push(format!("seed={seed} hold(still samples) -> {k}"));
        }
        // Hold: the pen sends nothing during the hold, only frames
        let mut s2 = blank(false);
        s2.set_pencil_hold(0.5);
        s2.pen_frame(wrap32(o.end));
        s2.pen_samples(&flat(&r));
        s2.pen_frame(wrap32(o.end + 700.0));
        let preview2 = s2.pencil_shape_kind();
        let lift = rec(&s2, last, 0.0, wrap32(o.end + 705.0));
        s2.pen_samples(&lift);
        let k2 = kind_of(&mut s2);
        if k2 == "poly8" {
            hold_conv_quiet += 1;
            assert_eq!(s2.undo_len(), 2);
        }
        if k2 != "path" && k2 != "poly8" {
            diff.push(format!("seed={seed} hold(frames only) -> {k2}"));
        }
        // consistency: where Shape mode converts, Hold with an end dwell should too
        if shape_kind == "poly8" && (k != "poly8" || k2 != "poly8") {
            diff.push(format!(
                "seed={seed} shape=poly8 but hold still={k} quiet={k2}"
            ));
        }
    }
    println!(
        "S03 geo {geo_yes}/48 shape-mode {shape_conv}/48 hold-with-still-samples {hold_conv_still}/48 hold-frames-only {hold_conv_quiet}/48"
    );
    for d in &diff {
        println!("S03 {d}");
    }
    assert!(
        diff.iter().all(|d| d.contains("shape=poly8")),
        "wrong kinds under Hold: {diff:?}"
    );
    assert!(diff.is_empty(), "Hold disagrees with Shape mode: {diff:?}");
}

#[test]
fn s04_answer_does_not_depend_on_how_the_samples_are_batched() {
    let mut mismatches = Vec::new();
    for gname in [
        "oct-wobbly",
        "oct-clean",
        "hept-wobbly",
        "hept-clean",
        "circle",
        "square",
    ] {
        let g = by(gname);
        for pat in [Pat::Sharp, Pat::Mixed, Pat::ZeroDwell] {
            for i in 0..8 {
                let seed = hash(&[gname, pat.name(), "s04"], i);
                let o = run_trial(&g, pat, if i % 2 == 0 { R125 } else { rate(266.0) }, seed);
                let mut base: Option<String> = None;
                for (chunk, frames) in [
                    (0, true),
                    (1, true),
                    (1, false),
                    (3, true),
                    (7, false),
                    (16, true),
                    (0, false),
                ] {
                    let mut s = blank(true);
                    feed(&mut s, &o, chunk, frames, 0.0, None);
                    let snap = snapshot(&mut s);
                    match &base {
                        None => base = Some(snap),
                        Some(b) => {
                            if *b != snap {
                                mismatches.push(format!("{gname} {} seed={seed} chunk={chunk} frames={frames}: {snap} vs {b}", pat.name()));
                            }
                        }
                    }
                }
            }
        }
    }
    for m in &mismatches {
        println!("BATCH-MISMATCH {m}");
    }
    assert!(mismatches.is_empty());
}

#[test]
fn s05_the_32_bit_clock_wrap_in_the_middle_of_a_stroke_changes_nothing() {
    let g = by("oct-wobbly");
    let mut diff = Vec::new();
    let mut per_variant: BTreeMap<String, usize> = BTreeMap::new();
    let mut with_stops = 0;
    for i in 0..24 {
        let seed = hash(&["s05"], i);
        let o = run_trial(&g, Pat::Sharp, R125, seed);
        let mut s0 = blank(true);
        feed(&mut s0, &o, 0, true, 0.0, Some(10_000.0));
        let base = snapshot(&mut s0);
        if base.starts_with("poly8") {
            with_stops += 1;
        }
        // wrap about a third into the stroke
        let wrap_at = 4_294_967_296.0 - (o.times[o.times.len() / 3] - o.times[0]);
        for (chunk, frames) in [(0, true), (0, false), (1, false), (16, false)] {
            let mut s1 = blank(true);
            feed(&mut s1, &o, chunk, frames, 0.0, Some(wrap_at));
            let w = snapshot(&mut s1);
            if base != w {
                *per_variant
                    .entry(format!("chunk={chunk} frames={frames}"))
                    .or_default() += 1;
                diff.push(format!(
                    "seed={seed} chunk={chunk} frames={frames}: unwrapped {} vs wrapped {}",
                    &base[..base.len().min(8)],
                    &w[..w.len().min(8)]
                ));
            }
        }
    }
    println!(
        "WRAP strokes that convert without a wrap: {with_stops}/24; mismatches per variant {per_variant:?}"
    );
    for d in &diff {
        println!("WRAP {d}");
    }
    assert!(diff.is_empty());
}

#[test]
fn s06_session_wrong_kinds_over_negatives_and_look_alikes_in_shape_mode() {
    let mut wrong = Vec::new();
    for g in gens() {
        if matches!(g.expect, Expect::Keep) {
            continue;
        }
        for pat in [Pat::Sharp, Pat::Mixed, Pat::ZeroDwell, Pat::Moderate] {
            for i in 0..6 {
                let seed = hash(&[g.name, pat.name(), "s06"], i);
                let o = run_trial(&g, pat, R125, seed);
                let mut s = blank(true);
                feed(&mut s, &o, 0, true, 0.0, None);
                let k = kind_of(&mut s);
                let ok = match g.expect {
                    Expect::Poly(n) => k == "path" || k == format!("poly{n}"),
                    Expect::Truth(t) => k == "path" || k == o.untimed || k == t,
                    _ => k == "path" || k == o.untimed,
                };
                if !ok {
                    wrong.push(format!(
                        "{} {} seed={seed} session={k} geo-timed={} untimed={}",
                        g.name,
                        pat.name(),
                        o.timed,
                        o.untimed
                    ));
                }
            }
        }
    }
    for w in &wrong {
        println!("S06 WRONG {w}");
    }
    assert!(wrong.is_empty());
}
