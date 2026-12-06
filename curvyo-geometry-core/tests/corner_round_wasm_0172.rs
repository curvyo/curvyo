//! Round corners gives the same nodes, handles and counts on desktop and in wasm
//! (`specs/0172-node-edit-overhaul` criteria 90 to 93, ADR note N22): the golden is embedded with
//! `include_str!`, so the test needs no file access, and it runs natively by `cargo test` and in
//! Node on `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-geometry-core --test corner_round_wasm_0172
//! ```
//!
//! `CORNER_ROUND_GOLDEN_WRITE=1 cargo test -p curvyo-geometry-core --test corner_round_wasm_0172`
//! rewrites the golden on desktop.

#![allow(clippy::unwrap_used, clippy::cast_precision_loss, missing_docs)]

use std::fmt::Write as _;

use curvyo_document_core::{AnchorKind, Point, Vec2};
use curvyo_geometry_core::{RoundAnchor, round_outline};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const GOLDEN: &str = include_str!("../../tests/fixtures/node_edit/corner_round.golden");

fn corner(x: f64, y: f64) -> RoundAnchor {
    (Point::new(x, y), Vec2::ZERO, Vec2::ZERO, AnchorKind::Corner)
}

/// A closed outline of straight and curved neighbours, sharp and shallow corners, a Smooth node.
fn outline() -> Vec<RoundAnchor> {
    vec![
        corner(0.0, 0.0),
        (
            Point::new(30.0, 2.0),
            Vec2::new(-8.0, 1.0),
            Vec2::new(5.0, 4.0),
            AnchorKind::Corner,
        ),
        (
            Point::new(44.0, 21.0),
            Vec2::new(-4.0, -6.0),
            Vec2::ZERO,
            AnchorKind::Corner,
        ),
        corner(47.0, 40.0),
        (
            Point::new(30.0, 52.0),
            Vec2::new(4.0, 3.0),
            Vec2::new(-4.0, -3.0),
            AnchorKind::Symmetric,
        ),
        corner(11.3, 51.1),
        corner(1.7, 33.3),
        corner(5.2, 20.9),
    ]
}

fn render() -> String {
    let anchors = outline();
    let selected = [true; 8];
    let mut text = String::new();
    for (name, amount, chamfer) in [
        ("round", 2.3, false),
        ("big", 40.0, false),
        ("chamfer", 3.1, true),
    ] {
        let result = round_outline(&anchors, true, &selected, amount, chamfer);
        let s = result.stats;
        writeln!(
            text,
            "# {name} rounded {} limited {} smallest {:.9} short {} not {}",
            s.rounded, s.limited, s.smallest_limited_mm, s.too_short, s.not_corners
        )
        .unwrap();
        for n in &result.nodes {
            writeln!(
                text,
                "{:?} {:.9} {:.9} {:.9} {:.9} {:.9} {:.9} {:?}",
                n.source,
                n.point.x,
                n.point.y,
                n.handle_in.x,
                n.handle_in.y,
                n.handle_out.x,
                n.handle_out.y,
                n.kind
            )
            .unwrap();
        }
    }
    text
}

#[test]
fn the_result_equals_the_golden_within_a_nanometre() {
    let now = render();
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var("CORNER_ROUND_GOLDEN_WRITE").is_ok() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tests/fixtures/node_edit/corner_round.golden"
        );
        std::fs::write(path, &now).unwrap();
        return;
    }
    let (want, got): (Vec<&str>, Vec<&str>) = (GOLDEN.lines().collect(), now.lines().collect());
    assert_eq!(want.len(), got.len(), "line count");
    for (w, g) in want.iter().zip(&got) {
        let (mut wp, mut gp) = (w.split_whitespace(), g.split_whitespace());
        loop {
            match (wp.next(), gp.next()) {
                (None, None) => break,
                (Some(a), Some(b)) => match (a.parse::<f64>(), b.parse::<f64>()) {
                    (Ok(x), Ok(y)) => assert!((x - y).abs() <= 1e-9, "{w} / {g}"),
                    _ => assert_eq!(a, b, "{w} / {g}"),
                },
                _ => panic!("{w} / {g}"),
            }
        }
    }
}
