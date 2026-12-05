//! SVG export of clip groups (`specs/0067-clipping` criteria 8, 21, ADR 0109 §8): the content that
//! has an outline (shapes, paths, text) is written as its clipped geometry in its own style, so
//! its stroke follows the cut; a picture stays in a `<g clip-path>` with one `<clipPath>` of the
//! clip's outline in `<defs>`; the clip is not written as an object. Golden
//! `fixtures/export_clip_group.svg`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use curvyo_document_core::{Document, EllipseFrame, Length, NodeId, Point, RectBounds};
use curvyo_svg_core::write_svg;
use curvyo_text_core::FaceStore;
use curvyo_ui_core::{ExportScope, ImportFaces, SvgExportOptions, svg_export};

fn svg(d: &Document) -> String {
    let store = FaceStore::new();
    let fonts = ImportFaces {
        faces: &[],
        store: &store,
        substitute: None,
    };
    let laid = d.read_objects();
    let outcome = svg_export(
        d,
        &laid,
        &fonts,
        &ExportScope {
            selection: &[],
            active_page: 0,
        },
        SvgExportOptions::default(),
    )
    .unwrap();
    write_svg(&outcome.svg)
}

#[allow(clippy::many_single_char_names)]
fn rect(d: &Document, x: f64, y: f64, w: f64, h: f64) -> NodeId {
    d.create_rect(RectBounds {
        origin: Point::new(x, y),
        width: Length::from_mm(w),
        height: Length::from_mm(h),
    })
}

fn document() -> Document {
    let d = Document::new(1);
    let content = rect(&d, 10.0, 10.0, 100.0, 50.0);
    let circle = d.create_ellipse(EllipseFrame::from_corners(
        Point::new(40.0, 15.0),
        Point::new(80.0, 55.0),
    ));
    let inner = d.set_clip(&[content, circle]).unwrap();
    let square = rect(&d, 50.0, 0.0, 30.0, 70.0);
    d.set_clip(&[inner, square]).unwrap();
    d
}

#[test]
fn vector_content_of_a_clip_group_is_written_as_its_clipped_geometry() {
    // Criterion 8 (Frage 527): no `clip-path` for a shape; the clipped outline is an ordinary
    // path in the shape's own style, so its stroke follows the cut. The clip is not written.
    let text = svg(&document());
    assert_eq!(text.matches("<clipPath").count(), 0, "{text}");
    assert!(!text.contains("clip-path"), "{text}");
    assert_eq!(
        text.matches("<path").count(),
        1,
        "the content as one clipped path, the clips not written:\n{text}"
    );
    assert!(
        !text.contains("<rect") && !text.contains("<ellipse") && !text.contains("<circle"),
        "{text}"
    );
    assert!(text.contains("stroke=\"#000000\""), "{text}");
    let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/export_clip_group.svg");
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        std::fs::write(&golden, &text).unwrap();
    }
    assert_eq!(text, std::fs::read_to_string(golden).unwrap());
}

#[test]
fn the_stroke_of_clipped_content_reaches_past_the_clip_edge() {
    // Criterion 8: a 4 mm stroke on a rectangle clipped by a 40 mm circle: the path carries the
    // 4 mm width and its outline is the cut shape (the circle's arcs), not the rectangle.
    let d = Document::new(1);
    let content = rect(&d, 0.0, 0.0, 100.0, 100.0);
    d.edit_style(
        &[content],
        &curvyo_document_core::StyleEdit::StrokeWidth(Length::from_mm(4.0)),
    )
    .unwrap();
    let circle = d.create_ellipse(EllipseFrame::from_corners(
        Point::new(30.0, 30.0),
        Point::new(70.0, 70.0),
    ));
    d.set_clip(&[content, circle]).unwrap();
    let text = svg(&d);
    assert!(!text.contains("clip-path"), "{text}");
    assert!(text.contains("stroke-width=\"4\""), "{text}");
    let data = text
        .split(" d=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let numbers: Vec<f64> = data
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter_map(|n| n.parse().ok())
        .collect();
    let (min, max) = numbers
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), n| (l.min(*n), h.max(*n)));
    assert!(
        (min - 30.0).abs() < 0.05 && (max - 70.0).abs() < 0.05,
        "the geometry is the circle ({min}..{max}); the 4 mm stroke is drawn around it"
    );
}

#[test]
fn a_picture_beside_a_shape_in_one_clip_group_keeps_the_clip_path_for_the_picture_only() {
    // The shape is written as geometry outside the clipped run; the picture inside it.
    let d = Document::new(1);
    let png = curvyo_image_core::encode_png(&curvyo_image_core::WorkingImage {
        width: 2,
        height: 2,
        pixels: vec![0; 16],
        original_size: (2, 2),
        truncated: false,
        animated: false,
    })
    .unwrap();
    let picture = d
        .add_images(&[curvyo_document_core::NewImage {
            bytes: std::sync::Arc::from(png),
            placement: curvyo_document_core::Affine::new(40.0, 0.0, 0.0, 20.0, 10.0, 10.0),
            name: "p.png".to_owned(),
        }])
        .unwrap()[0];
    let shape = rect(&d, 0.0, 0.0, 50.0, 50.0);
    let circle = d.create_ellipse(EllipseFrame::from_corners(
        Point::new(15.0, 10.0),
        Point::new(35.0, 30.0),
    ));
    d.set_clip(&[picture, shape, circle]).unwrap();
    let text = svg(&d);
    assert_eq!(text.matches("<clipPath").count(), 1, "{text}");
    assert_eq!(text.matches("clip-path=\"url(#clip").count(), 1, "{text}");
    let group = text.find("clip-path=\"url(#clip-").unwrap();
    assert!(text.find("<image").unwrap() > group, "{text}");
    let closed = group + text[group..].find("</g>").unwrap();
    assert!(
        text.find("<path id=\"path").unwrap() > closed,
        "the shape is outside the clipped group:\n{text}"
    );
}

/// Slice 2, criterion 30: a picture in a clip group is written as `<image>` inside the group with
/// the `clip-path`.
#[test]
fn a_clipped_picture_is_an_image_inside_the_clipped_group() {
    let d = Document::new(1);
    let png = curvyo_image_core::encode_png(&curvyo_image_core::WorkingImage {
        width: 2,
        height: 2,
        pixels: vec![0; 16],
        original_size: (2, 2),
        truncated: false,
        animated: false,
    })
    .unwrap();
    let picture = d
        .add_images(&[curvyo_document_core::NewImage {
            bytes: std::sync::Arc::from(png),
            placement: curvyo_document_core::Affine::new(40.0, 0.0, 0.0, 20.0, 10.0, 10.0),
            name: "p.png".to_owned(),
        }])
        .unwrap()[0];
    let circle = d.create_ellipse(EllipseFrame::from_corners(
        Point::new(15.0, 10.0),
        Point::new(35.0, 30.0),
    ));
    d.set_clip(&[picture, circle]).unwrap();
    let text = svg(&d);
    let group = text
        .find("clip-path=\"url(#clip-")
        .expect("a clipped group");
    let image = text.find("<image").expect("the picture");
    assert!(
        image > group,
        "the image is inside the clipped group:\n{text}"
    );
    assert_eq!(text.matches("<clipPath").count(), 1);
}
