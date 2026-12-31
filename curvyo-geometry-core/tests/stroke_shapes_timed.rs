//! The shape recogniser with the pen samples' own times (`specs/0158-pen-display` slice 5
//! extension; ADR 0095 amendment H1): the stops of a hand admit regular polygons of 7 and 8
//! corners and break a tie, never a wrong kind. A labelled set of synthetic timed strokes prints
//! its confusion table (`--nocapture`), recorded in `plan.md`.
//!
//! The time model is a model, not a measured hand: on a smooth curve the speed follows the
//! two-thirds power law (speed ∝ curvature^(−1/3)) with a slow and a quick noise; at a corner the
//! pen slows to 5 to 40 % of its cruise speed over 40 to 70 ms of travel, may dwell 0 to 120 ms
//! and speeds up again; a fast sloppy corner is rounded and dips only to 60 to 80 %. Every stroke
//! starts from rest, may stop short of its start or overshoot it, and ends with a 300 ms Hold.
//! It is sampled like a pen (240 Hz), a mouse (125 Hz, 60 Hz) or a coarse clock (8 ms steps, so
//! pairs of samples share a time).

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    clippy::similar_names,
    missing_docs
)]

use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};
use std::fmt::Write as _;

use curvyo_document_core::Point;
use curvyo_geometry_core::{DrawnShape, recognise_stroke, recognise_timed_stroke};

/// A small deterministic random source (xorshift).
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn between(&mut self, (lo, hi): (f64, f64)) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

/// A closed ideal outline as a dense polyline, with where its corners are (mm along it) and its
/// curvature at each point (1/mm, 0 on a straight side).
struct Outline {
    points: Vec<Point>,
    corners: Vec<f64>,
    curvature: Vec<f64>,
}

fn smooth(f: impl Fn(f64) -> (Point, f64), n: usize) -> Outline {
    let (points, curvature) = (0..n).map(|i| f(TAU * i as f64 / n as f64)).unzip();
    Outline {
        points,
        corners: Vec::new(),
        curvature,
    }
}

fn ellipse(a: f64, b: f64) -> Outline {
    smooth(
        |t| {
            let (s, c) = libm::sincos(t);
            let k = a * b / libm::pow(a * a * s * s + b * b * c * c, 1.5);
            (Point::new(a * c, b * s), k)
        },
        2000,
    )
}

/// A regular polygon of `n` corners on radius 50, each corner rounded by `round` of its side.
fn regular(n: usize, round: f64) -> Outline {
    let vertex = |k: usize| {
        let a = -PI / 2.0 + TAU * (k % n) as f64 / n as f64;
        Point::new(50.0 * libm::cos(a), 50.0 * libm::sin(a))
    };
    rounded(&(0..n).map(vertex).collect::<Vec<_>>(), round)
}

/// The closed polygon through `vertices`, each corner rounded by an arc whose tangent points
/// lie `round` of the shorter side from it.
fn rounded(vertices: &[Point], round: f64) -> Outline {
    let n = vertices.len();
    let (mut points, mut curvature, mut corners) = (Vec::new(), Vec::new(), Vec::new());
    let mut along = 0.0;
    let mut push = |p: Point, k: f64, points: &mut Vec<Point>, curvature: &mut Vec<f64>| {
        if let Some(last) = points.last() {
            let last: &Point = last;
            along += libm::hypot(p.x - last.x, p.y - last.y);
        }
        points.push(p);
        curvature.push(k);
        along
    };
    for i in 0..n {
        let (prev, here, next) = (
            vertices[(i + n - 1) % n],
            vertices[i],
            vertices[(i + 1) % n],
        );
        let (la, lb) = (
            libm::hypot(here.x - prev.x, here.y - prev.y),
            libm::hypot(next.x - here.x, next.y - here.y),
        );
        let cut = round * la.min(lb);
        let a = Point::new(
            here.x + (prev.x - here.x) * cut / la,
            here.y + (prev.y - here.y) * cut / la,
        );
        let b = Point::new(
            here.x + (next.x - here.x) * cut / lb,
            here.y + (next.y - here.y) * cut / lb,
        );
        // A quadratic Bézier through the corner stands in for the arc.
        let steps = 40;
        let mut middle = 0.0;
        for k in 0..=steps {
            let t = f64::from(k) / f64::from(steps);
            let p = Point::new(
                ((1.0 - t) * (1.0 - t)) * a.x + 2.0 * t * (1.0 - t) * here.x + t * t * b.x,
                ((1.0 - t) * (1.0 - t)) * a.y + 2.0 * t * (1.0 - t) * here.y + t * t * b.y,
            );
            let at = push(
                p,
                if cut > 0.0 { 1.0 / cut } else { 0.0 },
                &mut points,
                &mut curvature,
            );
            if k == steps / 2 {
                middle = at;
            }
        }
        corners.push(middle);
        // The side to the next corner's tangent point.
        let cut_next = round
            * lb.min(libm::hypot(
                vertices[(i + 2) % n].x - next.x,
                vertices[(i + 2) % n].y - next.y,
            ));
        let end = Point::new(
            next.x + (here.x - next.x) * cut_next / lb,
            next.y + (here.y - next.y) * cut_next / lb,
        );
        for k in 1..200 {
            let t = f64::from(k) / 200.0;
            push(
                Point::new(b.x + t * (end.x - b.x), b.y + t * (end.y - b.y)),
                0.0,
                &mut points,
                &mut curvature,
            );
        }
    }
    Outline {
        points,
        corners,
        curvature,
    }
}

/// A superellipse |x/a|^4 + |y/b|^4 = 1 (a rounded rectangle), its corners at the diagonals.
fn rounded_rect(a: f64, b: f64) -> Outline {
    let mut outline = smooth(
        |t| {
            let (s, c) = libm::sincos(t);
            (
                Point::new(
                    a * c.signum() * c.abs().sqrt(),
                    b * s.signum() * s.abs().sqrt(),
                ),
                0.0,
            )
        },
        2000,
    );
    let runs = runs_of(&outline.points);
    outline.corners = [250, 750, 1250, 1750].iter().map(|&i| runs[i]).collect();
    outline
}

fn runs_of(points: &[Point]) -> Vec<f64> {
    let mut runs = vec![0.0];
    for w in points.windows(2) {
        runs.push(runs[runs.len() - 1] + libm::hypot(w[1].x - w[0].x, w[1].y - w[0].y));
    }
    runs
}

/// How a hand moves along an outline.
#[derive(Clone, Copy)]
enum Pace {
    /// One speed all along (no stops).
    Even,
    /// The power law on curves; at each corner a dip to a share in `dip` and a dwell in `dwell` ms.
    Corners { dip: (f64, f64), dwell: (f64, f64) },
    /// The power law, with dips of `dip` and dwells of `dwell` at `count` places, evenly spaced
    /// when `even`, else at random (hesitations).
    Hesitations {
        count: usize,
        even: bool,
        dip: (f64, f64),
        dwell: (f64, f64),
    },
}

/// How the samples are clocked.
#[derive(Clone, Copy, Debug)]
enum Clock {
    Pen,
    Mouse125,
    Mouse60,
    /// Pen samples on an 8 ms clock: pairs share a time.
    Coarse,
}

#[derive(Clone, Copy)]
struct Draw {
    size: f64,
    rotation: f64,
    reverse: bool,
    closure: f64,
    jitter: (f64, f64),
    clock: Clock,
    /// Cruise speed times this (a fast sloppy hand is quicker).
    haste: f64,
    seed: u64,
}

/// A row's drawing: the outline, the pace, the jitter range and haste.
struct Row {
    name: &'static str,
    outline: Outline,
    pace: Pace,
    jitter: (f64, f64),
    haste: f64,
    right: Vec<&'static str>,
}

const CLEAN: Pace = Pace::Corners {
    dip: (0.05, 0.4),
    dwell: (0.0, 120.0),
};
const SLOPPY: Pace = Pace::Corners {
    dip: (0.6, 0.8),
    dwell: (0.0, 0.0),
};

/// The tips and times of a hand drawing `outline` at `pace` as `draw` says.
fn drawn(outline: &Outline, pace: Pace, draw: Draw) -> (Vec<Point>, Vec<f64>) {
    let mut random = Random::new(draw.seed);
    let (mut w, mut h) = (0.0_f64, 0.0_f64);
    for p in &outline.points {
        w = w.max(p.x.abs());
        h = h.max(p.y.abs());
    }
    let scale = draw.size / (2.0 * w.max(h));
    let mut points: Vec<Point> = outline
        .points
        .iter()
        .map(|p| Point::new(p.x * scale, p.y * scale))
        .collect();
    let mut curvature: Vec<f64> = outline.curvature.iter().map(|k| k / scale).collect();
    points.push(points[0]);
    curvature.push(curvature[0]);
    let runs = runs_of(&points);
    let total = runs[runs.len() - 1];
    let mut corners: Vec<f64> = outline.corners.iter().map(|c| c * scale).collect();
    if draw.reverse {
        points.reverse();
        curvature.reverse();
        corners = corners.iter().map(|c| total - c).collect();
    }
    let runs = runs_of(&points);
    let at = |s: f64| {
        let s = s.rem_euclid(total);
        let i = runs.partition_point(|&r| r <= s).clamp(1, runs.len() - 1) - 1;
        let piece = (runs[i + 1] - runs[i]).max(1e-12);
        let t = (s - runs[i]) / piece;
        let (a, b) = (points[i], points[i + 1]);
        let normal = (-(b.y - a.y) / piece, (b.x - a.x) / piece);
        (
            Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)),
            normal,
            curvature[i],
        )
    };
    // The places the hand slows: corners, or hesitations.
    let (marks, dip, dwell) = match pace {
        Pace::Even => (Vec::new(), (1.0, 1.0), (0.0, 0.0)),
        Pace::Corners { dip, dwell } => (corners.clone(), dip, dwell),
        Pace::Hesitations {
            count,
            even,
            dip,
            dwell,
        } => {
            let offset = random.next();
            let marks = (0..count)
                .map(|k| {
                    let share = if even {
                        (offset + k as f64 / count as f64).fract()
                    } else {
                        random.next()
                    };
                    share * total
                })
                .collect();
            (marks, dip, dwell)
        }
    };
    let marks: Vec<(f64, f64, f64, f64)> = marks
        .iter()
        .map(|&m| {
            let tau = random.between((40.0, 70.0));
            (m, random.between(dip), random.between(dwell), tau)
        })
        .collect();
    let cruise = draw.haste * (0.04 + 0.0015 * draw.size);
    // The power law's gain: the median curve speed is the cruise speed.
    let mut curve_speeds: Vec<f64> = curvature
        .iter()
        .filter(|&&k| k > 0.0)
        .map(|k| libm::pow(*k, -1.0 / 3.0))
        .collect();
    curve_speeds.sort_by(f64::total_cmp);
    let gain = curve_speeds
        .get(curve_speeds.len() / 2)
        .map_or(1.0, |m| cruise / m);
    let law = matches!(pace, Pace::Corners { .. } | Pace::Hesitations { .. });
    let base = |k: f64| {
        if law && k > 0.0 && corners.is_empty() {
            (gain * libm::pow(k, -1.0 / 3.0)).min(3.0 * cruise)
        } else {
            cruise
        }
    };
    let slowed = |s: f64| {
        marks.iter().fold(1.0, |m, &(mark, share, _, tau)| {
            let sigma = (cruise * tau).min(0.25 * total / marks.len().max(1) as f64);
            let d = (s - mark).rem_euclid(total);
            let d = d.min(total - d);
            m * (1.0 - (1.0 - share) * libm::exp(-((d / sigma) * (d / sigma))))
        })
    };
    let start = random.next() * total;
    let finish = start + total * (1.0 + draw.closure);
    let (p1, p2, p3) = (
        random.next() * TAU,
        random.next() * TAU,
        random.next() * TAU,
    );
    let jitter = random.between(draw.jitter);
    let (l1, l2) = ((total / 4.0).max(30.0), (total / 9.0).max(15.0));
    let (sin, cos) = libm::sincos(draw.rotation);
    let place = |p: Point| Point::new(100.0 + p.x * cos - p.y * sin, 100.0 + p.x * sin + p.y * cos);
    let mut tips = Vec::new();
    let mut times = Vec::new();
    let (mut s, mut t) = (start, 0.0);
    let mut dwelt = vec![false; marks.len()];
    let step = |random: &mut Random| match draw.clock {
        Clock::Pen | Clock::Coarse => 1000.0 / 240.0 + random.between((-0.3, 0.3)),
        Clock::Mouse125 => 8.0,
        Clock::Mouse60 => 1000.0 / 60.0,
    };
    let stamp = |t: f64| match draw.clock {
        Clock::Coarse => (t / 8.0).floor() * 8.0,
        _ => t,
    };
    let mut emit = |s: f64, t: f64, random: &mut Random, tips: &mut Vec<Point>| {
        let (point, normal, _) = at(s);
        let wobble = jitter
            * (0.7 * libm::sin(TAU * s / l1 + p1) + 0.3 * libm::sin(TAU * s / l2 + p2))
            + 0.05 * (random.next() - 0.5);
        tips.push(place(Point::new(
            point.x + wobble * normal.0,
            point.y + wobble * normal.1,
        )));
        times.push(stamp(t));
    };
    while s < finish {
        emit(s, t, &mut random, &mut tips);
        let ramp = 0.15 + 0.85 * (t / 60.0).min(1.0);
        let noise = 1.0 + 0.06 * libm::sin(TAU * t / 700.0 + p3) + 0.06 * (random.next() - 0.5);
        let dt = step(&mut random);
        let v = base(at(s).2) * slowed(s) * ramp * noise;
        let next = s + v * dt;
        // A dwell where the pen passes a mark.
        for (k, &(mark, _, still, _)) in marks.iter().enumerate() {
            let mark_run = start + (mark - start).rem_euclid(total);
            if !dwelt[k] && s < mark_run && next >= mark_run && still > 0.0 {
                dwelt[k] = true;
                let mut held = 0.0;
                while held < still {
                    held += step(&mut random);
                    emit(mark_run, t + held, &mut random, &mut tips);
                }
                t += held;
            }
        }
        s = next;
        t += dt;
    }
    // The Hold at the end: 300 ms at rest.
    let end = t + 300.0;
    while t < end {
        emit(s, t, &mut random, &mut tips);
        t += step(&mut random);
    }
    (tips, times)
}

fn label(shape: Option<DrawnShape>) -> String {
    match shape {
        None => "path".to_owned(),
        Some(DrawnShape::Polygon { points, .. }) => format!("polygon{points}"),
        Some(shape) => shape.kind_name().to_owned(),
    }
}

fn row(
    name: &'static str,
    outline: Outline,
    pace: Pace,
    jitter: (f64, f64),
    right: &[&'static str],
) -> Row {
    Row {
        name,
        outline,
        pace,
        jitter,
        haste: 1.0,
        right: right.to_vec(),
    }
}

const STEADY: (f64, f64) = (0.0, 0.3);
const WOBBLY: (f64, f64) = (0.5, 1.0);

fn sloppy(name: &'static str, n: usize, right: &[&'static str]) -> Row {
    Row {
        name,
        outline: regular(n, 0.2),
        pace: SLOPPY,
        jitter: (0.0, 0.5),
        haste: 1.6,
        right: right.to_vec(),
    }
}

fn hesitations(count: usize, even: bool) -> Pace {
    Pace::Hesitations {
        count,
        even,
        dip: (0.05, 0.4),
        dwell: (0.0, 120.0),
    }
}

/// The rows: for 7 and 8 corners clean, wobbly, fast sloppy and at an even speed; 9 and 10;
/// 3 to 6 with stops and sloppy; circles smooth, hesitating at random and at 8 even points;
/// ellipses; rounded rectangles with stops at their rounded corners.
fn rows() -> Vec<Row> {
    let round = |name, n, right: &[&'static str]| row(name, regular(n, 0.02), CLEAN, STEADY, right);
    vec![
        round("heptagon clean", 7, &["polygon7"]),
        row(
            "heptagon wobbly",
            regular(7, 0.06),
            CLEAN,
            WOBBLY,
            &["polygon7"],
        ),
        sloppy("heptagon fast sloppy", 7, &[]),
        row(
            "heptagon even speed",
            regular(7, 0.02),
            Pace::Even,
            STEADY,
            &[],
        ),
        round("octagon clean", 8, &["polygon8"]),
        row(
            "octagon wobbly",
            regular(8, 0.06),
            CLEAN,
            WOBBLY,
            &["polygon8"],
        ),
        sloppy("octagon fast sloppy", 8, &[]),
        row(
            "octagon even speed",
            regular(8, 0.02),
            Pace::Even,
            STEADY,
            &[],
        ),
        round("nonagon clean", 9, &[]),
        round("decagon clean", 10, &[]),
        round("triangle with stops", 3, &["polygon3"]),
        round("square with stops", 4, &["rectangle"]),
        round("pentagon with stops", 5, &["polygon5"]),
        round("hexagon with stops", 6, &["polygon6"]),
        row(
            "hexagon wobbly",
            regular(6, 0.06),
            CLEAN,
            WOBBLY,
            &["polygon6"],
        ),
        sloppy("triangle fast sloppy", 3, &["polygon3"]),
        sloppy("hexagon fast sloppy", 6, &["polygon6"]),
        row(
            "circle smooth",
            ellipse(50.0, 50.0),
            CLEAN,
            STEADY,
            &["circle", "ellipse"],
        ),
        row(
            "circle wobbly",
            ellipse(50.0, 50.0),
            CLEAN,
            WOBBLY,
            &["circle", "ellipse"],
        ),
        row(
            "circle 3 hesitations",
            ellipse(50.0, 50.0),
            hesitations(3, false),
            STEADY,
            &["circle", "ellipse"],
        ),
        row(
            "circle 8 even hesitations",
            ellipse(50.0, 50.0),
            hesitations(8, true),
            STEADY,
            &["circle", "ellipse"],
        ),
        row(
            "circle 7 even hesitations",
            ellipse(50.0, 50.0),
            hesitations(7, true),
            WOBBLY,
            &["circle", "ellipse"],
        ),
        row(
            "ellipse 2:1",
            ellipse(50.0, 25.0),
            CLEAN,
            STEADY,
            &["ellipse"],
        ),
        row(
            "ellipse 3:2",
            ellipse(45.0, 30.0),
            CLEAN,
            STEADY,
            &["ellipse"],
        ),
        row(
            "rounded rect with stops",
            rounded_rect(50.0, 35.0),
            CLEAN,
            STEADY,
            &[],
        ),
        row(
            "rounded square with stops",
            rounded_rect(50.0, 50.0),
            CLEAN,
            STEADY,
            &[],
        ),
    ]
}

fn variants(row: &Row, seed: u64) -> Vec<Draw> {
    let mut out = Vec::new();
    let mut k = seed;
    for round in 0..2 {
        for size in [20.0, 50.0, 100.0, 200.0] {
            for rotation in [0.0, 0.7] {
                for reverse in [false, true] {
                    for closure in [-0.05, 0.0, 0.08] {
                        k += 1;
                        out.push(Draw {
                            size,
                            rotation: rotation + 0.3 * f64::from(round),
                            reverse,
                            closure,
                            jitter: row.jitter,
                            clock: [Clock::Pen, Clock::Mouse125, Clock::Mouse60, Clock::Coarse]
                                [(k % 4) as usize],
                            haste: row.haste,
                            seed: k,
                        });
                    }
                }
            }
        }
    }
    out
}

const COLUMNS: [&str; 10] = [
    "circle",
    "ellipse",
    "rectangle",
    "polygon3",
    "polygon5",
    "polygon6",
    "polygon7",
    "polygon8",
    "star",
    "path",
];

#[test]
fn the_timed_labelled_set_has_no_wrong_kind_and_prints_its_confusion_table() {
    let mut text = format!("| drawn | {} | untimed wrong |\n|---|", COLUMNS.join(" | "));
    text.push_str(&"---|".repeat(COLUMNS.len() + 1));
    text.push('\n');
    let mut wrong = Vec::new();
    let mut recall: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (index, row) in rows().iter().enumerate() {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut untimed_wrong = 0;
        let draws = variants(row, index as u64 * 1000);
        for draw in &draws {
            let (tips, times) = drawn(&row.outline, row.pace, *draw);
            let got = label(recognise_timed_stroke(&tips, &times));
            let untimed = label(recognise_stroke(&tips));
            if untimed != "path" && !row.right.contains(&untimed.as_str()) {
                untimed_wrong += 1;
            }
            if got != "path" && !row.right.contains(&got.as_str()) {
                wrong.push(format!(
                    "{} as {got} (size {}, turn {}, reverse {}, closure {}, {:?})",
                    row.name, draw.size, draw.rotation, draw.reverse, draw.closure, draw.clock
                ));
            }
            let entry = recall.entry(row.name).or_default();
            entry.1 += 1;
            if got != "path" {
                entry.0 += 1;
            }
            *counts.entry(got).or_default() += 1;
        }
        let cells: Vec<String> = COLUMNS
            .iter()
            .map(|c| counts.get(*c).copied().unwrap_or(0).to_string())
            .collect();
        let _ = writeln!(
            text,
            "| {} | {} | {untimed_wrong} |",
            row.name,
            cells.join(" | ")
        );
    }
    eprintln!("{text}");
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    // The extension's point: clean 7- and 8-gons are mostly recognised.
    for name in ["heptagon clean", "octagon clean"] {
        let (hit, all) = recall[name];
        assert!(2 * hit >= all, "{name}: {hit} of {all}");
    }
}

#[test]
fn at_an_even_speed_seven_and_eight_corners_stay_paths_as_without_times() {
    for n in [7, 8] {
        let outline = regular(n, 0.0);
        for (k, size) in [30.0, 60.0, 120.0].into_iter().enumerate() {
            let draw = Draw {
                size,
                rotation: 0.2,
                reverse: false,
                closure: 0.0,
                jitter: (0.0, 0.0),
                clock: Clock::Pen,
                haste: 1.0,
                seed: k as u64,
            };
            let (tips, times) = drawn(&outline, Pace::Even, draw);
            assert_eq!(recognise_timed_stroke(&tips, &times), None, "{n} at {size}");
            assert_eq!(recognise_stroke(&tips), None);
        }
    }
}

#[test]
fn the_same_timed_tips_give_the_same_shape_on_any_clock_offset() {
    let outline = regular(8, 0.02);
    for seed in 0..12 {
        let draw = Draw {
            size: 80.0,
            rotation: 0.4,
            reverse: seed % 2 == 0,
            closure: 0.0,
            jitter: STEADY,
            clock: Clock::Pen,
            haste: 1.0,
            seed,
        };
        let (tips, times) = drawn(&outline, CLEAN, draw);
        let shifted: Vec<f64> = times.iter().map(|t| t + 1.0e7).collect();
        let first = recognise_timed_stroke(&tips, &times);
        assert_eq!(first, recognise_timed_stroke(&tips, &times));
        assert_eq!(first, recognise_timed_stroke(&tips, &shifted));
    }
}

#[test]
fn times_that_do_not_match_the_tips_are_ignored() {
    let (tips, times) = drawn(
        &regular(8, 0.02),
        CLEAN,
        Draw {
            size: 80.0,
            rotation: 0.0,
            reverse: false,
            closure: 0.0,
            jitter: (0.0, 0.0),
            clock: Clock::Pen,
            haste: 1.0,
            seed: 3,
        },
    );
    assert_eq!(
        recognise_timed_stroke(&tips, &times[1..]),
        recognise_stroke(&tips)
    );
}
