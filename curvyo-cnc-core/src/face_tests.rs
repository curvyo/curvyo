//! The tests of `face`: the raster, its islands and links (`specs/bn46-cnc-flat-and-round-operations`
//! criteria 9 and 12).

use super::*;
use curvyo_document_core::Vec2;

fn rect(w: f64, h: f64) -> ItemOutline {
    ItemOutline {
        anchors: [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn raster(l: ItemLoops) -> Raster {
    match l {
        ItemLoops::Raster(r) => r,
        other => panic!("{other:?}"),
    }
}

#[test]
fn c9_a_50_by_30_shape_with_a_6_mm_tool_at_50_percent_has_11_lines_3_mm_apart() {
    let r = raster(face_item(
        &[rect(50.0, 30.0)],
        3.0,
        3.0,
        RasterAngle::default(),
    ));
    assert_eq!(r.spans.len(), 11);
    let ys: Vec<f64> = r.spans.iter().map(|s| s.from.y).collect();
    assert!(
        (ys[0] - 0.0).abs() < 1e-3 && (ys[10] - 30.0).abs() < 1e-3,
        "{ys:?}"
    );
    assert!((ys[1] - ys[0] - 3.0).abs() < 1e-3);
    assert!(r.spans.iter().all(|s| (s.from.x - s.to.x).abs() > 49.9));
    assert!(
        r.spans[1..].iter().all(|s| s.linked),
        "the zigzag links stay on the edge"
    );
    assert!(r.spans[0].from.x < r.spans[0].to.x && r.spans[1].from.x > r.spans[1].to.x);
}

#[test]
fn c9_an_island_stops_the_lines_at_its_offset_and_leaves_a_contour() {
    let mut island = rect(10.0, 10.0);
    for a in &mut island.anchors {
        a.0 = Point::new(a.0.x + 20.0, a.0.y + 10.0);
    }
    let r = raster(face_item(
        &[rect(50.0, 30.0), island],
        3.0,
        3.0,
        RasterAngle::default(),
    ));
    assert_eq!(r.contours.len(), 1);
    // No span enters the grown island's straight sides, x 17 to 33 beside y 10 to 20.
    for s in &r.spans {
        let inside = s.from.y > 10.001 && s.from.y < 19.999;
        if inside {
            let (a, b) = (s.from.x.min(s.to.x), s.from.x.max(s.to.x));
            assert!(b <= 17.001 || a >= 32.999, "{s:?}");
        }
    }
    let at_15 = r
        .spans
        .iter()
        .filter(|s| (s.from.y - 15.0).abs() < 1e-3)
        .count();
    assert_eq!(at_15, 2);
}

#[test]
fn an_open_path_is_skipped() {
    let mut open = rect(10.0, 10.0);
    open.closed = false;
    assert_eq!(
        face_item(&[open], 3.0, 3.0, RasterAngle::default()),
        ItemLoops::Skipped(Skip::OpenPath)
    );
}

#[test]
fn an_island_one_mm_from_the_edge_has_a_contour_inside_the_area() {
    let mut island = rect(10.0, 10.0);
    for a in &mut island.anchors {
        a.0 = Point::new(a.0.x + 1.0, a.0.y + 10.0);
    }
    let r = raster(face_item(
        &[rect(50.0, 30.0), island],
        3.0,
        3.0,
        RasterAngle::default(),
    ));
    assert_eq!(r.contours.len(), 1);
    for p in r.contours.iter().flatten() {
        assert!(
            p.x >= -1e-6 && p.x <= 50.0 + 1e-6 && p.y >= -1e-6 && p.y <= 30.0 + 1e-6,
            "{p:?}"
        );
    }
    // The grown island's left side would be at x = -2: the contour runs along the edge x = 0.
    let left = r
        .contours
        .iter()
        .flatten()
        .map(|p| p.x)
        .fold(f64::INFINITY, f64::min);
    assert!(left.abs() < 1e-2, "{left}");
}

#[test]
fn a_link_that_would_cut_across_an_island_is_a_retract() {
    let mut island = rect(10.0, 10.0);
    for a in &mut island.anchors {
        a.0 = Point::new(a.0.x + 20.0, a.0.y + 10.0);
    }
    let r = raster(face_item(
        &[rect(50.0, 30.0), island],
        3.0,
        3.0,
        RasterAngle::default(),
    ));
    // Two spans on a line beside the island: the second starts after a retract, not a link.
    let beside: Vec<&RasterSpan> = r
        .spans
        .iter()
        .filter(|s| (s.from.y - 15.0).abs() < 1e-3)
        .collect();
    assert_eq!(beside.len(), 2);
    assert!(!beside[1].linked);
}

fn moved(mut o: ItemOutline, dx: f64, dy: f64) -> ItemOutline {
    for a in &mut o.anchors {
        a.0 = Point::new(a.0.x + dx, a.0.y + dy);
    }
    o
}

#[test]
fn c12_an_island_inside_a_hole_is_faced_and_gets_its_own_contour() {
    // A 50 x 30 area, a 30 x 20 hole at (10, 5) and a 10 x 10 island in it at (20, 10).
    let outlines = [
        rect(50.0, 30.0),
        moved(rect(30.0, 20.0), 10.0, 5.0),
        moved(rect(10.0, 10.0), 20.0, 10.0),
    ];
    let r = raster(face_item(&outlines, 1.0, 1.0, RasterAngle::default()));
    // The line through the island's middle has a span on the island, its offset by r inside.
    let on_island: Vec<&RasterSpan> = r
        .spans
        .iter()
        .filter(|s| (s.from.y - 15.0).abs() < 0.5)
        .filter(|s| s.from.x.min(s.to.x) > 15.0 && s.from.x.max(s.to.x) < 35.0)
        .collect();
    assert!(!on_island.is_empty(), "the island is faced");
    for s in &on_island {
        let (a, b) = (s.from.x.min(s.to.x), s.from.x.max(s.to.x));
        assert!(a >= 21.0 - 1e-3 && b <= 29.0 + 1e-3, "{s:?}");
    }
    // One contour round the hole grown by r and one round the island shrunk by r.
    assert_eq!(r.contours.len(), 2, "{:?}", r.contours.len());
    let inner = r
        .contours
        .iter()
        .find(|c| c.iter().all(|p| p.x > 15.0 && p.x < 35.0))
        .expect("the island's contour");
    for p in inner {
        assert!(p.x >= 21.0 - 1e-2 && p.x <= 29.0 + 1e-2, "{p:?}");
        assert!(p.y >= 11.0 - 1e-2 && p.y <= 19.0 + 1e-2, "{p:?}");
    }
    // No span enters the hole's material-free band: between the hole edge grown by r and the
    // island shrunk by r nothing is cut on the middle line.
    for s in r.spans.iter().filter(|s| (s.from.y - 15.0).abs() < 1e-3) {
        let (a, b) = (s.from.x.min(s.to.x), s.from.x.max(s.to.x));
        assert!(
            b <= 9.0 + 1e-3 || a >= 41.0 - 1e-3 || (a >= 21.0 - 1e-3 && b <= 29.0 + 1e-3),
            "{s:?}"
        );
    }
}
