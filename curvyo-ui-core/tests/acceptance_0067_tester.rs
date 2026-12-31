//! Independent tester tests for `specs/0067-clipping` slice 1 at the visible-region geometry:
//! what a clip group shows (criterion 8), its box (criterion 9), open paths trimmed by the clip
//! (criterion 19), an empty visible region (criterion 20) and nested clips (criterion 15). Written
//! from `specification.md` before the implementation was read; the documents are built with the
//! public model API and the geometry is read with the public `clip_area_of` / `visible_pieces` /
//! `pieces_box`. The oracles are analytic (circle areas, chord lengths), not the code under test.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::float_cmp)]
#![allow(missing_docs, clippy::doc_markdown, clippy::too_many_lines)]
// Short names for points, segments and the document, as the repo's other tester files do.
#![allow(clippy::many_single_char_names, clippy::similar_names)]

use curvyo_document_core::{
    AnchorId, Document, EllipseFrame, Length, NewAnchor, NodeId, NodeKind, ObjectSnapshot, Point,
    RectBounds,
};
use curvyo_ui_core::{clip_area_of, pieces_box, visible_pieces};

/// Position tolerance of the kernel (criterion 18, 0.01 mm).
const TOL_MM: f64 = 0.01;

fn doc() -> Document {
    Document::new(11)
}

fn rect(d: &Document, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    d.create_rect(RectBounds {
        origin: Point::new(x, y),
        width: Length::from_mm(w),
        height: Length::from_mm(h),
    })
}

fn circle(d: &Document, cx: f64, cy: f64, r: f64) -> NodeId {
    d.create_ellipse(EllipseFrame {
        center: Point::new(cx, cy),
        rx: Length::from_mm(r),
        ry: Length::from_mm(r),
    })
}

fn open_path(d: &Document, points: &[(f64, f64)]) -> NodeId {
    let anchors: Vec<NewAnchor> = points
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| NewAnchor::corner(AnchorId::new(5, i as u64 + 1), Point::new(x, y)))
        .collect();
    d.create_path(&anchors, false)
}

fn leaf(d: &Document, id: NodeId) -> ObjectSnapshot {
    d.read_nodes()
        .into_iter()
        .find(|n| n.id == id)
        .and_then(|n| match n.kind {
            NodeKind::Leaf(s) => Some(s),
            _ => None,
        })
        .expect("a leaf")
}

/// Area of closed pieces by the shoelace formula, summed.
fn area(pieces: &[Vec<Point>]) -> f64 {
    pieces
        .iter()
        .map(|p| {
            let n = p.len();
            let mut s = 0.0;
            for i in 0..n {
                let a = p[i];
                let b = p[(i + 1) % n];
                s += a.x * b.y - b.x * a.y;
            }
            (s / 2.0).abs()
        })
        .sum()
}

fn length(pieces: &[Vec<Point>]) -> f64 {
    pieces
        .iter()
        .map(|p| {
            p.windows(2)
                .map(|w| {
                    ((w[1].x - w[0].x) * (w[1].x - w[0].x) + (w[1].y - w[0].y) * (w[1].y - w[0].y))
                        .sqrt()
                })
                .sum::<f64>()
        })
        .sum()
}

/// The length of segment `p`→`q` inside the circle `c`, radius `r`: the analytic oracle.
fn chord_inside(p: (f64, f64), q: (f64, f64), c: (f64, f64), r: f64) -> f64 {
    let d = (q.0 - p.0, q.1 - p.1);
    let f = (p.0 - c.0, p.1 - c.1);
    let a = d.0 * d.0 + d.1 * d.1;
    let b = 2.0 * (f.0 * d.0 + f.1 * d.1);
    let cc = f.0 * f.0 + f.1 * f.1 - r * r;
    let disc = b * b - 4.0 * a * cc;
    if disc <= 0.0 {
        return 0.0;
    }
    let s = disc.sqrt();
    let t1 = ((-b - s) / (2.0 * a)).max(0.0);
    let t2 = ((-b + s) / (2.0 * a)).min(1.0);
    if t2 <= t1 { 0.0 } else { (t2 - t1) * a.sqrt() }
}

// ---------------------------------------------------------------------------------------------
// Criterion 8: the content is shown only inside the clip.
// ---------------------------------------------------------------------------------------------

#[test]
fn c8_rect_clipped_by_a_circle_inside_it_shows_the_circle() {
    let d = doc();
    let content = rect(&d, -50.0, -25.0, 100.0, 50.0);
    let clip = circle(&d, 0.0, 0.0, 20.0);
    let area_clip = clip_area_of(&[&leaf(&d, clip)]);
    let pieces = visible_pieces(&[&leaf(&d, content)], &area_clip);
    let expected = std::f64::consts::PI * 20.0 * 20.0;
    assert!(
        (area(&pieces) - expected).abs() < 0.5,
        "visible area {} vs circle {}",
        area(&pieces),
        expected
    );
    for piece in &pieces {
        for p in piece {
            let r = (p.x * p.x + p.y * p.y).sqrt();
            assert!(
                r <= 20.0 + TOL_MM,
                "a visible point lies outside the clip: r={r}"
            );
        }
    }
}

#[test]
fn c8_clip_larger_than_the_content_shows_the_whole_content() {
    let d = doc();
    let content = rect(&d, -50.0, -25.0, 100.0, 50.0);
    let clip = circle(&d, 0.0, 0.0, 100.0);
    let area_clip = clip_area_of(&[&leaf(&d, clip)]);
    let pieces = visible_pieces(&[&leaf(&d, content)], &area_clip);
    assert!(
        (area(&pieces) - 5000.0).abs() < 0.5,
        "area {}",
        area(&pieces)
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 9: the box of a clip group is the box of the visible region.
// ---------------------------------------------------------------------------------------------

#[test]
fn c9_the_box_of_the_visible_region_is_the_clip_box_not_the_content_box() {
    let d = doc();
    let content = rect(&d, -50.0, -25.0, 100.0, 50.0);
    let clip = circle(&d, 0.0, 0.0, 20.0);
    let area_clip = clip_area_of(&[&leaf(&d, clip)]);
    let pieces = visible_pieces(&[&leaf(&d, content)], &area_clip);
    let (min, max) = pieces_box(&pieces).expect("a box");
    assert!(
        (min.x + 20.0).abs() < TOL_MM && (min.y + 20.0).abs() < TOL_MM,
        "min {min:?}"
    );
    assert!(
        (max.x - 20.0).abs() < TOL_MM && (max.y - 20.0).abs() < TOL_MM,
        "max {max:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// Criterion 19: an open path is trimmed to the pieces inside the clip.
// ---------------------------------------------------------------------------------------------

#[test]
fn c19_a_line_through_a_circle_gives_one_open_piece_of_the_chord() {
    let d = doc();
    let line = open_path(&d, &[(-50.0, 0.0), (50.0, 0.0)]);
    let clip = circle(&d, 0.0, 0.0, 20.0);
    let area_clip = clip_area_of(&[&leaf(&d, clip)]);
    let pieces = visible_pieces(&[&leaf(&d, line)], &area_clip);
    assert_eq!(pieces.len(), 1, "one piece, got {}", pieces.len());
    assert!(
        (length(&pieces) - 40.0).abs() < TOL_MM,
        "piece length {} vs 40",
        length(&pieces)
    );
}

#[test]
fn c19_a_zigzag_that_enters_the_circle_three_times_gives_three_pieces() {
    let d = doc();
    let pts = [
        (-30.0, -5.0),
        (30.0, -5.0),
        (30.0, 5.0),
        (-30.0, 5.0),
        (-30.0, 15.0),
        (30.0, 15.0),
    ];
    let line = open_path(&d, &pts);
    let clip = circle(&d, 0.0, 0.0, 20.0);
    let area_clip = clip_area_of(&[&leaf(&d, clip)]);
    let pieces = visible_pieces(&[&leaf(&d, line)], &area_clip);
    assert_eq!(pieces.len(), 3, "three pieces, got {}", pieces.len());
    let oracle: f64 = pts
        .windows(2)
        .map(|w| chord_inside(w[0], w[1], (0.0, 0.0), 20.0))
        .sum();
    assert!(
        (length(&pieces) - oracle).abs() < 2.0 * TOL_MM,
        "total {} vs analytic {}",
        length(&pieces),
        oracle
    );
}

#[test]
fn c19_an_open_path_wholly_outside_the_clip_gives_nothing() {
    let d = doc();
    let line = open_path(&d, &[(-50.0, 100.0), (50.0, 100.0)]);
    let clip = circle(&d, 0.0, 0.0, 20.0);
    let area_clip = clip_area_of(&[&leaf(&d, clip)]);
    let pieces = visible_pieces(&[&leaf(&d, line)], &area_clip);
    assert!(pieces.is_empty(), "got {} pieces", pieces.len());
}

// ---------------------------------------------------------------------------------------------
// Criterion 20: an empty visible region draws and outputs nothing; it has no box.
// ---------------------------------------------------------------------------------------------

#[test]
fn c20_content_lying_outside_the_clip_has_an_empty_visible_region_and_no_box() {
    let d = doc();
    let content = rect(&d, 300.0, 300.0, 10.0, 10.0);
    let clip = circle(&d, 0.0, 0.0, 5.0);
    let area_clip = clip_area_of(&[&leaf(&d, clip)]);
    let pieces = visible_pieces(&[&leaf(&d, content)], &area_clip);
    assert!(pieces.is_empty(), "got {} pieces", pieces.len());
    assert!(pieces_box(&pieces).is_none(), "an empty region has no box");
}

// ---------------------------------------------------------------------------------------------
// Criterion 15: nested clips give the intersection of all the visible regions at once.
// ---------------------------------------------------------------------------------------------

#[test]
fn c15_rectangle_clipped_by_circle_and_square_shows_all_three() {
    let d = doc();
    // The square 10 x 10 lies inside the circle of radius 25 and inside the rectangle, so the
    // visible region is the square itself.
    let content = rect(&d, -50.0, -25.0, 100.0, 50.0);
    let circle_clip = circle(&d, 0.0, 0.0, 25.0);
    let square = rect(&d, -5.0, -5.0, 10.0, 10.0);
    let c_obj = leaf(&d, circle_clip);
    let s_obj = leaf(&d, square);
    let area_nested = clip_area_of(&[&c_obj, &s_obj]);
    let pieces = visible_pieces(&[&leaf(&d, content)], &area_nested);
    assert!(
        (area(&pieces) - 100.0).abs() < 0.5,
        "area {}",
        area(&pieces)
    );
    let (min, max) = pieces_box(&pieces).expect("a box");
    assert!(
        (min.x + 5.0).abs() < TOL_MM && (max.x - 5.0).abs() < TOL_MM,
        "box x {min:?} {max:?}"
    );
}

#[test]
fn c15_nested_clip_order_does_not_change_the_visible_region() {
    let d = doc();
    let content = rect(&d, -50.0, -25.0, 100.0, 50.0);
    let circle_clip = circle(&d, 0.0, 0.0, 25.0);
    let square = rect(&d, -15.0, -15.0, 30.0, 30.0);
    let c_obj = leaf(&d, circle_clip);
    let s_obj = leaf(&d, square);
    let a1 = area(&visible_pieces(
        &[&leaf(&d, content)],
        &clip_area_of(&[&c_obj, &s_obj]),
    ));
    let a2 = area(&visible_pieces(
        &[&leaf(&d, content)],
        &clip_area_of(&[&s_obj, &c_obj]),
    ));
    assert!((a1 - a2).abs() < 0.5, "{a1} vs {a2}");
    // The circle of radius 25 cuts the square's corners (corner distance 21.2 < 25, so none):
    // the square itself, 900 mm^2.
    assert!((a1 - 900.0).abs() < 0.5, "area {a1}");
}

// ---------------------------------------------------------------------------------------------
// Criteria 21 and 36 (round trip): the SVG export of a clip group carries one clipPath with the
// clip's outline, the content is not intersected, and reading the file back finds the clip.
// ---------------------------------------------------------------------------------------------

#[test]
fn c21_svg_export_writes_one_clip_path_and_the_content_is_not_intersected() {
    use curvyo_svg_core::write_svg;
    use curvyo_text_core::FaceStore;
    use curvyo_ui_core::{ExportScope, ImportFaces, SvgExportOptions, svg_export};

    // Frage 527 (criterion 8): a shape is written as its clipped geometry, so the content here is a
    // picture, which the `clip-path` still cuts.
    let d = doc();
    let png = curvyo_image_core::encode_png(&curvyo_image_core::WorkingImage {
        width: 2,
        height: 2,
        pixels: vec![0; 16],
        original_size: (2, 2),
        truncated: false,
        animated: false,
    })
    .expect("png");
    let content = d
        .add_images(&[curvyo_document_core::NewImage {
            bytes: std::sync::Arc::from(png),
            placement: curvyo_document_core::Affine::new(100.0, 0.0, 0.0, 50.0, -50.0, -25.0),
            name: "p.png".to_owned(),
        }])
        .expect("picture")[0];
    let clip = circle(&d, 0.0, 0.0, 20.0);
    d.set_clip(&[content, clip]).expect("set clip");
    let store = FaceStore::new();
    let fonts = ImportFaces {
        faces: &[],
        store: &store,
        substitute: None,
    };
    let laid = d.read_objects();
    let outcome = svg_export(
        &d,
        &laid,
        &fonts,
        &ExportScope {
            selection: &[],
            active_page: 0,
        },
        SvgExportOptions::default(),
    )
    .expect("export");
    let text = write_svg(&outcome.svg);
    assert_eq!(
        text.matches("<clipPath").count(),
        1,
        "one clipPath in the file"
    );
    assert!(
        text.contains("clip-path"),
        "the group refers to the clipPath"
    );
    // Round trip: the reader finds the clip again (criterion 36 reads what 21 writes).
    let drawing = curvyo_svg_core::read_svg(text.as_bytes()).expect("read back");
    let read = format!("{:?}", drawing.nodes);
    assert!(
        read.contains("clip: Some("),
        "the reader found a clip in the written file"
    );
}
