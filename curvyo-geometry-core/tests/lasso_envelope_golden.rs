//! The golden envelopes of the lasso (`specs/s4h2-select-lasso-area/` criteria 20 to 24, adrs L8):
//! the rings of four lines (a square spiral of three turns, a donut path, a figure-eight and a
//! line that ends far from its start) as integers on the 0.001 mm grid, plus the answers of
//! `contains` for probe points, compared with `tests/fixtures/lasso_envelope/envelopes.golden`.
//! The file is embedded with `include_str!` so the same comparison runs natively and in Node on
//! `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-geometry-core --test lasso_envelope_golden
//! ```
//!
//! After an intended change run natively with `CURVYO_UPDATE_GOLDEN=1` and review the diff.
//! Every vertex is a whole millimetre, so the inputs carry no platform rounding.

#![allow(clippy::unwrap_used, clippy::cast_possible_truncation, missing_docs)]

use std::fmt::Write as _;

use curvyo_document_core::Point;
use curvyo_geometry_core::LassoEnvelope;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const GOLDEN: &str = include_str!("fixtures/lasso_envelope/envelopes.golden");

struct Case {
    name: &'static str,
    line: &'static [(i32, i32)],
    probes: &'static [(i32, i32)],
}

const CASES: &[Case] = &[
    Case {
        name: "spiral_three_turns",
        line: &[
            (0, 0),
            (40, 0),
            (40, 40),
            (-10, 40),
            (-10, -10),
            (50, -10),
            (50, 50),
            (-20, 50),
            (-20, -20),
            (60, -20),
            (60, 60),
            (-30, 60),
            (-30, -30),
            (3, -30),
        ],
        probes: &[
            (20, 20),
            (45, 20),
            (55, 20),
            (-15, 20),
            (-25, 20),
            (100, 100),
            (3, -25),
        ],
    },
    Case {
        name: "donut_path",
        line: &[
            (-30, -30),
            (30, -30),
            (30, 30),
            (-30, 30),
            (-30, -29),
            (-10, -10),
            (10, -10),
            (10, 10),
            (-10, 10),
            (-10, -9),
        ],
        probes: &[(0, 0), (20, 0), (40, 0), (-30, 0)],
    },
    Case {
        name: "figure_eight",
        line: &[(0, 0), (10, 10), (10, 0), (0, 10)],
        probes: &[(2, 5), (8, 5), (5, 5), (5, 9), (5, 1), (11, 5)],
    },
    Case {
        name: "far_end",
        line: &[(0, 0), (0, 40), (60, 40)],
        probes: &[(5, 30), (30, 19), (30, 21), (40, 5)],
    },
];

fn render() -> String {
    let mut out = String::new();
    for case in CASES {
        let line: Vec<Point> = case
            .line
            .iter()
            .map(|&(x, y)| Point::new(f64::from(x), f64::from(y)))
            .collect();
        let envelope = LassoEnvelope::of(&line);
        writeln!(out, "case {}", case.name).unwrap();
        for ring in envelope.rings() {
            let points: Vec<String> = ring
                .iter()
                .map(|p| {
                    format!(
                        "{},{}",
                        (p.x * 1000.0).round() as i64,
                        (p.y * 1000.0).round() as i64
                    )
                })
                .collect();
            writeln!(out, "ring {}", points.join(" ")).unwrap();
        }
        for &(x, y) in case.probes {
            let inside = envelope.contains(Point::new(f64::from(x), f64::from(y)));
            writeln!(
                out,
                "probe {x},{y} {}",
                if inside { "inside" } else { "outside" }
            )
            .unwrap();
        }
    }
    out
}

#[test]
fn every_envelope_matches_its_golden_result() {
    let got = render();
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/lasso_envelope/envelopes.golden");
        std::fs::write(path, &got).unwrap();
        return;
    }
    assert_eq!(
        got,
        GOLDEN.replace("\r\n", "\n"),
        "differs from the golden file"
    );
}

/// The same rings whichever vertex the line starts at, and for the reversed line (criterion 24).
#[test]
fn the_start_vertex_and_the_direction_do_not_change_the_rings() {
    for case in CASES {
        let line: Vec<Point> = case
            .line
            .iter()
            .map(|&(x, y)| Point::new(f64::from(x), f64::from(y)))
            .collect();
        let envelope = LassoEnvelope::of(&line);
        for shift in 1..line.len() {
            let mut rotated = line.clone();
            rotated.rotate_left(shift);
            assert_eq!(
                LassoEnvelope::of(&rotated),
                envelope,
                "{} shift {shift}",
                case.name
            );
        }
        let mut reversed = line;
        reversed.reverse();
        assert_eq!(
            LassoEnvelope::of(&reversed).rings(),
            envelope.rings(),
            "{}",
            case.name
        );
    }
}
