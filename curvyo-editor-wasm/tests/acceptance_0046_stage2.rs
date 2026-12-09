//! `specs/0046-document-shapes` stage 2 at the editor session: the Template button also takes an
//! SVG (criteria 21, 22, 24): placement of the frame's or the bounding box's top-left at the
//! document's top-left, no scaling, groups and `<use>`, refusals. Fixtures: `tests/fixtures/template_svg/`.

#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::cast_precision_loss)]
use curvyo_document_core::{Direction, Document, NodeKind, ObjectSnapshot, Point, unpack};
use curvyo_editor_wasm::{Session, Tool};

const MM_PER_PX: f64 = 25.4 / 96.0;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/template_svg")
            .join(name),
    )
    .unwrap()
}

fn session() -> Session {
    let mut s = Session::open(
        2,
        &curvyo_document_core::pack(&Document::new(1), "0.1.0").unwrap(),
    )
    .unwrap();
    s.set_tool(Tool::Select);
    s.resize_viewport(1600.0, 1000.0);
    s
}

fn doc_of(s: &Session) -> Document {
    unpack(99, &s.pack("0.1.0").unwrap()).unwrap()
}

/// Every guide leaf: its path anchor points, or none for a shape.
fn guides(s: &Session) -> Vec<Vec<Point>> {
    doc_of(s)
        .read_nodes()
        .into_iter()
        .filter(|n| n.guide)
        .map(|n| match n.kind {
            NodeKind::Leaf(ObjectSnapshot::Path(p)) => p.anchors.iter().map(|a| a.point).collect(),
            _ => Vec::new(),
        })
        .collect()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn a_frame_puts_its_top_left_at_the_origin_without_scaling() {
    let mut s = session();
    assert_eq!(s.load_template(&fixture("svg_framed.svg")), Ok(2));
    let g = guides(&s);
    assert_eq!(g.len(), 2);
    // viewBox "10 20 ..." : (20,30) -> (10,10); (60,50) -> (50,30); user unit is 1 mm here.
    assert!(near(g[0][0].x, 10.0) && near(g[0][0].y, 10.0), "{:?}", g[0]);
    assert!(near(g[0][2].x, 50.0) && near(g[0][2].y, 30.0), "{:?}", g[0]);
    assert!(near(g[1][1].x, 80.0) && near(g[1][1].y, 70.0), "{:?}", g[1]);
    assert_eq!(s.selected_object_count(), 2, "selected afterwards");
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Template")
    );
}

#[test]
fn without_a_frame_the_bounding_box_top_left_goes_to_the_origin() {
    let mut s = session();
    assert_eq!(s.load_template(&fixture("svg_no_frame.svg")), Ok(2));
    let g = guides(&s);
    // The box starts at (50, 40) px: that point becomes (0, 0); 96 px per inch.
    assert!(near(g[0][0].x, 0.0) && near(g[0][0].y, 0.0), "{:?}", g[0]);
    assert!(near(g[0][1].x, 100.0 * MM_PER_PX), "{:?}", g[0]);
    assert!(
        near(g[1][0].x, 10.0 * MM_PER_PX) && near(g[1][0].y, 160.0 * MM_PER_PX),
        "{:?}",
        g[1]
    );
}

#[test]
fn an_overhang_is_kept_and_nothing_is_scaled_or_clamped() {
    let mut s = session();
    assert_eq!(s.load_template(&fixture("svg_overhang.svg")), Ok(1));
    let g = guides(&s);
    assert!(
        near(g[0][0].x, -20.0) && near(g[0][0].y, -10.0),
        "{:?}",
        g[0]
    );
    assert!(
        near(g[0][1].x, 120.0) && near(g[0][1].y, 30.0),
        "{:?}",
        g[0]
    );
}

#[test]
fn groups_and_a_use_come_in_as_outlines_with_their_transforms() {
    let mut s = session();
    assert_eq!(s.load_template(&fixture("svg_groups_use.svg")), Ok(3));
    let g = guides(&s);
    assert_eq!(g.len(), 3, "the path, the used path and the circle");
    let Some(shifted) = g.iter().find(|p| p.len() == 3) else {
        panic!("no used triangle in {g:?}");
    };
    assert!(
        near(shifted[0].x, 50.0) && near(shifted[0].y, 20.0),
        "{shifted:?}"
    );
    assert!(
        near(shifted[2].x, 60.0) && near(shifted[2].y, 30.0),
        "{shifted:?}"
    );
    s.undo();
    assert!(guides(&s).is_empty(), "one undo step takes all");
}

#[test]
fn a_file_that_is_no_svg_changes_nothing() {
    let mut s = session();
    let steps = guides(&s).len();
    let html = s.load_template(&fixture("not_an_svg.svg")).unwrap_err();
    assert!(html.message().contains("SVG"), "{}", html.message());
    let text = s.load_template(b"just some text").unwrap_err();
    assert!(text.message().contains("SVG"), "{}", text.message());
    assert_eq!(guides(&s).len(), steps);
    let big = vec![b' '; 64 * 1024 * 1024 + 1];
    assert!(
        s.load_template(&big)
            .unwrap_err()
            .message()
            .contains("64 MiB")
    );
    assert_eq!(s.history_target_name(Direction::Undo), None);
}
