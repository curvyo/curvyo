//! The Smart simplify order gives the same anchors and node order on desktop and in wasm
//! (`specs/0172-node-edit-overhaul` criterion 74): the fixtures and goldens are embedded with
//! `include_str!`, so the test needs no file access, and it runs natively by `cargo test` and in
//! Node on `wasm32-unknown-unknown`:
//!
//! ```text
//! cargo test --target wasm32-unknown-unknown -p curvyo-geometry-core --test path_reduce_wasm_0172
//! ```

#![allow(clippy::unwrap_used, clippy::cast_precision_loss, missing_docs)]

use curvyo_document_core::{Point, Vec2};
use curvyo_geometry_core::{ReductionOptions, Simplified, SimplifyOutline, reduce_order};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const FIXTURES: [(&str, &str, &str, &str); 4] = [
    (
        "circle_200",
        include_str!("../../tests/fixtures/node_edit/circle_200.svg"),
        include_str!("../../tests/fixtures/node_edit/circle_200.smart_30.golden"),
        include_str!("../../tests/fixtures/node_edit/circle_200.smart_60.golden"),
    ),
    (
        "rounded_rect_120",
        include_str!("../../tests/fixtures/node_edit/rounded_rect_120.svg"),
        include_str!("../../tests/fixtures/node_edit/rounded_rect_120.smart_30.golden"),
        include_str!("../../tests/fixtures/node_edit/rounded_rect_120.smart_60.golden"),
    ),
    (
        "trace_s_300",
        include_str!("../../tests/fixtures/node_edit/trace_s_300.svg"),
        include_str!("../../tests/fixtures/node_edit/trace_s_300.smart_30.golden"),
        include_str!("../../tests/fixtures/node_edit/trace_s_300.smart_60.golden"),
    ),
    (
        "heart_80",
        include_str!("../../tests/fixtures/node_edit/heart_80.svg"),
        include_str!("../../tests/fixtures/node_edit/heart_80.smart_30.golden"),
        include_str!("../../tests/fixtures/node_edit/heart_80.smart_60.golden"),
    ),
];

fn load(text: &str) -> SimplifyOutline {
    let closed = text.contains("<polygon");
    let points = text
        .split("points=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let anchors = points
        .split_whitespace()
        .map(|pair| {
            let (x, y) = pair.split_once(',').unwrap();
            (
                Point::new(x.parse().unwrap(), y.parse().unwrap()),
                Vec2::ZERO,
                Vec2::ZERO,
            )
        })
        .collect();
    SimplifyOutline { anchors, closed }
}

fn check(name: &str, svg: &str, golden: &str, percent: usize) {
    let outline = load(svg);
    let order = reduce_order(
        vec![outline],
        ReductionOptions {
            corner_degrees: 35.0,
            keep_corners: true,
        },
    );
    let k = (order.nodes() * percent + 50) / 100;
    let Simplified::Nodes { nodes, .. } = &order.outlines_at(k.min(order.len()))[0] else {
        panic!("{name}: a result");
    };
    let lines: Vec<&str> = golden.lines().collect();
    assert_eq!(lines.len(), nodes.len(), "{name} {percent}: node count");
    for (line, n) in lines.iter().zip(nodes) {
        let mut parts = line.split_whitespace();
        let source = parts.next().unwrap();
        assert_eq!(
            source,
            format!("Some({})", n.source.unwrap()),
            "{name}: node order"
        );
        let values: Vec<f64> = parts.clone().take(6).map(|t| t.parse().unwrap()).collect();
        let now = [
            n.point.x,
            n.point.y,
            n.handle_in.x,
            n.handle_in.y,
            n.handle_out.x,
            n.handle_out.y,
        ];
        for (g, v) in values.iter().zip(now) {
            assert!((g - v).abs() <= 1e-9, "{name} {percent}: {line}");
        }
    }
}

#[test]
fn the_fixtures_reduce_to_the_goldens_at_30_and_60_percent() {
    for (name, svg, g30, g60) in FIXTURES {
        check(name, svg, g30, 30);
        check(name, svg, g60, 60);
    }
}
