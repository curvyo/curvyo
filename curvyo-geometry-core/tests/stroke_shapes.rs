//! The shape recogniser on drawn strokes (`specs/0158-pen-display` slice 5 criteria 3 to 8, 11;
//! ADR 0095 amendment H1): criterion 6's fixtures, the wobble pair of criterion 4, the snaps of
//! criterion 7, the placement of criterion 8, determinism, and a labelled set of synthetic rough
//! strokes whose confusion table is printed (`--nocapture`) and recorded in `plan.md`. The bar is
//! zero wrong-kind conversions; a rejected positive stays a path and is counted.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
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
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
}

/// A dense polyline of an ideal outline (closed or open), in mm.
#[derive(Clone)]
struct Ideal {
    points: Vec<Point>,
    closed: bool,
}

fn dense(f: impl Fn(f64) -> Point, n: usize, closed: bool) -> Ideal {
    let last = if closed { n } else { n + 1 };
    Ideal {
        points: (0..last).map(|i| f(i as f64 / n as f64)).collect(),
        closed,
    }
}

fn ring_of(vertices: &[Point]) -> Ideal {
    let mut points = Vec::new();
    for i in 0..vertices.len() {
        let (a, b) = (vertices[i], vertices[(i + 1) % vertices.len()]);
        for k in 0..200 {
            let t = f64::from(k) / 200.0;
            points.push(Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)));
        }
    }
    Ideal {
        points,
        closed: true,
    }
}

fn circle(r: f64) -> Ideal {
    ellipse(r, r)
}

fn ellipse(a: f64, b: f64) -> Ideal {
    dense(
        |t| Point::new(a * libm::cos(TAU * t), b * libm::sin(TAU * t)),
        2000,
        true,
    )
}

fn regular(n: usize, r: f64) -> Ideal {
    let vertices: Vec<Point> = (0..n)
        .map(|k| {
            let a = -PI / 2.0 + TAU * k as f64 / n as f64;
            Point::new(r * libm::cos(a), r * libm::sin(a))
        })
        .collect();
    ring_of(&vertices)
}

fn star(r: f64, ratio: f64) -> Ideal {
    let vertices: Vec<Point> = (0..10)
        .map(|k| {
            let a = -PI / 2.0 + PI * f64::from(k) / 5.0;
            let rr = if k % 2 == 0 { r } else { r * ratio };
            Point::new(rr * libm::cos(a), rr * libm::sin(a))
        })
        .collect();
    ring_of(&vertices)
}

fn rect(w: f64, h: f64) -> Ideal {
    ring_of(&[
        Point::new(-w / 2.0, -h / 2.0),
        Point::new(w / 2.0, -h / 2.0),
        Point::new(w / 2.0, h / 2.0),
        Point::new(-w / 2.0, h / 2.0),
    ])
}

fn arc(r: f64, degrees: f64) -> Ideal {
    let sweep = degrees * (core::f64::consts::PI / 180.0);
    dense(
        |t| Point::new(r * libm::cos(sweep * t), r * libm::sin(sweep * t)),
        1000,
        false,
    )
}

fn line(length: f64) -> Ideal {
    dense(|t| Point::new(length * (t - 0.5), 0.0), 1000, false)
}

/// A superellipse |x/a|^p + |y/b|^p = 1: p = 2 an ellipse, large p a rectangle.
fn superellipse(a: f64, b: f64, p: f64) -> Ideal {
    dense(
        |t| {
            let (s, c) = libm::sincos(TAU * t);
            Point::new(
                a * c.signum() * libm::pow(c.abs(), 2.0 / p),
                b * s.signum() * libm::pow(s.abs(), 2.0 / p),
            )
        },
        2000,
        true,
    )
}

/// How a fixture is drawn from its ideal outline.
#[derive(Clone, Copy)]
struct Draw {
    /// The longer side the outline is scaled to, mm.
    size: f64,
    rotation: f64,
    reverse: bool,
    /// A closed outline: the share of its length the stroke stops short (negative) or overshoots.
    closure: f64,
    /// The jitter amplitude, mm.
    jitter: f64,
    /// Where on a closed outline the stroke starts (share of the length).
    start: f64,
    seed: u64,
}

impl Draw {
    fn clean(size: f64) -> Self {
        Self {
            size,
            rotation: 0.0,
            reverse: false,
            closure: 0.0,
            jitter: 0.0,
            start: 0.13,
            seed: 7,
        }
    }
}

fn longer_side(points: &[Point]) -> f64 {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in points {
        (x0, y0, x1, y1) = (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y));
    }
    (x1 - x0).max(y1 - y0)
}

/// The tips of a hand drawing `ideal` as `draw` says, one about every 0.7 mm.
fn drawn(ideal: &Ideal, draw: Draw) -> Vec<Point> {
    let scale = draw.size / longer_side(&ideal.points);
    let (sin, cos) = libm::sincos(draw.rotation);
    let mut pts: Vec<Point> = ideal
        .points
        .iter()
        .map(|p| {
            let (x, y) = (p.x * scale, p.y * scale);
            Point::new(100.0 + x * cos - y * sin, 100.0 + x * sin + y * cos)
        })
        .collect();
    if draw.reverse {
        pts.reverse();
    }
    let n = pts.len();
    let mut cumulative = vec![0.0];
    let segments = if ideal.closed { n } else { n - 1 };
    for i in 0..segments {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        cumulative.push(cumulative[i] + libm::hypot(b.x - a.x, b.y - a.y));
    }
    let total = cumulative[segments];
    let at = |s: f64| {
        let s = if ideal.closed {
            s.rem_euclid(total)
        } else {
            s.clamp(0.0, total)
        };
        let i = cumulative.partition_point(|&c| c <= s).clamp(1, segments) - 1;
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let piece = cumulative[i + 1] - cumulative[i];
        let t = if piece > 0.0 {
            (s - cumulative[i]) / piece
        } else {
            0.0
        };
        let point = Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
        let (dx, dy) = (
            (b.x - a.x) / piece.max(1e-12),
            (b.y - a.y) / piece.max(1e-12),
        );
        (point, (-dy, dx))
    };
    let (s0, s1) = if ideal.closed {
        let s0 = draw.start * total;
        (s0, s0 + total * (1.0 + draw.closure))
    } else {
        (0.0, total)
    };
    let mut random = Random(draw.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (p1, p2) = (random.next() * TAU, random.next() * TAU);
    let length = s1 - s0;
    let (l1, l2) = ((length / 4.0).max(30.0), (length / 9.0).max(15.0));
    let count = ((length / 0.7).ceil() as usize).max(2);
    (0..=count)
        .map(|i| {
            let s = s0 + length * i as f64 / count as f64;
            let (point, normal) = at(s);
            let wobble = draw.jitter
                * (0.7 * libm::sin(TAU * s / l1 + p1) + 0.3 * libm::sin(TAU * s / l2 + p2))
                + 0.05 * (random.next() - 0.5);
            Point::new(point.x + wobble * normal.0, point.y + wobble * normal.1)
        })
        .collect()
}

/// The label of a recogniser answer.
fn label(shape: Option<DrawnShape>) -> String {
    match shape {
        None => "path".to_owned(),
        Some(DrawnShape::Polygon { points, .. }) => format!("polygon{points}"),
        Some(shape) => shape.kind_name().to_owned(),
    }
}

fn recognised(ideal: &Ideal, draw: Draw) -> String {
    label(recognise_stroke(&drawn(ideal, draw)))
}

// ---- Criterion 6's fixtures ----

#[test]
fn criterion_6_the_named_fixtures_are_recognised() {
    let cases: Vec<(&str, Ideal, &str)> = vec![
        ("rectangle", rect(100.0, 60.0), "rectangle"),
        ("circle", circle(30.0), "circle"),
        ("ellipse", ellipse(50.0, 25.0), "ellipse"),
        ("equilateral triangle", regular(3, 40.0), "polygon3"),
        ("hexagon", regular(6, 40.0), "polygon6"),
        ("five-point outline star", star(40.0, 0.4), "star"),
        ("quarter circle", arc(40.0, 90.0), "arc"),
        ("straight line", line(80.0), "line"),
    ];
    for (name, ideal, want) in cases {
        assert_eq!(recognised(&ideal, Draw::clean(80.0)), want, "{name}");
    }
    let turned = Draw {
        rotation: 0.4,
        ..Draw::clean(80.0)
    };
    assert_eq!(recognised(&rect(100.0, 60.0), turned), "rectangle");
}

fn bean() -> Ideal {
    dense(
        |t| {
            let a = TAU * t;
            let r = 30.0 * (1.0 + 0.35 * libm::cos(2.0 * a) - 0.25 * libm::sin(a));
            Point::new(r * libm::cos(a) * 1.3, r * libm::sin(a))
        },
        2000,
        true,
    )
}

fn letter_d() -> Ideal {
    let mut points: Vec<Point> = (0..400)
        .map(|i| Point::new(0.0, 60.0 - 60.0 * f64::from(i) / 400.0))
        .collect();
    points.extend((0..=600).map(|i| {
        let a = -PI / 2.0 + PI * f64::from(i) / 600.0;
        Point::new(35.0 * libm::cos(a), 30.0 + 30.0 * libm::sin(a))
    }));
    Ideal {
        points,
        closed: true,
    }
}

fn lemon() -> Ideal {
    // Two circular arcs meeting in points at both ends.
    let mut points = Vec::new();
    for i in 0..500 {
        let a = -0.9 + 1.8 * f64::from(i) / 500.0;
        points.push(Point::new(50.0 * libm::sin(a), 50.0 * libm::cos(a) - 30.0));
    }
    for i in 0..500 {
        let a = 0.9 - 1.8 * f64::from(i) / 500.0;
        points.push(Point::new(50.0 * libm::sin(a), -50.0 * libm::cos(a) + 30.0));
    }
    Ideal {
        points,
        closed: true,
    }
}

fn letter_s() -> Ideal {
    dense(
        |t| {
            let a = PI * 1.5 * (1.0 - 2.0 * t);
            let (cy, sign) = if t < 0.5 { (-15.0, 1.0) } else { (15.0, -1.0) };
            let local = if t < 0.5 { a } else { -a };
            Point::new(15.0 * libm::cos(local) * sign, cy + 15.0 * libm::sin(local))
        },
        1000,
        false,
    )
}

fn spiral(turns: f64) -> Ideal {
    dense(
        |t| {
            let a = TAU * turns * t;
            let r = 3.0 + 40.0 * t;
            Point::new(r * libm::cos(a), r * libm::sin(a))
        },
        3000,
        false,
    )
}

#[test]
fn criterion_6_the_named_negatives_stay_paths() {
    let cases: Vec<(&str, Ideal)> = vec![
        ("bean", bean()),
        ("D", letter_d()),
        ("S", letter_s()),
        ("lemon", lemon()),
        ("spiral", spiral(2.5)),
    ];
    for (name, ideal) in cases {
        assert_eq!(recognised(&ideal, Draw::clean(80.0)), "path", "{name}");
    }
    assert_eq!(recognised(&circle(3.0), Draw::clean(6.0)), "path", "6 mm");
    assert_eq!(
        recognised(&line(6.0), Draw::clean(6.0)),
        "path",
        "6 mm line"
    );
}

// ---- Criterion 4: the wobble pair ----

fn wobbly_circle(r: f64, share: f64) -> Vec<Point> {
    (0..=720)
        .map(|i| {
            let a = TAU * f64::from(i) / 720.0;
            let rr = r * (1.0 + share * libm::sin(5.0 * a));
            Point::new(100.0 + rr * libm::cos(a), 100.0 + rr * libm::sin(a))
        })
        .collect()
}

#[test]
fn criterion_4_a_four_percent_wobble_passes_and_twelve_percent_does_not() {
    assert_eq!(
        label(recognise_stroke(&wobbly_circle(25.0, 0.04))),
        "circle"
    );
    assert_eq!(label(recognise_stroke(&wobbly_circle(25.0, 0.12))), "path");
}

// ---- Criterion 7: snaps ----

#[test]
fn criterion_7_near_squares_and_near_circles_snap() {
    let Some(DrawnShape::Rect {
        width,
        height,
        rotation,
        ..
    }) = recognise_stroke(&drawn(&rect(100.0, 96.0), Draw::clean(100.0)))
    else {
        panic!("a rectangle");
    };
    assert!((width.as_mm() - 98.0).abs() < 0.3, "{width:?}");
    assert!((height.as_mm() - 98.0).abs() < 0.3, "{height:?}");
    assert!(rotation.as_radians().abs() < 1e-12);
    let Some(DrawnShape::Rect { width, height, .. }) =
        recognise_stroke(&drawn(&rect(100.0, 80.0), Draw::clean(100.0)))
    else {
        panic!("a rectangle");
    };
    assert!((width.as_mm() - 100.0).abs() < 0.3 && (height.as_mm() - 80.0).abs() < 0.3);
    let Some(DrawnShape::Ellipse { rx, ry, .. }) =
        recognise_stroke(&drawn(&ellipse(30.0, 28.5), Draw::clean(60.0)))
    else {
        panic!("a circle");
    };
    assert_eq!(rx, ry);
    assert!((2.0 * rx.as_mm() - 58.5).abs() < 0.3, "{rx:?}");
    // 3 degrees off the axis is put on it, 10 degrees is kept.
    let turned = |degrees: f64| {
        let draw = Draw {
            rotation: (degrees * (core::f64::consts::PI / 180.0)),
            ..Draw::clean(100.0)
        };
        recognise_stroke(&drawn(&rect(100.0, 60.0), draw))
    };
    let Some(DrawnShape::Rect { rotation, .. }) = turned(3.0) else {
        panic!()
    };
    assert!(rotation.as_radians().abs() < 1e-12);
    let Some(DrawnShape::Rect { rotation, .. }) = turned(10.0) else {
        panic!()
    };
    assert!((rotation.as_radians() * (180.0 / core::f64::consts::PI) - 10.0).abs() < 1.0);
    let Some(DrawnShape::Line { from, to }) = recognise_stroke(&drawn(
        &line(80.0),
        Draw {
            rotation: 0.05,
            ..Draw::clean(80.0)
        },
    )) else {
        panic!("a line")
    };
    assert!((from.y - to.y).abs() < 1e-9, "made horizontal");
}

// ---- Criterion 8: placement ----

#[test]
fn criterion_8_a_rough_rectangle_lies_on_its_box() {
    for (rotation, angle_tolerance) in [(0.0, 1.0), (0.5, 2.0)] {
        let draw = Draw {
            rotation,
            jitter: 1.0,
            ..Draw::clean(100.0)
        };
        let tips = drawn(&rect(100.0, 60.0), draw);
        let Some(DrawnShape::Rect {
            centre,
            width,
            height,
            rotation: got,
        }) = recognise_stroke(&tips)
        else {
            panic!("a rectangle at {rotation}");
        };
        assert!((centre.x - 100.0).abs() < 2.0 && (centre.y - 100.0).abs() < 2.0);
        assert!((width.as_mm() - 100.0).abs() < 2.0, "{width:?}");
        assert!((height.as_mm() - 60.0).abs() < 2.0, "{height:?}");
        assert!(
            (got.as_radians() - rotation).abs() * (180.0 / core::f64::consts::PI) < angle_tolerance
        );
    }
    let Some(DrawnShape::Ellipse { centre, rx, ry, .. }) = recognise_stroke(&drawn(
        &ellipse(50.0, 30.0),
        Draw {
            jitter: 1.0,
            ..Draw::clean(100.0)
        },
    )) else {
        panic!("an ellipse");
    };
    assert!((centre.x - 100.0).abs() < 2.0 && (centre.y - 100.0).abs() < 2.0);
    assert!((rx.as_mm() - 50.0).abs() < 2.0 && (ry.as_mm() - 30.0).abs() < 2.0);
    let Some(DrawnShape::Polygon { centre, radius, .. }) = recognise_stroke(&drawn(
        &regular(6, 40.0),
        Draw {
            jitter: 1.0,
            ..Draw::clean(80.0)
        },
    )) else {
        panic!("a hexagon");
    };
    assert!((centre.x - 100.0).abs() < 2.0 && (centre.y - 100.0).abs() < 2.0);
    assert!((radius.as_mm() - 40.0).abs() < 3.0, "{radius:?}");
}

// ---- Criterion 11: determinism ----

#[test]
fn criterion_11_the_same_tips_give_the_same_shape() {
    let tips = drawn(
        &star(40.0, 0.45),
        Draw {
            jitter: 0.8,
            rotation: 0.2,
            ..Draw::clean(90.0)
        },
    );
    let first = recognise_stroke(&tips);
    for _ in 0..3 {
        assert_eq!(recognise_stroke(&tips), first);
    }
}

// ---- The labelled set ----

fn zigzag(legs: usize, width: f64, pitch: f64) -> Ideal {
    let mut points = Vec::new();
    for leg in 0..legs {
        let (a, b) = if leg % 2 == 0 {
            (0.0, width)
        } else {
            (width, 0.0)
        };
        for k in 0..200 {
            let t = f64::from(k) / 200.0;
            points.push(Point::new(a + t * (b - a), pitch * (leg as f64 + t)));
        }
    }
    Ideal {
        points,
        closed: false,
    }
}

fn hatching(legs: usize, width: f64, pitch: f64) -> Ideal {
    let mut points = Vec::new();
    for leg in 0..legs {
        let (a, b) = if leg % 2 == 0 {
            (0.0, width)
        } else {
            (width, 0.0)
        };
        for k in 0..200 {
            let t = f64::from(k) / 200.0;
            points.push(Point::new(a + t * (b - a), pitch * leg as f64));
        }
    }
    Ideal {
        points,
        closed: false,
    }
}

fn squiggle() -> Ideal {
    // A cursive "l e" like run: loops along a baseline.
    dense(
        |t| {
            let a = TAU * 2.0 * t;
            Point::new(
                60.0 * t + 8.0 * libm::sin(a),
                -12.0 * (0.5 - 0.5 * libm::cos(a)),
            )
        },
        1500,
        false,
    )
}

fn wavy_line() -> Ideal {
    dense(
        |t| Point::new(100.0 * t, 6.0 * libm::sin(TAU * 3.0 * t)),
        1500,
        false,
    )
}

fn heart() -> Ideal {
    dense(
        |t| {
            let a = TAU * t;
            Point::new(
                16.0 * {
                    let v = libm::sin(a);
                    v * v * v
                },
                -(13.0 * libm::cos(a)
                    - 5.0 * libm::cos(2.0 * a)
                    - 2.0 * libm::cos(3.0 * a)
                    - libm::cos(4.0 * a)),
            )
        },
        2000,
        true,
    )
}

fn pentagram() -> Ideal {
    let vertices: Vec<Point> = (0..5)
        .map(|k| {
            let a = -PI / 2.0 + TAU * 2.0 * f64::from(k) / 5.0;
            Point::new(40.0 * libm::cos(a), 40.0 * libm::sin(a))
        })
        .collect();
    ring_of(&vertices)
}

/// The labelled rows: (drawn, ideal, the labels that count as right).
fn labelled_rows() -> Vec<(&'static str, Ideal, Vec<&'static str>)> {
    vec![
        ("line", line(100.0), vec!["line"]),
        ("arc 90", arc(40.0, 90.0), vec!["arc"]),
        ("arc 180", arc(40.0, 180.0), vec!["arc"]),
        // An even wobble of two waves makes a rough circle an ellipse (criterion 7: beyond the
        // circle snap, an ellipse).
        ("circle", circle(40.0), vec!["circle", "ellipse"]),
        ("ellipse 2:1", ellipse(50.0, 25.0), vec!["ellipse"]),
        ("ellipse 3:2", ellipse(45.0, 30.0), vec!["ellipse"]),
        ("rectangle", rect(100.0, 60.0), vec!["rectangle"]),
        ("square", rect(80.0, 80.0), vec!["rectangle"]),
        ("triangle", regular(3, 40.0), vec!["polygon3"]),
        ("pentagon", regular(5, 40.0), vec!["polygon5"]),
        ("hexagon", regular(6, 40.0), vec!["polygon6"]),
        // Seven and eight corners are no kind (`POLYGON_POINTS`): an octagon stays a path.
        ("octagon", regular(8, 40.0), vec![]),
        ("star 0.4", star(40.0, 0.4), vec!["star"]),
        ("star 0.55", star(40.0, 0.55), vec!["star"]),
        ("3/4 circle", arc(40.0, 270.0), vec!["arc"]),
        ("squiggle", squiggle(), vec![]),
        ("S", letter_s(), vec![]),
        ("spiral", spiral(2.5), vec![]),
        ("rounded rect", superellipse(50.0, 35.0, 4.0), vec![]),
        ("rounded square", superellipse(50.0, 50.0, 4.0), vec![]),
        ("hatching", hatching(6, 30.0, 3.0), vec![]),
        ("zigzag", zigzag(4, 30.0, 8.0), vec![]),
        ("wavy line", wavy_line(), vec![]),
        ("bean", bean(), vec![]),
        ("D", letter_d(), vec![]),
        ("lemon", lemon(), vec![]),
        ("heart", heart(), vec![]),
        ("pentagram", pentagram(), vec![]),
        (
            "trapezoid",
            ring_of(&[
                Point::new(-50.0, 30.0),
                Point::new(50.0, 30.0),
                Point::new(25.0, -30.0),
                Point::new(-25.0, -30.0),
            ]),
            vec![],
        ),
        (
            "irregular triangle",
            ring_of(&[
                Point::new(0.0, 0.0),
                Point::new(90.0, 0.0),
                Point::new(20.0, 50.0),
            ]),
            vec![],
        ),
    ]
}

/// Every way a row is drawn: sizes 8 to 200 mm, two turns, both directions, open by a gap,
/// closed, overshooting, and jitter of 0 to 1.5 mm.
fn variants(seed: u64) -> Vec<Draw> {
    let mut out = Vec::new();
    let mut k = seed;
    for size in [8.0, 20.0, 50.0, 100.0, 200.0] {
        for rotation in [0.0, 0.7] {
            for reverse in [false, true] {
                for closure in [-0.08, 0.0, 0.1] {
                    for jitter in [0.0, 0.5, 1.0, 1.5] {
                        k += 1;
                        out.push(Draw {
                            size,
                            rotation,
                            reverse,
                            closure,
                            jitter,
                            start: (k as f64 * 0.618_034).fract(),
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
    "line",
    "arc",
    "circle",
    "ellipse",
    "rectangle",
    "polygon3",
    "polygon5",
    "polygon6",
    "star",
    "path",
];

#[test]
fn the_labelled_set_has_no_wrong_kind_and_prints_its_confusion_table() {
    let mut table: Vec<(&str, BTreeMap<String, usize>, usize)> = Vec::new();
    let mut wrong = Vec::new();
    let mut timed_changes = Vec::new();
    for (row, (name, ideal, right)) in labelled_rows().into_iter().enumerate() {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut total = 0;
        for draw in variants(row as u64 * 1000) {
            // An open outline has no closure to vary: draw it once per closure value anyway.
            let tips = drawn(&ideal, draw);
            let got = label(recognise_stroke(&tips));
            // The same tips at an even pace (4 ms apart, no stops) answer the same.
            let times: Vec<f64> = (0..tips.len()).map(|i| 4.0 * i as f64).collect();
            let even = label(recognise_timed_stroke(&tips, &times));
            if even != got {
                timed_changes.push(format!("{name}: {got} became {even} at an even pace"));
            }
            if got != "path" && !right.contains(&got.as_str()) {
                wrong.push(format!(
                    "{name} as {got} (size {}, turn {}, reverse {}, closure {}, jitter {})",
                    draw.size, draw.rotation, draw.reverse, draw.closure, draw.jitter
                ));
            }
            *counts.entry(got).or_default() += 1;
            total += 1;
        }
        table.push((name, counts, total));
    }
    let mut text = format!("| drawn | {} |\n|---|", COLUMNS.join(" | "));
    text.push_str(&"---|".repeat(COLUMNS.len()));
    text.push('\n');
    for (name, counts, _) in &table {
        let cells: Vec<String> = COLUMNS
            .iter()
            .map(|c| counts.get(*c).copied().unwrap_or(0).to_string())
            .collect();
        let _ = writeln!(text, "| {name} | {} |", cells.join(" | "));
    }
    eprintln!("{text}");
    assert!(timed_changes.is_empty(), "{}", timed_changes.join("\n"));
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
