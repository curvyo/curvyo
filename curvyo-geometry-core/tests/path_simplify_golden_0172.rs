//! Goldens of `simplify_outlines` at 0.05 mm on the node edit fixtures
//! (`specs/0172-node-edit-overhaul` criteria 36, 58): the anchors of each fixture, within 1e-9 mm,
//! and the Hausdorff bound. Regenerate with `UPDATE_GOLDEN=1 cargo test -p curvyo-geometry-core
//! path_simplify_golden_0172`.

#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use std::fmt::Write as _;
use std::path::PathBuf;

use curvyo_document_core::{Point, Tolerance, Vec2};
use curvyo_geometry_core::{
    OutlineTriple, Simplified, SimplifyOptions, SimplifyOutline, flatten_outline, simplify_outlines,
};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/node_edit")
}

/// The points of the one `<polygon>` or `<polyline>` of a fixture, and whether it is closed.
fn load(name: &str) -> (Vec<OutlineTriple>, bool) {
    let text = std::fs::read_to_string(fixtures().join(format!("{name}.svg"))).unwrap();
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
    (anchors, closed)
}

fn golden_text(name: &str) -> String {
    let (anchors, closed) = load(name);
    let options = SimplifyOptions {
        tolerance: Tolerance::from_mm(0.05),
        corner_degrees: 35.0,
    };
    let result = simplify_outlines(&[SimplifyOutline { anchors, closed }], options);
    let Simplified::Nodes { nodes, .. } = &result[0] else {
        return "unchanged\n".to_owned();
    };
    let mut text = String::new();
    for n in nodes {
        writeln!(
            text,
            "{:?} {:.9} {:.9} {:.9} {:.9} {:.9} {:.9} {}",
            n.source,
            n.point.x,
            n.point.y,
            n.handle_in.x,
            n.handle_in.y,
            n.handle_out.x,
            n.handle_out.y,
            n.corner
        )
        .unwrap();
    }
    text
}

fn numbers(line: &str) -> Vec<f64> {
    line.split_whitespace()
        .filter_map(|t| t.parse().ok())
        .collect()
}

fn check(name: &str) {
    let path = fixtures().join(format!("{name}.simplify_0.05.golden"));
    let now = golden_text(name);
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &now).unwrap();
        return;
    }
    let golden = std::fs::read_to_string(&path).unwrap();
    let (a, b): (Vec<_>, Vec<_>) = (golden.lines().collect(), now.lines().collect());
    assert_eq!(a.len(), b.len(), "{name}: node count");
    for (g, n) in a.iter().zip(&b) {
        assert_eq!(
            g.split_whitespace().next(),
            n.split_whitespace().next(),
            "{name}: source index"
        );
        assert_eq!(
            g.split_whitespace().last(),
            n.split_whitespace().last(),
            "{name}: corner flag"
        );
        let (gv, nv) = (numbers(g), numbers(n));
        assert_eq!(gv.len(), nv.len());
        for (x, y) in gv.iter().zip(&nv) {
            assert!((x - y).abs() <= 1e-9, "{name}: {g} against {n}");
        }
    }
}

fn hausdorff_ok(name: &str) {
    let (anchors, closed) = load(name);
    let options = SimplifyOptions {
        tolerance: Tolerance::from_mm(0.05),
        corner_degrees: 35.0,
    };
    let result = simplify_outlines(
        &[SimplifyOutline {
            anchors: anchors.clone(),
            closed,
        }],
        options,
    );
    let Simplified::Nodes { nodes, .. } = &result[0] else {
        return;
    };
    assert!(nodes.len() < anchors.len(), "{name}: never more nodes");
    let new: Vec<OutlineTriple> = nodes
        .iter()
        .map(|n| (n.point, n.handle_in, n.handle_out))
        .collect();
    let flat = |t: &[OutlineTriple]| {
        let mut f = flatten_outline(t, closed, Tolerance::from_mm(0.001));
        if closed {
            f.push(f[0]);
        }
        f
    };
    let (a, b) = (flat(&anchors), flat(&new));
    let one_way = |from: &[Point], to: &[Point]| {
        from.iter()
            .map(|p| {
                to.windows(2)
                    .map(|s| {
                        let (dx, dy) = (s[1].x - s[0].x, s[1].y - s[0].y);
                        let l2 = dx * dx + dy * dy;
                        let t = if l2 > 0.0 {
                            (((p.x - s[0].x) * dx + (p.y - s[0].y) * dy) / l2).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        libm::hypot(p.x - s[0].x - t * dx, p.y - s[0].y - t * dy)
                    })
                    .fold(f64::INFINITY, f64::min)
            })
            .fold(0.0, f64::max)
    };
    let worst = one_way(&a, &b).max(one_way(&b, &a));
    assert!(worst <= 0.05 + 1e-6, "{name}: {worst}");
}

macro_rules! fixture {
    ($test:ident, $name:literal) => {
        #[test]
        fn $test() {
            check($name);
            hausdorff_ok($name);
        }
    };
}

fixture!(circle_200, "circle_200");
fixture!(rounded_rect_120, "rounded_rect_120");
fixture!(trace_s_300, "trace_s_300");
fixture!(heart_80, "heart_80");
